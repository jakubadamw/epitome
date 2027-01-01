//! Short forms: instructions replaced by others that do the same in fewer
//! bytes, where the description pairs them (`!target.short-forms`) and the
//! function has the feature each pair names. They are RISC-V's compressed
//! instructions, two bytes for four:
//!
//! ```text
//! !{!"c", !"add {d}, {d}, {m}", !"c.add {d}, {m}"}
//! ```
//!
//! Both are written as assembly, with the operands they share named alike;
//! a register or a number is that one and no other. The first is every
//! entry the code generator has that is written so (`add` of integers and
//! of pointers), and the second the entry for it, whose encoding says what
//! fits: a pair is used where the second encodes, and decodes to the same
//! operands. The first pair that fits is taken.
//!
//! This comes last, when registers, frames and the order of blocks are
//! settled: what it changes is only the instructions' names and sizes. A
//! branch's short form reaches less far (`c.beqz` 256 bytes), so branches
//! are done after all else: every one that has a short form is taken to
//! have it, and those that then do not reach go back to the long one until
//! the rest all reach, which is what assemblers arrive at too.

use std::collections::HashMap;

use crate::enc::Env;
use crate::features::Features;
use crate::mir::*;
use crate::target::{Kind, Target};

/// What an operand of the short form is.
#[derive(Clone, Debug, PartialEq)]
enum Source {
    /// The long form's operand.
    Operand(usize),
    /// A register or a number the template names.
    Fixed(MOp),
}

/// A pair, for one entry of its long form.
#[derive(Clone, Debug)]
pub struct ShortForm {
    pub feature: String,
    pub short: usize,
    /// The short form's operands.
    operands: Vec<Source>,
    /// What the long form's must be.
    fixed: Vec<(usize, MOp)>,
    /// Those of the long form's that must be the same.
    same: Vec<(usize, usize)>,
}

/// The pairs, by the long form's entry, in the description's order.
pub type ShortForms = HashMap<usize, Vec<ShortForm>>;

/// A template's mnemonic and operands: `ld {d}, {off}({n})` is `ld`, `{d}`,
/// `{off}` and `{n}`.
fn tokens(template: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0, None);
    for (k, c) in template.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if depth == 0 && matches!(c, ' ' | '\t' | ',' | '(' | ')') {
            out.extend(start.take().map(|s| &template[s..k]));
        } else if start.is_none() {
            start = Some(k);
        }
    }
    out.extend(start.map(|s| &template[s..]));
    out
}

/// The operand a token writes (`{d}`, or `{=(imm>>12)&1048575}`: part of
/// one), by `names`.
fn operand_of(token: &str, names: &[&str]) -> Option<usize> {
    let inner = token.strip_prefix('{')?.strip_suffix('}')?;
    let word = |w: &str| names.iter().position(|n| *n == w);
    word(inner).or_else(|| inner.split(|c: char| !c.is_alphanumeric() && c != '_').find_map(word))
}

/// The register or number `token` is.
fn literal(t: &Target, token: &str) -> Option<MOp> {
    if let Ok(v) = token.parse() {
        return Some(MOp::Imm(v));
    }
    let m = &t.machine;
    (0..m.classes.len()).find_map(|c| {
        let k = m.classes[c].names.iter().position(|n| n == token)?;
        Some(MOp::Reg(Reg::P(m.phys(crate::target::Class(c as u8), k as i64))))
    })
}

