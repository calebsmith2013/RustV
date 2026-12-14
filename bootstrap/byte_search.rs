// SPDX-License-Identifier: GPL-3.0-only
//! Subslice search for standalone synchronous modules. The regular runtime
//! uses memchr. Keep that dependency out of generated host source.
pub(super) fn find(data: &[u8], delimiter: &[u8]) -> Option<usize> {
    search(data, delimiter, false)
}

pub(super) fn rfind(data: &[u8], delimiter: &[u8]) -> Option<usize> {
    search(data, delimiter, true)
}

fn search(data: &[u8], pattern: &[u8], last: bool) -> Option<usize> {
    if pattern.is_empty() {
        return Some(if last { data.len() } else { 0 });
    }
    if pattern.len() > data.len() {
        return None;
    }
    // Typical field and record separators require no auxiliary allocation.
    if pattern.len() <= 16 {
        let mut windows = data.windows(pattern.len());
        return if last {
            windows.rposition(|window| window == pattern)
        } else {
            windows.position(|window| window == pattern)
        };
    }

    // Knuth-Morris-Pratt bounds the work for repetitive inputs. After a
    // match, keep the longest proper prefix to count overlapping suffixes.
    let mut prefix = vec![0; pattern.len()];
    let mut matched = 0;
    for i in 1..pattern.len() {
        while matched > 0 && pattern[i] != pattern[matched] {
            matched = prefix[matched - 1];
        }
        if pattern[i] == pattern[matched] {
            matched += 1;
        }
        prefix[i] = matched;
    }
    let mut found = None;
    matched = 0;
    for (i, &byte) in data.iter().enumerate() {
        while matched > 0 && byte != pattern[matched] {
            matched = prefix[matched - 1];
        }
        if byte == pattern[matched] {
            matched += 1;
            if matched == pattern.len() {
                found = Some(i + 1 - matched);
                if !last {
                    return found;
                }
                matched = prefix[matched - 1];
            }
        }
    }
    found
}
