// SPDX-License-Identifier: GPL-3.0-only
//! The HTML reference is readable and navigable offline without JavaScript.
//! Project data is escaped text. The search script only filters existing rows.
#[cfg(rv_scanner)]
use super::super::scanner;
#[cfg(not(rv_scanner))]
use super::documentation::qualify;
use super::documentation::{Item, HEADER};
#[cfg(not(rv_scanner))]
use std::collections::{BTreeMap, BTreeSet};
#[cfg(not(rv_scanner))]
use std::fmt::Write;

#[cfg(not(rv_scanner))]
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(not(rv_scanner))]
fn link(id: &str, label: &str) -> String {
    format!("<a href=\"#{}\">{}</a>", escape(id), escape(label))
}

#[cfg(not(rv_scanner))]
type Targets<'a> = BTreeSet<&'a str>;

#[cfg(not(rv_scanner))]
fn target(item: &Item<'_>, names: &Targets<'_>, name: &str) -> Option<String> {
    if name == "Self" && names.contains(item.owner.as_str()) {
        return Some(item.owner.clone());
    }
    if let Some((alias, word)) = name.split_once('.') {
        if let Some((true, ns)) = item.doc.imports.get(alias) {
            let imported = qualify(ns, word);
            return names.contains(imported.as_str()).then_some(imported);
        }
    }
    let local = qualify(&item.doc.namespace, name);
    if names.contains(local.as_str()) {
        return Some(local);
    }
    names.contains(name).then(|| name.to_owned())
}

