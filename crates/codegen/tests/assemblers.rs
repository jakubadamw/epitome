//! epitome-as and clang's assembler agree on every instruction the
//! AArch64 description has: sample lines of each (`epitome-llc
//! --sample-asm`, several per instruction, over a spread of operands) are
//! assembled by both, and the code must be the same word for word. Most of
//! the description's entries (80-asm.ll) were fitted to clang's encodings,
//! so this keeps them, and the rest, honest.
//!
//! RISC-V's are checked the same way against LLVM's RISC-V assembler, as
//! rustc has it (its `riscv64gc-unknown-none-elf` target, and for Zcmp and
//! Zcmt, `riscv64imac-unknown-none-elf`), compressed instructions included.
//!
//! Each is skipped when its assembler is not installed.

use std::process::Command;

use epitome_codegen::abi::Syntax;
use epitome_codegen::assembler::Assembler;
use epitome_codegen::objdump::Image;
use epitome_codegen::target::Target;

/// What clang must be told the machine has, for every extension the
/// description's instructions need (SVE's and SME's too).
const FEATURES: &str = "crc+crypto+sha3+sm4+rcpc+rcpc3+lse+lse128+rdm+dotprod+fp16+fp16fml+bf16+i8mm\
+f64mm+sme+fp8+fp8fma+fp8dot2+fp8dot4+faminmax+lut+cssc+mops+the+d128+gcs+rasv2+ite+flagm+predres+sb+ssbs+tme+ls64+wfxt\
+hbc+brbe+pauth-lr+fprcvt+lsfe+lsui+occmo+cmpbr+pauth+bti+memtag+rng+sve+sve2+sve2p1+sve2p2+sve-b16b16+sve-bitperm\
+sve-aes+sve-aes2+sve-sha3+sve-sm4+sve-bfscale+sve-f16f32mm+sme2+sme2p1+sme2p2+sme-f64f64+sme-i16i64+sme-f16f16\
+sme-b16b16+sme-f8f16+sme-f8f32+sme-lutv2+sme-mop4+sme-tmop+ssve-fp8fma+ssve-fp8dot2+ssve-fp8dot4+ssve-aes\
+ssve-bitperm+f8f16mm+f8f32mm+sme-fa64";

/// `-march` with those of FEATURES this clang knows (a newer one has
/// dropped tme).
fn march() -> String {
    let known: Vec<&str> = FEATURES
        .split('+')
        .filter(|f| {
            Command::new("clang")
                .args(["--target=aarch64-linux-gnu", &format!("-march=armv9.4-a+{f}"), "-c", "-x", "assembler"])
                .args(["/dev/null", "-o", "/dev/null"])
                .output()
                .is_ok_and(|o| o.status.success())
        })
        .collect();
    format!("-march=armv9.4-a+{}", known.join("+"))
}

/// The sample lines that differ between our object and theirs, their code
/// split into instructions by `split`.
fn differences(t: &Target, text: &str, ours: &[u8], theirs: &[u8], split: fn(&[u8]) -> Vec<u32>) -> Vec<String> {
    let (a, b) = (code(ours, t, split), code(theirs, t, split));
    let lines: Vec<&str> = text.lines().filter(|l| l.contains(":\t")).collect();
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len(), lines.len());
    a.iter()
        .zip(&b)
        .zip(&lines)
        .filter(|((x, y), _)| x != y)
        .take(20)
        .map(|((x, y), l)| format!("{l}: ours {x:08x}, theirs {y:08x}"))
        .collect()
}

fn code(bytes: &[u8], t: &Target, split: fn(&[u8]) -> Vec<u32>) -> Vec<u32> {
    let img = Image::read(bytes, &t.machine).unwrap();
    img.sections.iter().filter(|s| s.code).flat_map(|s| split(&s.data)).collect()
}

/// Code as words.
fn words(data: &[u8]) -> Vec<u32> {
    data.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect()
}

/// RISC-V code as its instructions: a word where the low two bits are 11,
/// else a halfword.
fn riscv_instructions(data: &[u8]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 2 <= data.len() {
        let half = u16::from_le_bytes([data[at], data[at + 1]]) as u32;
        if half & 3 == 3 && at + 4 <= data.len() {
            out.push(half | (u16::from_le_bytes([data[at + 2], data[at + 3]]) as u32) << 16);
            at += 4;
        } else {
            out.push(half);
            at += 2;
        }
    }
    out
}

