//! Compiles C programs for RISC-V with epitome-llc and runs them on QEMU,
//! with a RISC-V C library: what `riscv.rs` cannot do on its own machine
//! (shared libraries, and a real linker and loader).
//!
//! For each `tests/programs/NAME.c` of `PROGRAMS` and its `NAME.main.c`, in
//! several configurations (clang -O0, that through epitome-opt, and -O2,
//! all at fixed addresses; `-fPIE`, linked into a program loaded anywhere;
//! and `-fPIC`, linked into a shared library the main calls), the test:
//!
//! 1. compiles clang's IR for `riscv64-linux-gnu` to assembly, assembles it
//!    with epitome-as, links it with the main (built by clang), runs it,
//!    and checks it prints what clang's build of both prints;
//! 2. checks the object we write ourselves is the one epitome-as makes, and
//!    that clang's assembler makes the same code and relocations;
//! 3. reads our object back with epitome-objdump's code, which must give
//!    our assembly.
//!
//! Needs clang with its RISC-V back end, ld.lld, qemu-riscv64 and a RISC-V
//! glibc (Debian's `gcc-riscv64-linux-gnu` and `libc6-dev-riscv64-cross`),
//! and is skipped without them.

use std::path::Path;
use std::process::Command;

use epitome_codegen::abi::Syntax;
use epitome_codegen::assembler::Assembler;
use epitome_codegen::objdump::{self, Image};
use epitome_codegen::target::Target;
use epitome_codegen::{Options, compile, elf};

/// All but `atomics_lib`, which stops QEMU by a misaligned atomic load
/// (clang's build does too), and `half` (no `_Float16`).
const PROGRAMS: &[&str] = &[
    "atomics", "basic", "bits", "calls", "divs", "floats", "frames", "hfa", "loops", "structs", "tails", "tls",
    "varargs", "vectors", "vla", "wide",
];

/// What epitome-objdump writes one of for the other: the same instruction.
const ALIASES: &[(&str, &str)] = &[
    ("mv", "addi"),
    ("li", "addi"),
    ("neg", "sub"),
    ("negw", "subw"),
    ("sext.w", "addiw"),
    ("seqz", "sltiu"),
    ("snez", "sltu"),
    ("j", "jal"),
];

const SYSROOT: &str = "/usr/riscv64-linux-gnu";

