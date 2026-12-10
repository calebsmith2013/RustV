// SPDX-License-Identifier: GPL-3.0-only
//! Tree-sitter trees with owned, byte-addressed named nodes and grammar fields.
use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::{collections::HashSet, sync::Arc};
use tree_sitter::{Language, Parser};

fn grammar(name: &str) -> Option<Language> {
    Some(match name {
        "c" => tree_sitter_c::LANGUAGE.into(),
        "cpp" => tree_sitter_cpp::LANGUAGE.into(),
        "go" => tree_sitter_go::LANGUAGE.into(),
        "java" => tree_sitter_java::LANGUAGE.into(),
        "javascript" => tree_sitter_javascript::LANGUAGE.into(),
        "python" => tree_sitter_python::LANGUAGE.into(),
        "rust" => tree_sitter_rust::LANGUAGE.into(),
        "typescript" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        "tsx" => tree_sitter_typescript::LANGUAGE_TSX.into(),
        _ => return None,
    })
}

struct Span {
    kind: u16,
    field: Option<u16>,
    start: usize,
    end: usize,
    start_row: usize,
    end_row: usize,
    after: usize,
}

struct Parsed {
    grammar: Language,
    text: String,
    spans: Vec<Span>,
}

#[derive(Clone)]
pub struct Tree(Arc<Parsed>);

#[derive(Clone)]
pub struct Node {
    tree: Tree,
    pub p_index: u64,
    pub p_after: u64,
    pub p_start_line: u64,
    pub p_end_line: u64,
    pub p_kind: String,
    pub p_field: Option<String>,
}

impl Tree {
    fn node(&self, i: usize) -> Node {
        let span = &self.0.spans[i];
        Node {
            tree: self.clone(),
            p_index: i as u64,
            p_after: span.after as u64,
            p_start_line: span.start_row as u64 + 1,
            p_end_line: span.end_row as u64 + 1,
            p_kind: self.kind(span).to_owned(),
            p_field: span
                .field
                .and_then(|id| self.0.grammar.field_name_for_id(id))
                .map(str::to_owned),
        }
    }

    fn kind(&self, span: &Span) -> &str {
        self.0.grammar.node_kind_for_id(span.kind).unwrap_or("")
    }
}

pub fn rv_parse(name: String, source: String) -> TaskFuture<Result<Tree, String>> {
    Box::pin(worker(move || {
        let grammar =
            grammar(&name).ok_or_else(|| format!("unsupported syntax language {name}"))?;
        let mut parser = Parser::new();
        parser.set_language(&grammar).map_err(|e| e.to_string())?;
        let parsed = parser.parse(&source, None).ok_or("syntax parser stopped")?;
        let mut spans = Vec::new();
        let mut parents = Vec::new();
        let mut cursor = parsed.walk();
        // Preorder gives each subtree a contiguous interval. Saving the end index
        // makes child/field traversal linear in immediate children even for deep trees.
        'walk: loop {
            let node = cursor.node();
            let index = node.is_named().then(|| {
                let i = spans.len();
                spans.push(Span {
                    kind: node.kind_id(),
                    field: cursor.field_id().map(|field| field.get()),
                    start: node.start_byte(),
                    end: node.end_byte(),
                    start_row: node.start_position().row,
                    end_row: node.end_position().row,
                    after: 0,
                });
                i
            });
            parents.push(index);
            if cursor.goto_first_child() {
                continue;
            }
            loop {
                if let Some(Some(i)) = parents.pop() {
                    spans[i].after = spans.len();
                }
                if cursor.goto_next_sibling() {
                    break;
                }
                if !cursor.goto_parent() {
                    break 'walk;
                }
            }
        }
        Ok(Tree(Arc::new(Parsed {
            grammar,
            text: source,
            spans,
        })))
    }))
}

fn select(
    tree: &Tree,
    first: usize,
    after: usize,
    kinds: &RvList<String>,
    limit: u64,
) -> RvList<Node> {
    let kinds: HashSet<String> = kinds.elements().collect();
    let matched =
        (first..after).filter(|&i| kinds.is_empty() || kinds.contains(tree.kind(&tree.0.spans[i])));
    RvList::new(
        matched
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .map(|i| tree.node(i))
            .collect(),
    )
}

pub async fn rv_nodes(tree: Tree, kinds: RvList<String>, limit: u64) -> RvList<Node> {
    select(&tree, 0, tree.0.spans.len(), &kinds, limit)
}

pub async fn rv_within(node: Node, kinds: RvList<String>, limit: u64) -> RvList<Node> {
    select(
        &node.tree,
        node.p_index as usize,
        node.p_after as usize,
        &kinds,
        limit,
    )
}

pub async fn rv_field(node: Node, name: String) -> Option<Node> {
    field_node(node, &name)
}

// tree-sitter's generic field lookup calls into its private native archive.
// Compile that call into the SDK even when the public future is specialized.
#[inline(never)]
fn field_node(node: Node, name: &str) -> Option<Node> {
    let wanted = node.tree.0.grammar.field_id_for_name(name)?.get();
    let mut i = node.p_index as usize + 1;
    while i < node.p_after as usize {
        let span = &node.tree.0.spans[i];
        if span.field == Some(wanted) {
            return Some(node.tree.node(i));
        }
        i = span.after;
    }
    None
}

pub async fn rv_children(node: Node) -> RvList<Node> {
    let mut out = Vec::new();
    let mut i = node.p_index as usize + 1;
    while i < node.p_after as usize {
        out.push(node.tree.node(i));
        i = node.tree.0.spans[i].after;
    }
    RvList::new(out)
}

pub async fn rv_text(node: Node, max_bytes: u64) -> String {
    let span = &node.tree.0.spans[node.p_index as usize];
    let source = &node.tree.0.text[span.start..span.end];
    let mut end = source
        .len()
        .min(usize::try_from(max_bytes).unwrap_or(usize::MAX));
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    source[..end].to_owned()
}
