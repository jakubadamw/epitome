//! Runs RISC-V LP64D code built by us against the same built by clang.
//!
//! `riscv/abi/callee.c` has functions of more floating-point arguments than
//! fa0-fa7 hold, which the psABI then passes as integers are (in a0-a7,
//! then on the stack), and of two-register structs split between a7 and the
//! stack; `caller.c` calls them, and `main.c` (always clang's)
//! calls `caller.c` and prints the results. Each of `callee.c` and
//! `caller.c` is built both by us, from clang's IR for
//! `riscv64-linux-gnu`, and by clang; every pairing is linked, run under
//! `qemu-riscv64`, and must print what clang's with clang's does.
//!
//! That test is skipped where clang cannot build programs for RISC-V (it
//! needs Debian's `gcc-riscv64-linux-gnu`, or a C library like it) or
//! `qemu-riscv64` (`qemu-user`) is not installed. The other needs no tools.

use std::path::{Path, PathBuf};
use std::process::Command;

use epitome_codegen::target::Target;
use epitome_codegen::{Options, compile};

fn run(cmd: &mut Command) -> Result<String, String> {
    let out = cmd.output().map_err(|e| format!("{cmd:?}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{cmd:?} failed:\n{}", String::from_utf8_lossy(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn clang() -> Command {
    let mut c = Command::new("clang");
    // (Our code for RISC-V is not position-independent.)
    c.args(["--target=riscv64-linux-gnu", "-fno-pic", "-ffp-contract=off"]);
    c
}

fn riscv() -> Target {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("targets/riscv64");
    Target::load_path(dir.to_str().unwrap()).unwrap()
}

/// Links `objects` and runs the program.
fn link_and_run(objects: &[&Path], exe: &Path) -> Result<String, String> {
    run(clang().arg("-static").args(objects).arg("-o").arg(exe))?;
    run(Command::new("qemu-riscv64").arg(exe))
}

/// Whether the tools are here: a program of nothing builds and runs.
fn tools(tmp: &Path) -> Result<(), String> {
    let src = tmp.join("nothing.c");
    std::fs::write(&src, "#include <stdio.h>\nint main(void) { return 0; }\n").unwrap();
    link_and_run(&[&src], &tmp.join("nothing")).map(|_| ())
}

#[test]
fn arguments_past_the_registers_agree_with_clang() {
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("riscv-abi");
    std::fs::create_dir_all(&tmp).unwrap();
    if let Err(e) = tools(&tmp) {
        eprintln!("no clang for RISC-V, or no qemu-riscv64; skipping ({e})");
        return;
    }
    let t = riscv();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/riscv/abi");
    let main = tmp.join("main.o");
    run(clang().args(["-O1", "-c"]).arg(dir.join("main.c")).arg("-o").arg(&main)).unwrap();
    let mut failures = Vec::new();
    for opt in ["-O0", "-O2"] {
        // Each file's object from clang, and ours.
        let build = |name: &str| -> [PathBuf; 2] {
            let src = dir.join(format!("{name}.c"));
            let theirs = tmp.join(format!("{name}{opt}.clang.o"));
            run(clang().args([opt, "-c"]).arg(&src).arg("-o").arg(&theirs)).unwrap();
            let ll = tmp.join(format!("{name}{opt}.ll"));
            run(clang().args([opt, "-S", "-emit-llvm"]).arg(&src).arg("-o").arg(&ll)).unwrap();
            let mut m = epitome_ir::parse_module(&std::fs::read_to_string(&ll).unwrap()).unwrap();
            let compiled = compile(&t, &mut m, &Options::default()).unwrap_or_else(|e| panic!("{name} {opt}: {e}"));
            let ours = tmp.join(format!("{name}{opt}.ours.o"));
            std::fs::write(&ours, compiled.object_file(&t).unwrap()).unwrap();
            [theirs, ours]
        };
        let (callees, callers) = (build("callee"), build("caller"));
        let exe = tmp.join(format!("program{opt}"));
        let want = link_and_run(&[&main, &callees[0], &callers[0]], &exe).unwrap();
        assert!(want.lines().count() > 10, "{want}");
        for (callee, caller) in [(1, 0), (0, 1), (1, 1)] {
            let who = ["clang's", "our"];
            let what = format!("{opt}, {} callee, {} caller", who[callee], who[caller]);
            match link_and_run(&[&main, &callees[callee], &callers[caller]], &exe) {
                Ok(out) if out == want => {}
                Ok(out) => {
                    let lines = out.lines().zip(want.lines()).filter(|(x, y)| x != y);
                    let lines: Vec<String> = lines.map(|(x, y)| format!("  {x} (clang: {y})")).collect();
                    failures.push(format!("{what}:\n{}", lines.join("\n")));
                }
                Err(e) => failures.push(format!("{what}: {e}")),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The instructions of function `name` of `asm`.
fn body<'a>(asm: &'a str, name: &str) -> Vec<&'a str> {
    let label = format!("{name}:");
    let lines = asm.lines().skip_while(|l| *l != label).skip(1);
    lines.map(str::trim).take_while(|l| !l.ends_with(':')).filter(|l| !l.is_empty() && !l.starts_with('.')).collect()
}

/// The ninth floating-point argument is in a0. One passed on from there to
/// another integer register is copied as an integer.
#[test]
fn ninth_floating_point_argument_is_in_a0() {
    for (ty, to) in [("double", "fmv.d.x"), ("float", "fmv.w.x")] {
        let eight = (0..8).map(|k| format!("{ty} %x{k}")).collect::<Vec<_>>().join(", ");
        let types = [ty; 10].join(", ");
        let text = format!(
            "target triple = \"riscv64-unknown-linux-gnu\"\n\
             declare {ty} @ten({types})\n\
             define {ty} @nine({eight}, {ty} %i) {{\n  ret {ty} %i\n}}\n\
             define {ty} @twice({eight}, {ty} %i) {{\n  \
             %r = tail call {ty} @ten({eight}, {ty} %i, {ty} %i)\n  ret {ty} %r\n}}\n"
        );
        let mut m = epitome_ir::parse_module(&text).unwrap();
        let asm = compile(&riscv(), &mut m, &Options::default()).unwrap().asm;
        assert_eq!(body(&asm, "nine"), [&format!("{to} fa0, a0"), "ret"], "{asm}");
        assert!(body(&asm, "twice").contains(&"mv a1, a0"), "{asm}");
    }
}
