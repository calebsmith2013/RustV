// SPDX-License-Identifier: GPL-3.0-only
// Only '*' and '?' are special within a segment. A whole '**' can span segments.
fn matches_sequence<T>(pattern: &[T], value: &[T], star: impl Fn(&T) -> bool,
                       single: impl Fn(&T, &T) -> bool) -> bool {
    let (mut p, mut v) = (0, 0);
    let mut last_star = None;
    let mut retry = 0;
    while v < value.len() {
        if p < pattern.len() && star(&pattern[p]) {
            last_star = Some(p);
            retry = v;
            p += 1;
        } else if p < pattern.len() && single(&pattern[p], &value[v]) {
            p += 1;
            v += 1;
        } else if let Some(s) = last_star {
            retry += 1;
            v = retry;
            p = s + 1;
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(star)
}

fn segment(pattern: &str, value: &str) -> bool {
    matches_sequence(pattern.as_bytes(), value.as_bytes(), |b| *b == b'*', |a,b| *a == b'?' || a == b)
}

pub async fn rv_matches_segments(pattern: String, path: String) -> bool {
    if !pattern.contains('/') { return path.split('/').any(|part| segment(&pattern, part)); }
    let pattern: Vec<_> = pattern.split('/').collect();
    let path: Vec<_> = path.split('/').collect();
    matches_sequence(&pattern, &path, |s| *s == "**", |a,b| segment(a,b))
}
