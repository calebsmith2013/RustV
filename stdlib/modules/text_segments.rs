use rustv_std::{RvList, RvSequence};
use std::sync::Arc;

#[derive(Clone)]
pub struct Lines(Arc<String>);

impl RvSequence for Lines {
    type Item = String;

    fn elements(&self) -> impl Iterator<Item = String> + '_ {
        self.0.lines().map(str::to_owned)
    }
}

pub async fn rv_iter_lines(source: String) -> Lines {
    Lines(Arc::new(source))
}

#[derive(Clone)]
pub struct Words(Arc<String>);

impl RvSequence for Words {
    type Item = String;

    fn elements(&self) -> impl Iterator<Item = String> + '_ {
        self.0.split_whitespace().map(str::to_owned)
    }
}

pub async fn rv_iter_words(source: String) -> Words {
    Words(Arc::new(source))
}

#[derive(Clone)]
pub struct Split(Arc<(String, String)>);

impl RvSequence for Split {
    type Item = String;

    fn elements(&self) -> impl Iterator<Item = String> + '_ {
        let (source, separator) = self.0.as_ref();
        source.split(separator).map(str::to_owned)
    }
}

pub async fn rv_iter_split(source: String, separator: String) -> Split {
    Split(Arc::new((source, separator)))
}

pub async fn rv_lines(source: String) -> RvList<String> {
    RvList::new(source.lines().map(str::to_owned).collect())
}

/// Split Unicode words and camel-case identifiers, retaining acronym boundaries.
pub async fn rv_identifier_words(value: String) -> RvList<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut chars = value.chars().peekable();
    let mut previous = None::<char>;
    while let Some(ch) = chars.next() {
        let boundary = ch.is_uppercase()
            && previous.is_some_and(|p| {
                p.is_lowercase()
                    || p.is_uppercase() && chars.peek().is_some_and(|next| next.is_lowercase())
            });
        if (!ch.is_alphanumeric() || boundary) && !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
        if ch.is_alphanumeric() {
            current.extend(ch.to_lowercase());
        }
        previous = Some(ch);
    }
    if !current.is_empty() {
        words.push(current);
    }
    RvList::new(words)
}
pub async fn rv_split_delimiters(value: String, delimiters: String) -> RvList<String> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (i, ch) in value.char_indices() {
        if ch.is_whitespace() || delimiters.contains(ch) {
            if start != i {
                parts.push(value[start..i].to_owned());
            }
            parts.push(ch.to_string());
            start = i + ch.len_utf8();
        }
    }
    if start != value.len() {
        parts.push(value[start..].to_owned());
    }
    RvList::new(parts)
}
