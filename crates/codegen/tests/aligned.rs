//! Frames with slots aligned to more than the stack pointer is
//! (`frame::realigns`), where the return address is in a register: AArch64
//! and RISC-V. (x86-64's: `x86_programs.rs`.)
//!
//! 1. Programs for Linux, each built by us and by clang from the same IR,
//!    linked with the same main (built by clang) and run under qemu, must
//!    print the same, and never that something is misaligned: locals with
//!    dynamic allocas, arguments on the stack and callee-saved registers
//!    (`x86/aligned.c`), and with the rest a frame may have
//!    (`aligned/frames.c`); exceptions through and into such frames
//!    (`aligned/landing.cpp`); and with SVE's slots (`aligned/scalable.ll`).
//!    They walk the stack by our unwind tables. Our assembler makes the
//!    same object of our assembly.
//! 2. What the frames are made of, read as assembly, on any machine.
//!
//! The first needs clang, `qemu-aarch64` or `qemu-riscv64`, and that
//! machine's C and C++ libraries as `aarch64-linux-gnu-g++` or
//! `riscv64-linux-gnu-g++` has them; what is not there is skipped.

use std::path::{Path, PathBuf};
use std::process::Command;

use epitome_codegen::assembler::Assembler;
use epitome_codegen::target::Target;
use epitome_codegen::{Options, compile};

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

fn have(cmd: &str) -> bool {
    Command::new(cmd).arg("--version").output().is_ok_and(|o| o.status.success())
}

fn tests() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn target(arch: &str) -> Target {
    match arch {
        "aarch64" => Target::aarch64(),
        _ => Target::load_path(tests().join("../targets").join(arch).to_str().unwrap()).unwrap(),
    }
}

/// Builds `src` (C, C++ or IR) with `flags` both ways, and runs both with
/// `main` under qemu with `cpu` its options.
fn check(t: &Target, arch: &str, src: &Path, main: &Path, flags: &[&str], cpu: &[&str]) -> Result<(), String> {
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("aligned");
    std::fs::create_dir_all(&tmp).unwrap();
    let name = src.file_stem().unwrap().to_string_lossy();
    let stem = format!("{name}.{arch}{}", flags.concat());
    let triple = format!("--target={arch}-linux-gnu");
    let ll = if src.extension().is_some_and(|e| e == "ll") {
        src.to_path_buf()
    } else {
        let ll = tmp.join(format!("{stem}.ll"));
        run(Command::new("clang").arg(&triple).args(flags).args(["-S", "-emit-llvm"]).arg(src).arg("-o").arg(&ll))?;
        ll
    };
    let mut m =
        epitome_ir::parse_module(&std::fs::read_to_string(&ll).unwrap()).map_err(|e| format!("{stem}: {e:?}"))?;
    let compiled = compile(t, &mut m, &Options::default()).map_err(|e| format!("{stem}: {e}"))?;
    let bytes = compiled.object_file(t).map_err(|e| format!("{stem}: {e}"))?;
    let assembled = Assembler::new(t)
        .assemble(&compiled.asm, None)
        .and_then(|a| a.file(t))
        .map_err(|e| format!("{stem}: epitome-as: {e}"))?;
    if assembled != bytes {
        return Err(format!("{stem}: epitome-as makes another object of our assembly"));
    }
    let (ours, theirs) = (tmp.join(format!("{stem}.o")), tmp.join(format!("{stem}.clang.o")));
    std::fs::write(&ours, bytes).unwrap();
    let sve: &[&str] = if name == "scalable" { &["-march=armv9-a"] } else { &[] };
    run(Command::new("clang").arg(&triple).args(sve).args(["-O2", "-c"]).arg(&ll).arg("-o").arg(&theirs))?;
    let mut out = Vec::new();
    for o in [&ours, &theirs] {
        let exe = o.with_extension("exe");
        run(Command::new("clang++")
            .arg(&triple)
            .args(["-static", "-O2", "-funwind-tables"])
            .args(if main.extension().is_some_and(|e| e == "c") { &["-x", "c"] } else { &["-x", "c++"] })
            .arg(main)
            .args(["-x", "none"])
            .arg(o)
            .arg("-o")
            .arg(&exe))?;
        // (A stack for the frames of 20MB.)
        let qemu = format!("qemu-{arch}");
        out.push(
            run(Command::new(qemu).args(["-s", "67108864"]).args(cpu).arg(&exe)).map_err(|e| format!("{stem}: {e}"))?,
        );
    }
    if out[0] != out[1] {
        return Err(format!("{stem} {cpu:?}: ours printed\n{}\nclang's\n{}", out[0], out[1]));
    }
    if out[0].contains("misaligned") || out[0].is_empty() {
        return Err(format!("{stem} {cpu:?}: both printed\n{}", out[0]));
    }
    Ok(())
}

