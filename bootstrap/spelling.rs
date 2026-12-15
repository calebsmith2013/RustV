// SPDX-License-Identifier: GPL-3.0-only
//! Suggestions shared by the compiler and the offline playground.

// Bound the work even on malformed input. RustV identifiers are ASCII.
const MAX_NAME: usize = 64;

// Optimal string alignment distance counts adjacent transpositions (for
// example circel → circle) as a single edit.
// The seed deliberately uses an independent full dynamic program.
#[cfg(not(rv_scanner))]
fn distance(word: &[u8], name: &[u8]) -> usize {
    let mut previous = [0; MAX_NAME + 1];
    let mut row: [usize; MAX_NAME + 1] = std::array::from_fn(|i| i);
    let mut next = previous;
    for (i, &x) in word.iter().enumerate() {
        next[0] = i + 1;
        for (j, &y) in name.iter().enumerate() {
            next[j + 1] = (row[j] + usize::from(x != y))
                .min(row[j + 1] + 1)
                .min(next[j] + 1);
            if i > 0 && j > 0 && x == name[j - 1] && y == word[i - 1] {
                next[j + 1] = next[j + 1].min(previous[j - 1] + 1);
            }
        }
        std::mem::swap(&mut previous, &mut row);
        std::mem::swap(&mut row, &mut next);
    }
    row[name.len()]
}

/// A tie must not depend on the order of a scope's hash table.
pub(crate) fn closest<'a>(word: &str, names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    if !(2..=MAX_NAME).contains(&word.len()) || !word.is_ascii() {
        return None;
    }
    let mut best = if word.len() < 6 { 1 } else { 2 };
    let mut found = None;
    let mut tie = false;
    for name in names {
        if !(2..=MAX_NAME).contains(&name.len())
            || !name.is_ascii()
            || word.len().abs_diff(name.len()) > best
        {
            continue;
        }
        #[cfg(not(rv_scanner))]
        let edits = distance(word.as_bytes(), name.as_bytes());
        #[cfg(rv_scanner)]
        let edits = super::scanner::spelling_distance(word, name, best);
        if edits == 0 {
            return None;
        }
        if edits < best || edits == best && found.is_none() {
            found = Some(name);
            best = edits;
            tie = false;
        } else if edits == best && found != Some(name) {
            tie = true;
        }
    }
    found.filter(|_| !tie)
}

pub(super) fn unknown<'a>(
    kind: &str,
    word: &str,
    names: impl IntoIterator<Item = &'a str>,
) -> String {
    let mut message = format!("unknown {kind} {word}");
    if let Some(name) = closest(word, names) {
        message.push_str(&format!("\n  = did you mean `{name}`?"));
    }
    message
}