/// The description's pairs, each matched with the entries it is of, or why
/// one is of none.
pub fn read(t: &Target) -> Result<ShortForms, String> {
    let mut out = ShortForms::new();
    for (feature, long, short) in &t.machine.short_forms {
        let bad = |why: &str| format!("!target.short-forms: `{long}` as `{short}`: {why}");
        let (lt, st) = (tokens(long), tokens(short));
        let entries = |mnemonic: &str, n: usize| {
            let mnemonic = mnemonic.to_string();
            (0..t.instrs.len()).filter(move |&i| {
                let asm = &t.instrs[i].asm;
                asm.starts_with(&mnemonic)
                    && matches!(tokens(asm)[..], [m, ..] if m == mnemonic)
                    && tokens(asm).len() == n
            })
        };
        let names = |i: usize| t.instrs[i].operands.iter().map(|o| o.name.as_str()).collect::<Vec<_>>();
        // The short form's entry, and each operand as the pair writes it.
        let s = entries(st[0], st.len()).next().ok_or_else(|| bad("no entry is written as the second"))?;
        let sn = names(s);
        let mut written: Vec<Option<&str>> = vec![None; sn.len()];
        for (ours, theirs) in st[1..].iter().zip(&tokens(&t.instrs[s].asm)[1..]) {
            match operand_of(theirs, &sn) {
                Some(k) => written[k] = Some(ours),
                None if ours == theirs => {}
                None => return Err(bad("no entry is written as the second")),
            }
        }
        let mut found = false;
        'entry: for l in entries(lt[0], lt.len()).filter(|&i| !t.instrs[i].asm_only && t.instrs[i].reloc.is_none()) {
            let ln = names(l);
            let mut form =
                ShortForm { feature: feature.clone(), short: s, operands: vec![], fixed: vec![], same: vec![] };
            let mut bound: HashMap<&str, Source> = HashMap::new();
            for (ours, theirs) in lt[1..].iter().zip(&tokens(&t.instrs[l].asm)[1..]) {
                let source = match operand_of(theirs, &ln) {
                    Some(k) => Source::Operand(k),
                    None => match literal(t, theirs) {
                        Some(x) => Source::Fixed(x),
                        None => continue 'entry,
                    },
                };
                if !ours.starts_with('{') {
                    let want = literal(t, ours).ok_or_else(|| bad(&format!("{ours} is no register or number")))?;
                    match source {
                        Source::Operand(k) => form.fixed.push((k, want)),
                        Source::Fixed(x) if x == want => {}
                        Source::Fixed(_) => continue 'entry,
                    }
                    continue;
                }
                match (bound.get(ours), &source) {
                    (None, _) => {
                        bound.insert(ours, source);
                    }
                    (Some(Source::Operand(a)), Source::Operand(b)) => form.same.push((*a, *b)),
                    (Some(Source::Operand(a)), Source::Fixed(x)) => form.fixed.push((*a, x.clone())),
                    (Some(Source::Fixed(x)), Source::Operand(b)) => form.fixed.push((*b, x.clone())),
                    (Some(a), b) if a == b => {}
                    _ => continue 'entry,
                }
            }
            for w in &written {
                let w = w.ok_or_else(|| bad("an operand of the second is not written"))?;
                form.operands.push(match bound.get(w) {
                    Some(x) => x.clone(),
                    None => Source::Fixed(literal(t, w).ok_or_else(|| bad(&format!("the first has no {w}")))?),
                });
            }
            found = true;
            out.entry(l).or_default().push(form);
        }
        if !found {
            return Err(bad("no entry of the code generator's is written as the first"));
        }
    }
    Ok(out)
}