#[test]
fn epitome_as_and_clang_agree() {
    let ok = Command::new("clang").arg("--version").output().is_ok_and(|o| o.status.success());
    if !ok {
        eprintln!("clang not found; skipping");
        return;
    }
    let t = Target::aarch64();
    let all = epitome_codegen::check::sample_assembly(&t, Syntax::Elf, 3);
    let tmp = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("assemblers");
    std::fs::create_dir_all(&tmp).unwrap();
    // SVE's movprfx makes clang check the instruction after it against it:
    // its lines are assembled each alone.
    let is_prefix = |l: &str| l.split(":\t").nth(1).is_some_and(|i| i.trim_start().starts_with("movprfx"));
    let head: Vec<&str> = all.lines().filter(|l| !l.contains(":\t")).collect();
    let prefixes: Vec<&str> = all.lines().filter(|l| is_prefix(l)).collect();
    let text: String = all.lines().filter(|l| !is_prefix(l)).map(|l| format!("{l}\n")).collect();
    let s = tmp.join("aarch64.s");
    std::fs::write(&s, &text).unwrap();
    let ours = Assembler::new(&t).assemble(&text, Some(Syntax::Elf)).and_then(|a| a.file(&t)).unwrap();
    let o = tmp.join("aarch64.clang.o");
    let out = Command::new("clang")
        .args(["--target=aarch64-linux-gnu", &march(), "-ferror-limit=0", "-c"])
        .arg(&s)
        .arg("-o")
        .arg(&o)
        .output()
        .unwrap();
    assert!(out.status.success(), "clang:\n{}", String::from_utf8_lossy(&out.stderr));
    let mut wrong = differences(&t, &text, &ours, &std::fs::read(&o).unwrap(), words);
    for line in prefixes {
        let one = format!("{}\n{line}\n", head.join("\n"));
        let s = tmp.join("movprfx.s");
        std::fs::write(&s, &one).unwrap();
        let ours = Assembler::new(&t).assemble(&one, Some(Syntax::Elf)).and_then(|a| a.file(&t)).unwrap();
        let o = tmp.join("movprfx.clang.o");
        let out = Command::new("clang")
            .args(["--target=aarch64-linux-gnu", &march(), "-c"])
            .arg(&s)
            .arg("-o")
            .arg(&o)
            .output()
            .unwrap();
        assert!(out.status.success(), "clang:\n{}", String::from_utf8_lossy(&out.stderr));
        wrong.extend(differences(&t, &one, &ours, &std::fs::read(&o).unwrap(), words));
    }
    assert!(wrong.is_empty(), "these differ:\n{}", wrong.join("\n"));
}