// Keep punctuation and whitespace intact. A quoted string in a default
// argument must not turn into a link to a type with the same spelling.
#[cfg(not(rv_scanner))]
fn signature(item: &Item<'_>, types: &Targets<'_>) -> String {
    let mut text = item.def.detail.as_str();
    let mut html = String::new();
    while !text.is_empty() {
        let first = text.chars().next().unwrap();
        if first == '"' {
            let mut slash = false;
            let mut end = text.len();
            for (n, c) in text.char_indices().skip(1) {
                if !slash && c == '"' {
                    end = n + 1;
                    break;
                }
                slash = !slash && c == '\\';
            }
            html.push_str(&escape(&text[..end]));
            text = &text[end..];
        } else if first.is_ascii_alphanumeric() || first == '_' {
            let end = text
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.')
                .unwrap_or(text.len());
            let word = &text[..end];
            if let Some(id) = target(item, types, word).filter(|s| s != &item.id) {
                html.push_str(&link(&id, word));
            } else if let Some((alias, ty)) = word.split_once('.').and_then(|(alias, ty)| {
                let (true, ns) = item.doc.imports.get(alias)? else {
                    return None;
                };
                Some((ns, ty))
            }) {
                let title = escape(&qualify(alias, ty));
                html.push_str(&format!(r#"<span title="{title}">{}</span>"#, escape(word)));
            } else {
                html.push_str(&escape(word));
            }
            text = &text[end..];
        } else {
            html.push_str(&escape(&text[..first.len_utf8()]));
            text = &text[first.len_utf8()..];
        }
    }
    html
}

#[cfg(not(rv_scanner))]
fn notes(item: &Item<'_>, names: &Targets<'_>) -> String {
    let mut text = item.def.docs.as_str();
    let mut result = String::new();
    while let Some((before, after)) = text.split_once('`') {
        let Some((code, tail)) = after.split_once('`') else {
            break;
        };
        result.push_str(&escape(before));
        result.push_str("<code>");
        if let Some(id) = target(item, names, code) {
            result.push_str(&link(&id, code));
        } else {
            result.push_str(&escape(code));
        }
        result.push_str("</code>");
        text = tail;
    }
    result.push_str(&escape(text));
    result
}

#[cfg(rv_scanner)]
pub(super) fn rows(items: &[Item<'_>]) -> scanner::RvList<scanner::rv_ReferenceItem> {
    scanner::RvList::new(items.iter().map(|item| scanner::rv_ReferenceItem {
        p_id: item.id.clone(),
        p_qualified: item.qualified.clone(),
        p_owner: item.owner.clone(),
        p_namespace: item.doc.namespace.clone(),
        p_name: item.def.name.clone(),
        p_declaration: item.def.detail.clone(),
        p_notes: item.def.docs.clone(),
        p_kind: item.kind.clone(),
        p_symbol: item.def.kind as u64,
        p_visible: item.public,
        p_contract: item.contract.clone(),
        p_file: item.file.clone(),
        p_line: item.line as u64,
    }).collect())
}

#[cfg(rv_scanner)]
pub(super) fn local(item: &Item<'_>, alias: &str) -> Option<String> {
    let (true, ns) = item.doc.imports.get(alias)? else { return None };
    Some(ns.clone())
}

#[cfg(rv_scanner)]
pub(super) fn related(item: &Item<'_>, kind: u64) -> scanner::RvList<String> {
    let links = &item.links;
    let names = match kind {
        0 => &links.implements,
        1 => &links.implemented_by,
        2 => &links.required_by,
        _ => &links.supertraits,
    };
    scanner::RvList::new(names.iter().cloned().collect())
}

#[cfg(rv_scanner)]
fn contents(
    name: &str,
    private: bool,
    items: &[Item<'_>],
    summaries: &super::documentation::Modules,
) -> (String, String, String, String, String) {
    scanner::rv_reference_page(
        name.to_owned(),
        private,
        rows(items),
        |i, alias| local(&items[i as usize], &alias),
        |i, kind| related(&items[i as usize], kind),
        |ns| summaries.get(&ns).cloned().unwrap_or_default(),
    )
}

#[cfg(not(rv_scanner))]
fn contents(
    name: &str,
    private: bool,
    items: &[Item<'_>],
    summaries: &super::documentation::Modules,
) -> (String, &'static str, &'static str, String, String) {
    let names: Targets = items.iter().map(|i| i.id.as_str()).collect();
    let types: Targets = items
        .iter()
        .filter(|i| matches!(i.def.kind, 10 | 11 | 23 | 26))
        .map(|i| i.id.as_str())
        .collect();
    let mut modules = BTreeMap::new();
    for item in items {
        modules
            .entry(&item.doc.namespace)
            .or_insert_with(Vec::new)
            .push(item);
    }
    let title = escape(name);
    let count = items.len();
    let scope = if private {
        "Including private declarations"
    } else {
        "Public declarations"
    };
    let label = if count == 1 {
        "declaration"
    } else {
        "declarations"
    };
    let mut nav = String::new();
    let mut body = String::new();
    for (ns, group) in modules {
        let heading = if ns.is_empty() {
            "Project root".into()
        } else {
            escape(ns)
        };
        write!(nav, "<div><h3>{heading}</h3>").unwrap();
        write!(body, "<section><h2>{heading}</h2>").unwrap();
        if !ns.is_empty() {
            write!(body, "<code>use local {heading};</code>").unwrap();
            if let Some(summary) = summaries.get(ns).filter(|s| !s.is_empty()) {
                write!(body, "<p class=\"notes\">{}</p>", escape(summary)).unwrap();
            }
        }
        for item in group {
            let id = escape(&item.id);
            let title = escape(&item.qualified);
            let member = if item.owner.is_empty() { "" } else { "member" };
            let short = item
                .qualified
                .strip_prefix(&format!("{ns}."))
                .unwrap_or(&item.qualified);
            writeln!(
                nav,
                "<a class=\"{member}\" href=\"#{id}\">{}</a>",
                escape(short)
            )
            .unwrap();
            let access = if item.public { "" } else { "private " };
            writeln!(body, "<article id=\"{id}\"><small>{} · line {}</small><span class=\"kind\">{access}{}</span>\
                <h4><a href=\"#{id}\"><code>{title}</code></a></h4><pre><code>{}</code></pre>",
                escape(&item.file), item.line, item.kind, signature(item, &types)).unwrap();
            if !item.contract.is_empty() {
                let target = qualify(&item.contract, &item.def.name);
                let label = if names.contains(target.as_str()) {
                    link(&target, &target)
                } else {
                    escape(&target)
                };
                write!(body, "<p>Implements <code>{label}</code></p>").unwrap();
            }
            // Direct parents are already linked in the trait signature.
            for (label, related) in [
                ("Implements", &item.links.implements),
                ("Implemented by", &item.links.implemented_by),
                ("Required by", &item.links.required_by),
            ] {
                if related.is_empty() {
                    continue;
                }
                let links = related
                    .iter()
                    .map(|name| link(name, name))
                    .collect::<Vec<_>>()
                    .join(", ");
                write!(body, "<p>{label} <code>{links}</code></p>").unwrap();
            }
            if !item.def.docs.is_empty() {
                writeln!(body, "<p class=\"notes\">{}</p>", notes(item, &names)).unwrap();
            }
            body.push_str("</article>\n");
        }
        nav.push_str("</div>");
        body.push_str("</section>\n");
    }
    if items.is_empty() {
        body.push_str("<p>No declarations in this view. Try <code>rustv doc --private</code> to include module helpers.</p>");
    }
    (title, scope, label, nav, body)
}

pub(super) fn html(
    name: &str,
    private: bool,
    items: &[Item<'_>],
    summaries: &super::documentation::Modules,
) -> String {
    let count = items.len();
    let (title, scope, label, nav, body) = contents(name, private, items, summaries);
    let css = include_str!("reference.css");
    let script = include_str!("reference.js");
    format!(
        r##"{HEADER}<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; form-action 'none'; base-uri 'none'">
<title>{title} · RustV API</title>
<style>{css}</style>
</head>
<body id="rv-top">
<header><div class="bar"><a class="brand" href="#rv-top">RustV</a><span>API reference</span>
<form id="rv-search" role="search" hidden><input type="search" aria-label="Search declarations" placeholder="Search names, types and docs ( / )" autocomplete="off"></form>
</div></header>
<div class="layout">
<aside><details open><summary><span id="rv-count" role="status">{count} {label}</span></summary>
<nav aria-label="Declarations">{nav}</nav></details></aside>
<main><h1>{title}</h1><small>{scope}</small>
<p id="rv-empty" hidden>No matches. Clear the search to see all declarations.</p>
{body}<footer>Generated by <code>rustv doc</code> · <a href="#rv-top">Back to top</a></footer>
</main></div>
<script>{script}</script>
</body></html>
"##
    )
}
