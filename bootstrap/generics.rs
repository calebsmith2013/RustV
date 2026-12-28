// SPDX-License-Identifier: GPL-3.0-only
//! Token spans shared by declaration discovery and the bootstrap parser.
//! Keep nested commas out of the enclosing parameter list.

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
#[cfg(rv_scanner)]
pub(super) fn length_bounds() -> Vec<String> {
    super::scanner::rv_dimension_bounds().into_vec()
}

#[cfg(not(rv_scanner))]
pub(super) fn length_bounds() -> Vec<String> {
    ["send", "ord", "hash", "integer"].into_iter().map(str::to_owned).collect()
}