#[test]
fn epitome_as_and_llvm_agree_on_riscv() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let t = Target::load_path(root.join("targets/riscv64").to_str().unwrap()).unwrap();
    let text = epitome_codegen::check::sample_assembly(&t, Syntax::Elf, 3);
    let tmp = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("assemblers");
    std::fs::create_dir_all(&tmp).unwrap();
    let head: Vec<&str> = text.lines().filter(|l| !l.contains(":\t")).collect();
    let mnemonic = |l: &str| l.split(":\t").nth(1).unwrap_or("").split_whitespace().next().unwrap_or("").to_string();
    // The sample lines in groups, each assembled for its machine: the
    // 32-bit instructions, the compressed ones, and Zcmp's and Zcmt's, which
    // take the encodings of C's double-precision loads and stores, so are
    // for a machine without D. rustc assembles them as a crate's global
    // assembly, without relaxing branches, and compressing instructions only
    // where they are written compressed.
    let groups: [(&str, &str, &str, &str, fn(&str) -> bool); 3] = [
        ("riscv64", "riscv64gc-unknown-none-elf", RISCV_FEATURES, "norvc", |m| {
            !m.starts_with("c.") && !m.starts_with("cm.")
        }),
        ("riscv64c", "riscv64gc-unknown-none-elf", RISCV_C_FEATURES, "rvc", |m| m.starts_with("c.")),
        ("riscv64zcmp", "riscv64imac-unknown-none-elf", "+zcb,+zcmp,+zcmt", "rvc", |m| m.starts_with("cm.")),
    ];
    for (name, target, features, rvc, pick) in groups {
        let lines: Vec<&str> = text.lines().filter(|l| l.contains(":\t") && pick(&mnemonic(l))).collect();
        assert!(!lines.is_empty(), "no {name} lines");
        let body = format!("{}\n{}\n", head.join("\n"), lines.join("\n"));
        std::fs::write(tmp.join(format!("{name}.s")), format!(".option {rvc}\n.option norelax\n{body}")).unwrap();
        std::fs::write(
            tmp.join(format!("{name}.rs")),
            format!("#![no_std]\ncore::arch::global_asm!(include_str!(\"{name}.s\"), options(raw));\n"),
        )
        .unwrap();
        let o = tmp.join(format!("{name}.o"));
        let out = Command::new("rustc")
            .args(["--target", target, "--crate-type", "lib", "--emit", "obj", "-C"])
            .arg(format!("target-feature={features}"))
            .arg("-o")
            .arg(&o)
            .arg(tmp.join(format!("{name}.rs")))
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("can't find crate for `core`") {
            eprintln!("rustc has no {target} target; skipping {name}");
            continue;
        }
        assert!(out.status.success(), "rustc:\n{err}");
        let ours = Assembler::new(&t).assemble(&body, Some(Syntax::Elf)).and_then(|a| a.file(&t)).unwrap();
        let wrong = differences(&t, &body, &ours, &std::fs::read(&o).unwrap(), riscv_instructions);
        assert!(wrong.is_empty(), "these differ ({name}):\n{}", wrong.join("\n"));
    }
}
/// The extensions the RISC-V description's instructions need.
const RISCV_FEATURES: &str = "+m,+a,+f,+d,+zicsr,+zifencei,+zba,+zbb,+zbs,+zbc,+zbkb,+zbkc,+zbkx,+zicond,+zfa,+zfh,\
+zawrs,+zacas,+zabha,+zicbom,+zicboz,+zicbop,+zihintntl,+zimop,+zknd,+zkne,+zknh,+zksed,+zksh,+svinval,+zicntr,\
+zalasr,+experimental-zicfilp,+experimental-zicfiss,+q,+zfbfmin,+h,+sdext,+smrnmi,+ssctr,+v,+zvbb,+zvbc,\
+zvkg,+zvkned,+zvknha,+zvknhb,+zvksed,+zvksh,+zvfh,+zvfbfmin,+zvfbfwma";
/// And those of its compressed instructions.
const RISCV_C_FEATURES: &str = "+m,+a,+f,+d,+zicsr,+zba,+zbb,+zihintntl,+zimop,+experimental-zicfiss,+zcb,+zcmop";

/// `text` with each comma, and the blanks around it, written as `comma`.
fn commas(text: &str, comma: &str) -> String {
    let line = |l: &str| l.split(',').map(|p| p.trim_matches(' ')).collect::<Vec<_>>().join(comma) + "\n";
    text.lines().map(line).collect()
}