fn run(cmd: &mut Command) -> Result<String, String> {
    let out = cmd.output().map_err(|e| format!("{cmd:?}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{cmd:?} failed ({}):\n{}{}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn clang() -> Command {
    let mut c = Command::new("clang");
    // (Without V, and our half of a program has no compressed code.)
    c.args(["--target=riscv64-linux-gnu", "-march=rv64imafd", "-mabi=lp64d", "-mno-relax"]);
    c.args(["-fno-math-errno", "-Wno-unused-command-line-argument"]);
    c
}

fn qemu(exe: &Path) -> Result<String, String> {
    run(Command::new("qemu-riscv64").args(["-L", SYSROOT]).arg(exe))
}

/// The code of an object's `.text`, and its relocations: one against a
/// local symbol as the place it is, which an assembler may name by that
/// symbol, by one of its own (an `auipc`'s label) or by the section.
fn text_of(t: &Target, bytes: &[u8]) -> Result<(Vec<u8>, Vec<(u64, String, String, i64)>), String> {
    let f = elf::read(bytes)?;
    let s = f.sections.iter().find(|s| s.name == ".text").ok_or("no .text")?;
    let mut relocs: Vec<_> = s
        .relocs
        .iter()
        .map(|r| {
            let sym = &f.symbols[r.sym as usize];
            let (target, addend) = match f.sections.get(sym.shndx as usize) {
                Some(s) if sym.bind == elf::STB_LOCAL && sym.shndx != 0 => (&s.name, sym.value as i64 + r.addend),
                _ => (&sym.name, r.addend),
            };
            (r.offset, t.machine.elf_name(r.rel_type).to_string(), target.clone(), addend)
        })
        .collect();
    relocs.sort();
    Ok((s.data.clone(), relocs))
}

fn check_program(t: &Target, dir: &Path, tmp: &Path, name: &str) -> Result<(), String> {
    let src = dir.join(format!("{name}.c"));
    let main = dir.join(format!("{name}.main.c"));
    let text = std::fs::read_to_string(&src).unwrap();
    let wrap: &[&str] = if text.contains("// no-fwrapv") { &[] } else { &["-fwrapv"] };
    let tails = text.contains("// needs-tail-calls");
    let libs = ["-lm", "-latomic"];
    let reference = tmp.join(format!("{name}.ref"));
    run(clang().args(wrap).args(["-O2", "-no-pie"]).arg(&src).arg(&main).args(libs).arg("-o").arg(&reference))?;
    let want = qemu(&reference)?;
    let configs: &[(&str, &[&str])] = &[
        ("O0", &["-O0", "-Xclang", "-disable-O0-optnone", "-fno-pic"]),
        ("opt", &["-O0", "-Xclang", "-disable-O0-optnone", "-fno-pic"]),
        ("O2", &["-O2", "-fno-pic"]),
        ("pie", &["-O2", "-fPIE"]),
        ("pic", &["-O2", "-fPIC"]),
    ];
    for (config, flags) in configs {
        if tails && matches!(*config, "O0" | "opt") {
            continue;
        }
        let stem = format!("{name}.{config}");
        let ll = tmp.join(format!("{stem}.ll"));
        run(clang().args(wrap).args(*flags).args(["-S", "-emit-llvm"]).arg(&src).arg("-o").arg(&ll))?;
        let mut m =
            epitome_ir::parse_module(&std::fs::read_to_string(&ll).unwrap()).map_err(|e| format!("{stem}: {e:?}"))?;
        if *config == "opt" {
            epitome_opt::pipeline::run(&mut m, &epitome_opt::pipeline::Options { threads: 1, ..Default::default() });
            m = epitome_ir::parse_module(&m.to_string()).map_err(|e| format!("{stem}: reparse: {e:?}"))?;
        }
        let compiled = compile(t, &mut m, &Options::default()).map_err(|e| format!("{stem}: {e}"))?;
        let s = tmp.join(format!("{stem}.s"));
        std::fs::write(&s, &compiled.asm).unwrap();

        // 1. Ours, assembled by epitome-as, behaves as clang's build.
        let ours = Assembler::new(t)
            .assemble(&compiled.asm, Some(Syntax::Elf))
            .and_then(|a| a.file(t))
            .map_err(|e| format!("{stem}: epitome-as: {e}"))?;
        let obj = tmp.join(format!("{stem}.o"));
        std::fs::write(&obj, &ours).unwrap();
        let exe = tmp.join(&stem);
        match *config {
            // A shared library of ours, which the main is linked with. (ld.lld
            // refuses what cannot go in one: absolute addresses, and offsets
            // from the thread pointer.)
            "pic" => {
                let lib = tmp.join(format!("lib{stem}.so"));
                run(clang().args(["-fuse-ld=lld", "-shared"]).arg(&obj).arg("-o").arg(&lib))?;
                run(clang()
                    .arg("-O2")
                    .arg(&main)
                    .arg(&lib)
                    .arg(format!("-Wl,-rpath,{}", tmp.display()))
                    .args(libs)
                    .arg("-o")
                    .arg(&exe))?;
            }
            _ => {
                let how: &[&str] = if *config == "pie" { &["-fPIE", "-pie"] } else { &["-fno-pic", "-no-pie"] };
                run(clang()
                    .args(["-fuse-ld=lld", "-O2"])
                    .args(how)
                    .arg(&obj)
                    .arg(&main)
                    .args(libs)
                    .arg("-o")
                    .arg(&exe))?;
            }
        }
        let got = qemu(&exe)?;
        if got != want {
            return Err(format!("{stem}: output differs from clang's build; see {}", s.display()));
        }

        // 2. The object we write, and clang's assembler's.
        let direct = compiled.object_file(t).map_err(|e| format!("{stem}: {e}"))?;
        let canonical = |b: &[u8]| elf::read(b).map(|f| f.canonical(&t.machine));
        let (a, b) = (canonical(&direct)?, canonical(&ours)?);
        if a != b {
            let d = epitome_codegen::object::differences(&a, &b, 6);
            return Err(format!("{stem}: our object is not epitome-as's:\n{}", d.join("\n")));
        }
        let theirs = tmp.join(format!("{stem}.clang.o"));
        run(clang().arg("-c").arg(&s).arg("-o").arg(&theirs))?;
        let (oc, or) = text_of(t, &ours)?;
        let (tc, tr) = text_of(t, &std::fs::read(&theirs).unwrap())?;
        if oc != tc {
            let at = oc.iter().zip(&tc).position(|(a, b)| a != b).unwrap_or(oc.len().min(tc.len()));
            return Err(format!("{stem}: the code differs from clang's assembler's at byte {at:#x}"));
        }
        if let Some((a, b)) = or.iter().zip(&tr).find(|(a, b)| a != b) {
            return Err(format!("{stem}: the relocations differ from clang's assembler's: {a:?}, {b:?}"));
        }

        // 3. epitome-objdump reads our object back as our assembly.
        let img = Image::read(&ours, &t.machine)?;
        objdump::reads_back(t, &img, &compiled.asm, ALIASES).map_err(|e| format!("{stem}: {e}"))?;
    }
    Ok(())
}

/// Thread-local variables named directly (`tests/ir/thread_local_direct.ll`),
/// in a program and in a shared library.
fn check_direct(t: &Target, dir: &Path, tmp: &Path) -> Result<(), String> {
    let ir = std::fs::read_to_string(dir.join("thread_local_direct.ll")).unwrap();
    let main = dir.join("thread_local_direct.main.c");
    let ir = ir.replace("arm64-apple-macosx14.0.0", "riscv64-unknown-linux-gnu");
    let pic = format!("{ir}\n!llvm.module.flags = !{{!0}}\n!0 = !{{i32 8, !\"PIC Level\", i32 2}}\n");
    let mut outputs = Vec::new();
    for (name, text) in [("direct", &ir), ("direct.pic", &pic)] {
        let (ll, obj) = (tmp.join(format!("{name}.ll")), tmp.join(format!("{name}.o")));
        std::fs::write(&ll, text).unwrap();
        let mut m = epitome_ir::parse_module(text).map_err(|e| format!("{name}: {e:?}"))?;
        let compiled = compile(t, &mut m, &Options::default()).map_err(|e| format!("{name}: {e}"))?;
        std::fs::write(&obj, compiled.object_file(t)?).unwrap();
        let clangs = tmp.join(format!("{name}.ref.o"));
        run(clang().args(["-O2", "-c"]).arg(&ll).arg("-o").arg(&clangs))?;
        for obj in [&obj, &clangs] {
            let exe = obj.with_extension("exe");
            let mut link = clang();
            link.args(["-fuse-ld=lld", "-O2"]).arg(&main).arg("-o").arg(&exe);
            if name == "direct.pic" {
                let lib = obj.with_extension("so");
                run(clang().args(["-fuse-ld=lld", "-shared"]).arg(obj).arg("-o").arg(&lib))?;
                link.arg(&lib);
            } else {
                link.args(["-fno-pic", "-no-pie"]).arg(obj);
            }
            run(&mut link)?;
            outputs.push(qemu(&exe)?);
        }
    }
    match outputs.iter().all(|o| *o == outputs[1]) {
        true => Ok(()),
        false => Err(format!("direct: these differ:\n{}", outputs.join("\n"))),
    }
}

#[test]
fn riscv_programs_behave_the_same() {
    let has = |c: &str| Command::new(c).arg("--version").output().is_ok_and(|o| o.status.success());
    let targets = Command::new("clang").arg("-print-targets").output();
    let riscv = targets.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("riscv64"));
    let libc = Path::new(SYSROOT).join("lib/libc.so.6").exists() && Path::new(SYSROOT).join("include/stdio.h").exists();
    if !(riscv && libc && has("ld.lld") && has("qemu-riscv64")) {
        eprintln!("needs clang for RISC-V, ld.lld, qemu-riscv64 and a RISC-V glibc; skipping");
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let t = Target::load_path(root.join("targets/riscv64").to_str().unwrap()).unwrap();
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join("riscv_programs");
    std::fs::create_dir_all(&tmp).unwrap();
    let dir = root.join("tests/programs");
    let mut failed: Vec<String> =
        PROGRAMS.iter().filter_map(|name| check_program(&t, &dir, &tmp, name).err()).collect();
    failed.extend(check_direct(&t, &root.join("tests/ir"), &tmp).err());
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// A flat image (`flat`, for a machine with no loader) has a global offset
/// table of its own: a variable of the program's, reached through it.
#[test]
fn flat_images_have_an_offset_table() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let t = Target::load_path(root.join("targets/riscv64").to_str().unwrap()).unwrap();
    let ir = "target triple = \"riscv64-unknown-elf\"\n@x = global i64 42\n@y = internal global i64 7\n\
              define ptr @f() {\n  ret ptr @x\n}\ndefine ptr @g() {\n  ret ptr @y\n}\n";
    let mut m = epitome_ir::parse_module(ir).unwrap();
    let object = compile(&t, &mut m, &Options::default()).unwrap().object_file(&t).unwrap();
    let image = epitome_codegen::flat::link_riscv64(&[object], 0x1_0000, 0x1000, &[]).unwrap();
    let symbol = |name: &str| image.symbols.iter().find(|s| s.0 == name).unwrap().1;
    let word = |at: u64| {
        let o = (at - image.base) as usize;
        u64::from_le_bytes(image.bytes[o..o + 8].try_into().unwrap())
    };
    // Where `auipc`, then a load or an addition, at `at` leads.
    let reached = |at: u64| {
        let (hi, lo) = (word(at) as u32, (word(at) >> 32) as u32);
        at.wrapping_add((hi & 0xffff_f000) as i32 as u64).wrapping_add((lo as i32 >> 20) as u64)
    };
    assert_eq!(word(reached(symbol("f"))), symbol("x"));
    assert_eq!(word(symbol("x")), 42);
    assert_eq!(word(reached(symbol("g"))), 7);
}
