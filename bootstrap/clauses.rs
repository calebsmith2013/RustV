// SPDX-License-Identifier: GPL-3.0-only
//! Normalize where clauses before discovering declarations. Preserve the
//! original source locations on the bound names for diagnostics and fixes.
use super::constants::{Failure, Source};
#[cfg(not(rv_scanner))]
use std::collections::BTreeMap;

#[cfg(not(rv_scanner))]
pub(super) struct Bound {
    pub insert: usize,
    pub append: bool,
    pub start: usize,
    pub end: usize,
}

#[cfg(not(rv_scanner))]
pub(super) struct Clause {
    pub keyword: usize,
    pub end: usize,
    pub bounds: Vec<Bound>,
}

#[cfg(not(rv_scanner))]
pub(super) type Plan = std::result::Result<Vec<Clause>, (usize, String)>;

#[cfg(not(rv_scanner))]
fn bound_end(words: &[String], start: usize, end: usize) -> usize {
    let mut depth = 0usize;
    for pos in start..end {
        match words[pos].as_str() {
            "," | ">" | "=" if depth == 0 => return pos,
            "<" | "[" | "(" => depth += 1,
            ">" if pos > 0 && words[pos - 1] == "-" => (),
            ")" | "]" | ">" if depth == 0 => return pos,
            ")" | "]" | ">" => depth -= 1,
            _ => (),
        }
    }
    end
}

#[cfg(not(rv_scanner))]
fn parse(words: &mut Vec<String>) -> Plan {
    let mut clauses = Vec::new();
    let mut start = 0;
    let token = |i| words.get(i).map(String::as_str).unwrap_or("");
    while start < words.len() {
        let open = match token(start) {
            "impl" => start + 1,
            "fn" | "struct" | "enum" | "trait" | "type" => start + 2,
            _ => {
                start += 1;
                continue;
            }
        };
        let end = super::symbols::header_end(words, start + 1);
        start = end;
        let mut nesting = 0usize;
        let Some(keyword) = (open..end).find(|&pos| {
            match token(pos) {
                "(" => nesting += 1,
                ")" => nesting = nesting.saturating_sub(1),
                _ => (),
            }
            nesting == 0 && token(pos) == "where"
        }) else {
            continue;
        };
        if token(open) != "<" {
            return Err((keyword, "where requires a generic declaration".into()));
        }
        let mut args = BTreeMap::new();
        let mut pos = open + 1;
        while pos < keyword && token(pos) != ">" {
            let next = bound_end(words, pos, keyword);
            if next == pos {
                break;
            }
            args.insert(token(pos), (next, next > pos + 1));
            if token(next) != "," {
                break;
            }
            pos = next + 1;
        }
        let mut bounds = Vec::new();
        pos = keyword + 1;
        while pos < end && token(pos) != "=" {
            let name = token(pos);
            let Some((insert, append)) = args.get_mut(name) else {
                return Err((
                    pos,
                    format!("unknown type parameter {name} in where clause"),
                ));
            };
            if token(pos + 1) != ":" {
                return Err((pos + 1, format!("expected : after {name} in where clause")));
            }
            let first = pos + 2;
            pos = bound_end(words, first, end);
            if pos == first {
                return Err((pos, format!("expected a bound for {name} in where clause")));
            }
            bounds.push(Bound {
                insert: *insert,
                append: *append,
                start: first,
                end: pos,
            });
            *append = true;
            if token(pos) != "," {
                break;
            }
            pos += 1;
        }
        if bounds.is_empty() {
            return Err((pos, "expected a type parameter after where".into()));
        }
        clauses.push(Clause {
            keyword,
            end: pos,
            bounds,
        });
    }
    Ok(clauses)
}

#[cfg(not(rv_scanner))]
pub(super) fn lower(file: usize, source: &mut Source) -> std::result::Result<(), Failure> {
    let clauses = parse(&mut source.words).map_err(|(pos, reason)| (file, pos, reason))?;
    if clauses.is_empty() {
        return Ok(());
    }
    let mut add = BTreeMap::<usize, Vec<Bound>>::new();
    let mut omit = BTreeMap::new();
    for clause in clauses {
        omit.insert(clause.keyword, clause.end);
        for bound in clause.bounds {
            add.entry(bound.insert).or_default().push(bound);
        }
    }
    let mut out = Source::default();
    let mut pos = 0;
    while pos < source.words.len() {
        if let Some(end) = omit.remove(&pos) {
            pos = end;
            continue;
        }
        for bound in add.remove(&pos).into_iter().flatten() {
            out.words.push(if bound.append { "+" } else { ":" }.into());
            out.starts.push(source.starts[bound.start - 1]);
            out.words
                .extend_from_slice(&source.words[bound.start..bound.end]);
            out.starts
                .extend_from_slice(&source.starts[bound.start..bound.end]);
        }
        out.words.push(std::mem::take(&mut source.words[pos]));
        out.starts.push(source.starts[pos]);
        pos += 1;
    }
    *source = out;
    Ok(())
}

#[cfg(rv_scanner)]
pub(super) fn lower(file: usize, source: &mut Source) -> std::result::Result<(), Failure> {
    use super::scanner::{rv_where_clauses, rv_where_layout, with_words};
    let size = source.words.len();
    let slices = with_words(&mut source.words, |words| {
        rv_where_layout(size as u64, rv_where_clauses(words))
    }).map_err(|(pos, reason)| (file, pos as usize, reason))?.into_vec();
    if slices.is_empty() { return Ok(()); }
    // Each retained token occurs once. Move its string and reuse its
    // original byte offset even if the declaration order changed.
    let mut out = Source::default();
    out.words.reserve(size);
    out.starts.reserve(size);
    for part in slices {
        let start = part.p_start as usize;
        let end = part.p_end as usize;
        if !part.p_marker.is_empty() {
            out.words.push(part.p_marker);
            out.starts.push(source.starts[start - 1]);
        }
        out.words.extend(source.words[start..end].iter_mut().map(std::mem::take));
        out.starts.extend_from_slice(&source.starts[start..end]);
    }
    *source = out;
    Ok(())
}