/// Lines a person or inline assembly writes, whose operands go through more
/// than the templates: other spellings, pseudo-instructions, expressions,
/// numeric labels; with commas in brackets and braces.
const RISCV_LINES: &str = "1: add a0, a0, a1
addi a0, a0, -12
add a0, a0, 4
slli a0, a0, (1 << 3)
li t0, 0x12345678
ld a0, 8(sp)
sd a0, (sp)
lr.w a0, (a1)
amoadd.w.aqrl a0, a1, (a2)
fence rw, w
fence iorw, iorw
csrrw a0, mstatus, a1
csrw mstatus, a0
fcvt.w.s a0, fa0, rtz
fmadd.d fa0, fa1, fa2, fa3, rne
vsetvli t0, a0, e32, m1, ta, ma
vadd.vv v1, v2, v3, v0.t
beq a0, a1, 1b
bgt a0, a1, 1b # a, comment
jalr ra, a0, 4
";
const AARCH64_LINES: &str = "1: add x0, x0, x1
add x0, x0, #1, lsl #12
add x0, x0, 5
add x0, x1, w2, uxtw #2
ldr x0, [x1]
ldr x0, [x1, 8]!
ldr x0, [x1, x2, lsl #3]
stp x29, x30, [sp, #-16]!
ldp x29, x30, [sp], #16
st2d { z0.d, z1.d }, p0, [x0]
CSEL X0, XZR, X9, NE
tbz w0, #3, 1b // a, comment
mov v0.s[1], w1
ccmp x0, x1, #4, eq
movk x0, #1, lsl #16
ldapr x0, [x1]
stlxr w2, x0, [x1] /* a, comment */
";
const X86_LINES: &str = "1: addq %rax, %rbx
mov %rbx, %rsi
movl $5, %eax
movq (%rax,%rbx,4), %rcx
movq 8(%rax,%rbx,4), %rcx
mov %ecx, (%rax)
mov %ecx, (%rax,%rbx)
mov %ecx, 8(%rax,%rbx)
lea -8(%rbp), %rax
imulq $3, %rax, %rbx
lock cmpxchgq %rcx, (%rdx)
pshufd $1, %xmm0, %xmm1
vaddps (%rax,%rcx,8), %ymm1, %ymm2
cmovzq %rax, %rbx
shldq $3, %rax, %rbx # a, comment
";

const GFX1151_LINES: &str = "v_add_f32_e32 v0, v1, v2
v_pk_add_f16 v0, v1, v2 op_sel_hi:[0,1]
v_pk_mad_i16 v0, v1, v2, v3 op_sel:[1,0,0] op_sel_hi:[1,1,0]
v_dual_add_f32 v0, v1, v2 :: v_dual_mul_f32 v3, v4, v5
s_load_b64 s[0:1], s[2:3], 0x8
";

/// However the commas of `lines` are written, and if `sampled` those of a
/// sample of each of the description's instructions (too slow for x86's and
/// gfx1151's), the object is the same; and `lines`, with no space after
/// any, are what clang makes of them (where there is clang).
fn commas_are_free(dir: &str, lines: &str, sampled: bool, clang: &[&str]) {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let t = Target::load_path(root.join("targets").join(dir).to_str().unwrap()).unwrap();
    let asm = Assembler::new(&t);
    let object = |text: &str| asm.assemble(text, Some(Syntax::Elf)).and_then(|a| a.file(&t));
    let sample = if sampled { epitome_codegen::check::sample_assembly(&t, Syntax::Elf, 1) } else { String::new() };
    for text in [lines, sample.as_str()] {
        let want = object(text).unwrap_or_else(|e| panic!("{dir}, as written: {e}"));
        for comma in [",", ", ", " ,\t "] {
            let got = object(&commas(text, comma)).unwrap_or_else(|e| panic!("{dir}, commas {comma:?}: {e}"));
            assert!(got == want, "{dir}: with commas {comma:?}, another object");
        }
    }
    if clang.is_empty() || !Command::new("clang").arg("--version").output().is_ok_and(|o| o.status.success()) {
        return;
    }
    let tmp = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("assemblers");
    std::fs::create_dir_all(&tmp).unwrap();
    let (s, o) = (tmp.join(format!("commas.{dir}.s")), tmp.join(format!("commas.{dir}.o")));
    let tight = commas(lines, ",");
    std::fs::write(&s, &tight).unwrap();
    let out = Command::new("clang").args(clang).arg("-c").arg(&s).arg("-o").arg(&o).output().unwrap();
    assert!(out.status.success(), "clang:\n{}", String::from_utf8_lossy(&out.stderr));
    let bytes = |d: &[u8]| d.iter().map(|&b| b as u32).collect();
    let (ours, theirs) = (object(&tight).unwrap(), std::fs::read(&o).unwrap());
    assert_eq!(code(&ours, &t, bytes), code(&theirs, &t, bytes), "{dir}: clang makes other code");
}

#[test]
fn commas_are_free_on_riscv() {
    commas_are_free("riscv64", RISCV_LINES, true, &["--target=riscv64-linux-gnu", "-march=rv64imafdv", "-mno-relax"]);
}

#[test]
fn commas_are_free_on_aarch64() {
    commas_are_free("aarch64", AARCH64_LINES, true, &["--target=aarch64-linux-gnu", "-march=armv9-a"]);
}

#[test]
fn commas_are_free_on_x86() {
    commas_are_free("x86_64", X86_LINES, false, &["--target=x86_64-linux-gnu"]);
}

/// Machines whose templates have commas without a space: gfx1151's
/// `op_sel:[0,1]`, and R600's `T1.X,` with perhaps ` Pred_sel_zero` after.
#[test]
fn commas_are_free_on_gpus() {
    commas_are_free("gfx1151", GFX1151_LINES, false, &[]);
    commas_are_free("r600", "", true, &[]);
}
