// SPDX-License-Identifier: GPL-3.0-only
//! Share alias definitions with the type checker and resolve the outer
//! shape of a field for sparse JSON. The declaration parser validates the
//! full type and reports cycles. Neither pass expands types into strings.
use std::collections::HashMap;
#[cfg(rv_scanner)]
use super::super::scanner::{self, rv_AliasBody as Template, RvList};

#[derive(Default)]
pub(super) struct Aliases(HashMap<String, Template>);

#[cfg(not(rv_scanner))]
struct Template {
    params: Vec<String>,
    target: Vec<String>,
}

#[cfg(not(rv_scanner))]
#[derive(Clone, Copy)]
enum Shape {
    Optional,
    Parameter(usize),
    Other,
}

#[cfg(rv_scanner)]
impl Aliases {
    pub fn discover(
        &mut self,
        statement: &[String],
        types: &mut super::super::semantic_types::Types,
    ) {
        let Some((label, eq, end)) = scanner::rv_alias_target(
            statement.len() as u64, |i| statement[i as usize].clone(),
        ) else { return; };
        let name = &statement[label as usize];
        let header = &statement[label as usize + 1..eq as usize];
        let params: Vec<_> = super::super::generics::names(header)
            .into_iter().map(str::to_owned).collect();
        let target = &statement[eq as usize + 1..end as usize];
        types.alias(name, &params, target);
        self.0.insert(name.clone(), Template {
            p_params: RvList::new(params),
            p_words: RvList::new(target.to_vec()),
        });
    }

    pub fn optional(&self, words: &[String], parameters: &[String]) -> bool {
        scanner::rv_alias_optional(
            RvList::new(words.to_vec()), RvList::new(parameters.to_vec()),
            |key| self.0.get(&key).cloned(),
        )
    }
}

#[cfg(not(rv_scanner))]
impl Aliases {
    // Look ahead across all files. A generic alias can be declared after
    // the JSON record or in a separate local module.
    pub fn discover(
        &mut self,
        statement: &[String],
        types: &mut super::super::semantic_types::Types,
    ) {
        let Some(start) = statement.windows(3).position(|w| {
            w[0] == "type"
                && super::super::modules::ident(&w[1])
                && matches!(w[2].as_str(), "=" | "<")
        }) else {
            return;
        };
        let name = &statement[start + 1];
        let words = &statement[start + 2..];
        let Some(eq) = words.iter().position(|t| t == "=") else {
            return;
        };
        let params: Vec<_> = super::super::generics::names(&words[..eq])
            .into_iter().map(str::to_owned).collect();
        let end = words.len() - usize::from(words.last().is_some_and(|t| t == ";"));
        let target = &words[eq + 1..end];
        types.alias(name, &params, target);
        self.0.insert(
            name.clone(),
            Template {
                params,
                target: target.to_vec(),
            },
        );
    }

    pub fn optional(&self, words: &[String], parameters: &[String]) -> bool {
        if words.first().is_some_and(|name| name == "option") {
            return true;
        }
        let local: Vec<_> = parameters
            .iter()
            .map(|p| p.strip_prefix("rv_").unwrap().to_owned())
            .collect();
        matches!(
            self.shape(words, &local, &mut HashMap::new()),
            Shape::Optional
        )
    }

    fn shape<'a>(
        &'a self,
        mut words: &'a [String],
        params: &[String],
        shapes: &mut HashMap<&'a str, Shape>,
    ) -> Shape {
        while let [open, inside @ .., close] = words {
            if open != "(" || close != ")" {
                break;
            }
            // A top-level comma, even a trailing one, makes a tuple.
            if argument(inside, 0).is_none_or(|first| first.len() != inside.len()) {
                return Shape::Other;
            }
            words = inside;
        }
        let Some(name) = words.first() else {
            return Shape::Other;
        };
        if words.get(1).is_some_and(|t| t == ".") {
            return Shape::Other;
        }
        if name == "option" {
            return Shape::Optional;
        }
        if let Some(slot) = params.iter().position(|key| key == name) {
            return Shape::Parameter(slot);
        }
        let Some(alias) = self.0.get(name) else {
            return Shape::Other;
        };
        let output = if let Some(shape) = shapes.get(name.as_str()) {
            *shape
        } else {
            // A temporary entry cuts off a cycle in unvalidated input. Cache
            // the symbolic result so nested Identity<Identity<T>> stays linear.
            shapes.insert(name, Shape::Other);
            let shape = self.shape(&alias.target, &alias.params, shapes);
            shapes.insert(name, shape);
            shape
        };
        if let Shape::Parameter(slot) = output {
            if let [_, open, args @ .., close] = words {
                if open == "<" && close == ">" {
                    if let Some(arg) = argument(args, slot) {
                        return self.shape(arg, params, shapes);
                    }
                }
            }
            return Shape::Other;
        }
        output
    }
}

#[cfg(not(rv_scanner))]
fn argument(words: &[String], mut index: usize) -> Option<&[String]> {
    let mut depth = 0usize;
    let mut first = 0;
    for (i, word) in words.iter().enumerate() {
        match word.as_str() {
            "(" | "<" => depth += 1,
            ")" | ">" => depth = depth.checked_sub(1)?,
            "," if depth == 0 => {
                if index == 0 {
                    return Some(&words[first..i]);
                }
                first = i + 1;
                index -= 1;
            }
            _ => {}
        }
    }
    (index == 0 && first < words.len()).then_some(&words[first..])
}