/// `inst`'s short form, if it has one that holds its operands, with a label
/// `distance` away.
fn shorter(t: &Target, on: &Features, inst: &MInst, distance: i64) -> Option<MInst> {
    let Opcode::Instr(l) = inst.op else { return None };
    let long = &t.instrs[l];
    t.short_forms.get(&l)?.iter().find_map(|form| {
        let fits = on.contains(&form.feature)
            && form.fixed.iter().all(|(k, x)| inst.ops[*k] == *x)
            && form.same.iter().all(|&(a, b)| inst.ops[a] == inst.ops[b]);
        if !fits {
            return None;
        }
        let mut ops: Vec<MOp> = form
            .operands
            .iter()
            .map(|s| match s {
                Source::Operand(k) => inst.ops[*k].clone(),
                Source::Fixed(x) => x.clone(),
            })
            .collect();
        let short = &t.instrs[form.short];
        let mut env = Env::new();
        for (o, op) in short.operands.iter().zip(&ops) {
            let v = match op {
                MOp::Reg(Reg::P(r)) => t.machine.index(*r),
                MOp::Imm(v) => *v,
                MOp::Label(_) => distance,
                _ => return None,
            };
            env.insert(o.name.clone(), v);
        }
        // (A field may leave out bits it takes to be 0, an offset's low
        // ones: they must be.)
        let bytes = short.encode(&env)?;
        let (back, _) = short.decode(&bytes)?;
        if env.iter().any(|(k, v)| back.get(k) != Some(v)) {
            return None;
        }
        // A call's landing pad comes after its operands.
        ops.extend(inst.ops[long.operands.len()..].iter().cloned());
        Some(MInst { op: Opcode::Instr(form.short), ops, size: 0, ..inst.clone() })
    })
}

/// Where a branch goes: the label that is one of its operands (not a call's
/// landing pad).
fn target_of(t: &Target, inst: &MInst) -> Option<usize> {
    let Opcode::Instr(k) = inst.op else { return None };
    let at = t.instrs[k].operands.iter().position(|o| o.kind == Kind::Label)?;
    if let MOp::Label(b) = inst.ops[at] { Some(b) } else { None }
}

/// Every instruction but the branches. Returns how many were shortened.
pub fn instructions(t: &Target, on: &Features, f: &mut MFunc) -> usize {
    if t.short_forms.is_empty() {
        return 0;
    }
    let mut made = 0;
    for inst in f.blocks.iter_mut().flat_map(|b| &mut b.insts) {
        if target_of(t, inst).is_none()
            && let Some(short) = shorter(t, on, inst, 0)
        {
            *inst = short;
            made += 1;
        }
    }
    made
}

/// The branches, once every other instruction's size is known
/// (`set_sizes`). Returns how many were shortened.
pub fn branches(t: &Target, on: &Features, f: &mut MFunc) -> usize {
    if t.short_forms.is_empty() {
        return 0;
    }
    // Inline assembly is as long as it likes: no branch over it is short.
    const FAR: i64 = 1 << 20;
    let mut size: Vec<Vec<i64>> = f
        .blocks
        .iter()
        .map(|b| b.insts.iter().map(|i| if matches!(i.op, Opcode::Asm { .. }) { FAR } else { f.bytes(i) }).collect())
        .collect();
    let mut short: Vec<(usize, usize, usize)> = Vec::new();
    for (bi, b) in f.blocks.iter().enumerate() {
        for (k, inst) in b.insts.iter().enumerate() {
            if let Some(to) = target_of(t, inst)
                && let Some(s) = shorter(t, on, inst, 0)
                && let Opcode::Instr(i) = s.op
            {
                size[bi][k] = t.instrs[i].enc.alts[0].len as i64;
                short.push((bi, k, to));
            }
        }
    }
    loop {
        let mut pc = 0;
        let at: Vec<Vec<i64>> = size
            .iter()
            .map(|b| {
                let mut row = vec![pc];
                row.extend(b.iter().map(|n| {
                    pc += n;
                    pc
                }));
                row
            })
            .collect();
        let before = short.len();
        short.retain(|&(bi, k, to)| {
            let inst = &f.blocks[bi].insts[k];
            let fits = shorter(t, on, inst, at[to][0] - at[bi][k]).is_some();
            if !fits {
                size[bi][k] = f.bytes(inst);
            }
            fits
        });
        if short.len() == before {
            for &(bi, k, to) in &short {
                let inst = &mut f.blocks[bi].insts[k];
                *inst = shorter(t, on, inst, at[to][0] - at[bi][k]).expect("it fitted");
            }
            return before;
        }
    }
}