fn check_all(arch: &str) {
    let needs = ["clang++".to_string(), format!("qemu-{arch}"), format!("{arch}-linux-gnu-g++")];
    if !needs.iter().all(|c| have(c)) {
        eprintln!("needs {}; skipping", needs.join(", "));
        return;
    }
    let t = &target(arch);
    let dir = tests();
    let configs: &[&[&str]] = &[
        &["-O0", "-Xclang", "-disable-O0-optnone"],
        &["-O2", "-fno-vectorize", "-fno-slp-vectorize", "-fno-unroll-loops"],
        &["-O2"],
        &["-O2", "-fPIC"],
    ];
    let programs = [
        ("x86/aligned.c", "x86/aligned.main.c"),
        ("aligned/frames.c", "aligned/frames.main.c"),
        ("aligned/landing.cpp", "aligned/landing.main.cpp"),
    ];
    let mut jobs: Vec<(&str, &str, &[&str], Vec<&str>)> = Vec::new();
    for (src, main) in programs {
        jobs.extend(configs.iter().map(|&flags| (src, main, flags, vec![])));
    }
    if arch == "aarch64" {
        for cpu in ["max,sve-default-vector-length=16", "max,sve-default-vector-length=256"] {
            jobs.push(("aligned/scalable.ll", "aligned/scalable.main.c", &[], vec!["-cpu", cpu]));
        }
    }
    let failures: Vec<String> = jobs
        .iter()
        .filter_map(|(src, main, flags, cpu)| check(t, arch, &dir.join(src), &dir.join(main), flags, cpu).err())
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn aligned_frames_behave_as_clangs_on_aarch64() {
    check_all("aarch64");
}

#[test]
fn aligned_frames_behave_as_clangs_on_riscv64() {
    check_all("riscv64");
}

/// The lines of `@f`, in assembly.
fn function(t: &Target, triple: &str, body: &str) -> Vec<String> {
    let src =
        format!("target triple = \"{triple}\"\ndeclare void @use(ptr)\ndefine void @f() {{\n{body}  ret void\n}}\n");
    let mut m = epitome_ir::parse_module(&src).unwrap();
    let asm = compile(t, &mut m, &Options::default()).unwrap().asm;
    asm.lines().map(|l| l.trim().to_string()).skip_while(|l| !l.ends_with("f:")).collect()
}

/// `want`, in order, among `lines`.
#[track_caller]
fn in_order(lines: &[String], want: &[&str]) {
    let mut rest = lines.iter();
    for w in want {
        assert!(rest.any(|l| l == w), "no `{w}` (after those before it) in\n{}", lines.join("\n"));
    }
}

#[test]
fn aligned_frames_round_sp_down() {
    let aligned = |n: u32| format!("  %a = alloca [64 x i8], align {n}\n  call void @use(ptr %a)\n");
    let a64 = target("aarch64");
    for (triple, call) in [("aarch64-unknown-linux-gnu", "bl use"), ("arm64-apple-macosx14.0.0", "bl _use")] {
        in_order(
            &function(&a64, triple, &aligned(64)),
            &[
                "stp x29, x30, [sp, #0]",
                "add x29, sp, #0",
                ".cfi_def_cfa x29, 16",
                "sub x14, sp, #64",
                "and sp, x14, #0xffffffffffffffc0",
                call,
                "add sp, x29, #0",
                "ldp x29, x30, [sp, #0]",
                "ret",
            ],
        );
        // No more than sp has: as it was.
        assert!(!function(&a64, triple, &aligned(16)).iter().any(|l| l.starts_with("and ")));
    }
    let rv = target("riscv64");
    let triple = "riscv64-unknown-linux-gnu";
    in_order(
        &function(&rv, triple, &aligned(64)),
        &[".cfi_def_cfa s0, 16", "addi t4, sp, -64", "andi sp, t4, -64", "jal ra, use", "addi sp, s0, 0", "ret"],
    );
    // More than andi's immediate holds.
    in_order(
        &function(&rv, triple, &aligned(4096)),
        &["addi t4, sp, -64", "lui t5, 1048575", "and sp, t4, t5", "jal ra, use"],
    );
}

/// A frame of more than AArch64's shifted add reaches (16MB) is made by an
/// add that takes sp: plain `add`'s register 31 is xzr.
#[test]
fn huge_frames_move_sp() {
    let body = "  %a = alloca [20000000 x i8]\n  call void @use(ptr %a)\n";
    let lines = function(&target("aarch64"), "aarch64-unknown-linux-gnu", body);
    in_order(&lines, &["add sp, sp, x15, uxtx", "bl use", "add sp, sp, x15, uxtx", "ret"]);
    assert!(!lines.iter().any(|l| l.contains("xzr")), "{}", lines.join("\n"));
}
