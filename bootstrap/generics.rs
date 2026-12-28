// SPDX-License-Identifier: GPL-3.0-only
//! Token spans shared by declaration discovery and the bootstrap parser.
//! Keep nested commas out of the enclosing parameter list.

// Keep the original source positions for diagnostics and the separate
// type-shape reader. Only borrow names after selecting top-level slots.
#[derive(Default)]
pub(super) struct Parameters<'a> {
    pub names: Vec<&'a str>,
    pub length: Option<usize>,
    pub bounds: Vec<(usize, usize, &'a str)>,
    pub applied: Vec<(usize, usize)>,
}

#[cfg(rv_scanner)]
pub(super) fn after(words: &[String], start: usize) -> usize {
    super::scanner::rv_generic_close(
        start as u64, words.len() as u64, super::declarations::punctuation(words),
    ) as usize
}

#[cfg(rv_scanner)]
pub(super) fn read_header(words: &[String]) -> super::scanner::rv_GenericHeader {
    super::scanner::rv_generic_header(
        words.len() as u64, super::declarations::punctuation(words),
        |i| words[i as usize] == "const",
        |i| super::modules::ident(&words[i as usize]),
    )
}

#[cfg(rv_scanner)]
pub(super) fn parameters(words: &[String]) -> Parameters<'_> {
    if words.is_empty() { return Parameters::default(); }
    borrowed(words, &read_header(words))
}

#[cfg(rv_scanner)]
pub(super) fn borrowed<'a>(
    words: &'a [String], row: &super::scanner::rv_GenericHeader,
) -> Parameters<'a> {
    Parameters {
        names: row.p_names.as_slice().iter().map(|&i| words[i as usize].as_str()).collect(),
        length: row.p_length.map(|i| i as usize),
        bounds: row.p_bounds.as_slice().iter().map(|&(slot, i)|
            (slot as usize, i as usize, words[i as usize].as_str())).collect(),
        applied: row.p_applied.as_slice().iter().map(|&(slot, i)| (slot as usize, i as usize)).collect(),
    }
}

#[cfg(rv_scanner)]
pub(super) fn names(words: &[String]) -> Vec<&str> { parameters(words).names }

#[cfg(rv_scanner)]
pub(super) fn bounds(words: &[String]) -> impl Iterator<Item = (usize, usize, &str)> {
    parameters(words).bounds.into_iter()
}

#[cfg(not(rv_scanner))]
pub(super) fn parameters(words: &[String]) -> Parameters<'_> {
    let bounds: Vec<_> = bounds(words).collect();
    let applied = bounds.iter().filter_map(|&(slot, i, _)| {
        (words.len() >= 5 && words.get(i + 1).is_some_and(|w| w == "<")).then_some((slot, i))
    }).collect();
    Parameters { names: names(words), length: length_slot(words), bounds, applied }
}

#[cfg(not(rv_scanner))]
pub(super) fn after(words: &[String], start: usize) -> usize {
    if words.get(start).is_none_or(|word| word != "<") {
        return start;
    }
    let (mut depth, mut parens) = (1, 0usize);
    for (i, word) in words.iter().enumerate().skip(start + 1) {
        match word.as_str() {
            "(" => parens += 1,
            ")" => parens = parens.saturating_sub(1),
            "<" if parens == 0 => depth += 1,
            ">" if parens == 0 && words[i - 1] != "-" => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => (),
        }
    }
    words.len()
}

// Yield only top-level header tokens. Consumers use the original index
// to read each optional application and to report its exact location.
#[cfg(not(rv_scanner))]
pub(super) fn header(words: &[String]) -> impl Iterator<Item = (usize, &str)> {
    let mut pos = 0;
    std::iter::from_fn(move || {
        if pos != 0 && words.get(pos).is_some_and(|word| word == "<") {
            pos = after(words, pos);
        }
        let i = pos;
        let word = words.get(i)?;
        pos += 1;
        Some((i, word.as_str()))
    })
}

#[cfg(not(rv_scanner))]
pub(super) fn names(words: &[String]) -> Vec<&str> {
    header(words)
        .filter_map(|(pos, word)| {
            if matches!(word, "<" | ",") {
                words
                    .get(pos + if words.get(pos + 1).is_some_and(|t| t == "const") { 2 } else { 1 })
                    .map(String::as_str)
                    .filter(|name| super::modules::ident(name))
            } else {
                None
            }
        })
        .collect()
}

#[cfg(not(rv_scanner))]
pub(super) fn bounds(words: &[String]) -> impl Iterator<Item = (usize, usize, &str)> {
    let mut slot = 0;
    header(words).filter_map(move |(i, word)| {
        if word == "," {
            slot += 1;
        }
        if matches!(word, ":" | "+") {
            Some((slot, i + 1, words.get(i + 1)?.as_str()))
        } else {
            None
        }
    })
}

#[cfg(not(rv_scanner))]
pub(super) fn length_slot(words: &[String]) -> Option<usize> {
    let mut slot = 0;
    for (_, word) in header(words) {
        if word == "const" { return Some(slot); }
        if word == "," { slot += 1; }
    }
    None
}

// A dimension is an integer known at compile time. It does not add
// obligations to the owner when a record is sent to another task.
#[cfg(not(rv_scanner))]
pub(super) fn length_bounds() -> Vec<String> {
    ["send", "ord", "hash", "integer"].into_iter().map(str::to_owned).collect()
}
