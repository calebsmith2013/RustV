// SPDX-License-Identifier: GPL-3.0-only
//! Check references to RustV declarations after parsing all source files.
//! Only trusted library metadata participates in checks on imported types.
use super::signatures::{CallbackSlot, Layout};
use super::Result;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[path = "type_aliases.rs"]
mod type_aliases;
#[cfg(rv_scanner)]
#[path = "constructor_checks.rs"]
mod constructor_checks;
#[cfg(rv_scanner)]
pub(super) use constructor_checks::arguments;

#[derive(Clone)]
pub(super) enum Fields<F = BTreeSet<String>> {
    Unit,
    Positional(usize),
    Named(F),
}

// Unlike a declaration, a use must remember where each field was written.
type Supplied = Fields<BTreeMap<String, usize>>;

#[cfg(rv_scanner)]
type AliasNames = super::scanner::RvList<String>;
#[cfg(not(rv_scanner))]
type AliasNames = BTreeSet<String>;

#[cfg(rv_scanner)]
type ConstructorFields = super::scanner::RvList<String>;
#[cfg(not(rv_scanner))]
type ConstructorFields = [String];

enum Declaration {
    Alias(AliasNames),
    Record(BTreeSet<String>),
    Enum(BTreeMap<String, Fields>),
}

enum Usage {
    TypeArguments(String, usize),
    TypeName(String, usize),
    Value {
        target: String,
        fields: Supplied,
        rest: bool,
    },
    Callback(String, usize),
    Match(String, BTreeSet<String>),
    Product(super::parser::Product),
}

struct Signature {
    callback_start: Option<(usize, usize)>,
    callback_body: bool,
    layout: std::rc::Rc<Layout>,
    body: Option<(usize, usize)>,
    direct: bool,
    scalar: bool,
    leaf_method: bool,
}

#[derive(Default)]
pub(super) struct Declarations {
    pub(super) constants: super::constants::Values,
    pub(super) lengths: BTreeSet<String>,
    pub(super) complete_types: bool,
    pub(super) namespace: String,
    pub(super) methods: super::methods::Methods,
    pub(super) contracts: super::constraints::Contracts,
    pub(super) typing: super::semantic_types::Types,
    aliases: type_aliases::Aliases,
    types: HashMap<String, Declaration>,
    type_arities: HashMap<String, usize>,
    parameters: BTreeSet<String>,
    functions: HashMap<String, usize>,
    arities: HashMap<String, usize>,
    // Include functions without callbacks. A user function can shadow a
    // runtime helper and recurse even when its definition follows the call.
    signatures: HashMap<String, Signature>,
    pending: Vec<(usize, Usage)>,
}

const SIMPLE_TYPES: &[&str] = &[
    "int", "i64", "i8", "u8", "i16", "u16", "i32", "u32", "f32", "f64", "bool", "unit", "text", "path", "bytes", "Mount", "Space",
    "image", "model",
];
const CONTAINERS: &[&str] = &[
    "array", "list", "option", "result", "box", "map", "set", "map_key_view", "map_value_view",
];

#[cfg(rv_scanner)]
pub(super) fn punctuation(words: &[String]) -> impl Fn(u64) -> u64 + '_ {
    |i| match words.get(i as usize).map(|word| word.as_bytes()) {
        Some([c]) => u64::from(*c),
        _ => 0,
    }
}

#[cfg(rv_scanner)]
fn arity(words: &[String]) -> usize {
    super::scanner::rv_declaration_arity(words.len() as u64, punctuation(words)) as usize
}

// The type parser already checked the syntax. Count top-level arguments
// only. In particular, a tuple parameter contributes a single argument.
#[cfg(not(rv_scanner))]
fn arity(words: &[String]) -> usize {
    if words.first().is_none_or(|word| word != "<") { return 0; }
    let mut depth = 0;
    let mut n = 1;
    for (i, word) in words.iter().enumerate().skip(1) {
        match word.as_str() {
            ">" if words[i - 1] == "-" => (),
            ">" if depth == 0 => break,
            "(" | "<" => depth += 1,
            ")" | ">" => depth -= 1,
            "," if depth == 0 && words.get(i + 1).is_some_and(|word| word != ">") => n += 1,
            _ => (),
        }
    }
    n
}

#[cfg(not(rv_scanner))]
pub(super) fn check_arity(name: &str, expected: usize, actual: usize) -> Result<()> {
    if expected == actual { return Ok(()); }
    let suffix = if expected == 1 { "" } else { "s" };
    Err(format!("{name} expects {expected} type argument{suffix}, got {actual}"))
}

// Offsets are local to the source that contains the reference, even when
// the corresponding declaration is in a different file.
pub(super) struct Checks(Vec<(usize, Usage)>);

impl Declarations {
    pub(super) fn begin_item(&mut self) {
        self.parameters.clear();
        self.lengths.clear();
        self.typing.clear_parameters();
        self.contracts.clear();
    }

    pub(super) fn annotation(&mut self, words: &[String]) -> super::inference::Id {
        self.typing.annotation(words, &self.parameters)
    }

    pub(super) fn field_bound(&mut self, site: usize, words: &[String], bound: &str) {
        self.typing.field_bound(site, words, &self.parameters, bound);
    }

    pub(super) fn is_parameter(&self, name: &str) -> bool {
        self.parameters.contains(name)
    }

    #[cfg(rv_scanner)]
    pub(super) fn install_parameters(&mut self, owner: Option<&str>, names: Vec<String>) {
        if let Some(name) = owner {
            if !names.is_empty() { self.type_arities.insert(name.to_owned(), names.len()); }
        }
        self.parameters.extend(names);
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn bind_parameters(&mut self, owner: Option<&str>, names: &[String]) {
        if let Some(name) = owner {
            if !names.is_empty() { self.type_arities.insert(name.to_owned(), names.len()); }
        }
        self.parameters.extend(names.iter().map(|s| s.strip_prefix("rv_").unwrap_or(s).to_owned()));
    }

    // Register only the type portions of a signature or expression.
    // Local module paths are already resolved to one symbol. Check SDK
    // paths against this file's imports, including any module aliases.
    pub(super) fn trait_use(&mut self, name: &str, pos: usize, tail: &[String], count: usize) {
        self.typing.type_use(pos, None, name, tail, count, &self.parameters);
    }

    #[cfg(rv_scanner)]
    pub(super) fn reference_types(&mut self, words: &[String], range: std::ops::Range<usize>) {
        use super::scanner::{rv_type_reference, rv_TypeUse as Kind};
        let end = range.end;
        for i in range {
            let name = &words[i];
            match rv_type_reference(name.clone(), i as u64, end as u64, self.parameters.contains(name), punctuation(words)) {
                Kind::v_Skip => (),
                Kind::v_Projection => self.typing.check_projection(i, &words[i - 3], name),
                Kind::v_Qualified => {
                    let tail = &words[i + 3..end];
                    self.typing.type_use(i + 2, Some(name), &words[i + 2], tail, arity(tail), &self.parameters);
                }
                Kind::v_AppliedParameter => self.typing.graph.note(i, "E0109",
                    format!("type parameter {name} cannot take type arguments")),
                Kind::v_OrderedKey => self.typing.type_use(i, None, name, &words[i + 1..end], 1, &self.parameters),
                Kind::v_Named => {
                    let tail = &words[i + 1..end];
                    let count = arity(tail);
                    if count != 0 {
                        self.typing.type_use(i, None, name, tail, count, &self.parameters);
                    }
                    self.pending.push((i, Usage::TypeName(name.clone(), count)));
                }
            }
        }
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn reference_types(&mut self, words: &[String], range: std::ops::Range<usize>) {
        let end = range.end;
        for i in range {
            let name = words[i].as_str();
            if i >= 3 && words[i-1] == ":" && words[i-2] == ":" {
                self.typing.check_projection(i, &words[i-3], name);
                continue;
            }
            if i + 2 < end && words[i + 1] == "." && (i == 0 || words[i - 1] != ".") {
                let tail = &words[i + 3..end];
                self.typing.type_use(i + 2, Some(name), &words[i + 2], tail, arity(tail), &self.parameters);
                continue;
            }
            if !super::modules::ident(name) || matches!(name, "_" | "fn")
                || i > 0 && words[i - 1] == "."
                || words.get(i + 1).is_some_and(|next| next == ".")
                || SIMPLE_TYPES.contains(&name)
            {
                continue;
            }
            let tail = &words[i + 1..end];
            if self.parameters.contains(name) {
                // Parameters stand for complete types, including in trait
                // arguments that were moved here from a where clause.
                if tail.first().is_some_and(|word| word == "<") {
                    self.typing.graph.note(i, "E0109",
                        format!("type parameter {name} cannot take type arguments"));
                }
                continue;
            }
            if CONTAINERS.contains(&name) && tail.first().is_some_and(|word| word == "<") {
                // The parser checked collection arity. Only the key of
                // a map, view or set carries a declaration constraint.
                if super::semantic_types::ordered_key(name) {
                    self.typing.type_use(i, None, name, tail, 1, &self.parameters);
                }
                continue;
            }
            let count = arity(tail);
            if count != 0 {
                self.typing.type_use(i, None, name, tail, count, &self.parameters);
            }
            self.pending.push((i, Usage::TypeName(name.to_owned(), count)));
        }
    }

    pub(super) fn has_main(&self) -> bool {
        // Record constructors share the function namespace. An enum of
        // the same name lives only in the type namespace.
        self.functions.contains_key("main")
            && !matches!(self.types.get("main"), Some(Declaration::Record(_)))
    }

    // A caller may precede the function or live in another source file. Scan
    // for the position, arity and capture permissions of each callback.
    // The regular parser checks types and reports malformed signatures.
    #[cfg(rv_scanner)]
    pub(super) fn discover_calls(
        &mut self, storage: &mut Vec<String>, namespace: &str, methods: bool, file: usize, starts: &[usize], imported: bool,
    ) {
        use super::scanner::{rv_discover_source, rv_discovery_body, rv_Discovery as Step, RvList};
        let words = std::sync::Arc::new(std::mem::take(storage));
        let mut enclosing: (&[String], &[String]) = (&[], &[]);
        let mut previous = String::new();
        let exported = RvList::new(self.contracts.exported.iter().cloned().collect());
        self.methods = rv_discover_source(
            std::mem::take(&mut self.methods), RvList::from_shared(words.clone()), namespace.into(),
            methods, imported, exported,
            |a, b, n| {
                let (a, b, n) = (a as usize, b as usize, n as usize);
                words[a..a + n] == words[b..b + n]
            },
            |symbol, step| {
                let first = symbol.p_first as usize;
                let owner = symbol.p_owner as usize;
                let end = symbol.p_end as usize;
                let item = &words[first..end];
                let name = &item[1];
                match step {
                    Step::v_Associated => self.typing.associated_declaration(&words[owner], item),
                    Step::v_Definition(start, limit) => {
                        let limit = limit as usize;
                        self.typing.associated_definition(&words[owner], &words[limit], &words[start as usize..limit], item);
                    }
                    Step::v_Layout => self.typing.layout_site(item, file, starts[first + 1],
                        symbol.p_variants.as_slice().iter().map(|span| words[span.p_name as usize].clone())),
                    Step::v_Data(modifiers) => {
                        for modifier in modifiers.as_slice() { self.typing.rules.declare(name, modifier); }
                        self.typing.type_requirements(item, file, starts[first + 1]);
                    }
                    Step::v_Implementation(scope) => {
                        let limit = scope.p_limit as usize;
                        enclosing = (&words[scope.p_start as usize..limit], &words[owner..end]);
                        if scope.p_implemented {
                            self.typing.rules.implement(enclosing.0, enclosing.1, &words[limit]);
                            self.typing.implementation(enclosing.0, enclosing.1, &words[limit..owner - 1]);
                        }
                    }
                    Step::v_Function(call, target) => {
                        let shared = call.p_shared.then(|| {
                            let layout = self.signatures.get(&previous)?.layout.clone();
                            self.typing.repeat(&previous, &target, file, starts[first]).then_some(layout)
                        }).flatten();
                        if owner == 0 { previous = target.clone(); }
                        let shape = shared.unwrap_or_else(|| {
                            self.typing.declare(&target, item, call.p_open as usize - first,
                                (owner != 0).then_some(enclosing), (file, starts[first]));
                            std::rc::Rc::new(super::signatures::signature(&words, call.p_parameters as usize..end))
                        });
                        if call.p_requirement {
                            self.contracts.members.entry(words[owner].clone()).or_default().push(
                                super::constraints::Requirement {
                                    name: name.clone(), labels: shape.names.clone(), defaulted: call.p_block,
                                }
                            );
                        }
                        if call.p_imported {
                            self.functions.insert(name.clone(), shape.names.len());
                            self.type_parameters(name, arity(&item[2..]));
                        }
                        let (body, callback) = rv_discovery_body(
                            !imported && owner == 0, call.p_block, !shape.defaults.is_empty(), !shape.slots.is_empty(),
                        );
                        self.signatures.insert(target, Signature {
                            callback_start: callback.then_some((file, end)), callback_body: false,
                            layout: shape, body: body.then_some((file, end)), direct: false, scalar: false,
                            leaf_method: !imported && owner != 0 && super::scanner::rv_leaf_method(
                                RvList::from_shared(words.clone()), symbol.p_owner, symbol.p_first, symbol.p_end,
                            ),
                        });
                    }
                    Step::v_Trait(stop) => {
                        let params = &words[first + 2..stop as usize];
                        enclosing = (params, &[]);
                        if !params.is_empty() {
                            self.contracts.arity.insert(name.clone(), super::generics::names(params).len());
                            self.typing.type_requirements(&words[first..stop as usize], file, starts[first + 1]);
                        }
                        self.contracts.members.entry(name.clone()).or_default();
                        self.contracts.parents.discover(item, file, starts[first + 1]);
                    }
                    Step::v_Alias => {
                        self.aliases.discover(item, &mut self.typing);
                    }
                    Step::v_Enumeration => {
                        let variants: Vec<_> = symbol.p_variants.as_slice().iter().map(|span| super::symbols::Variant {
                            name: span.p_name as usize, close: span.p_close as usize,
                        }).collect();
                        self.typing.enumeration(item, &variants, &words, file, starts);
                    }
                    Step::v_Record(precompiled) => {
                        let fields = super::signatures::record_names(&words[first..=end]);
                        if precompiled {
                            let count = arity(&item[2..]);
                            self.type_parameters(name, count);
                            self.type_arities.insert(name.clone(), count);
                            let names = fields.iter().map(|field| field.strip_prefix("p_").unwrap_or(field).to_owned()).collect();
                            self.types.insert(name.clone(), Declaration::Record(names));
                            self.functions.insert(name.clone(), fields.len());
                        }
                        self.typing.record(item, fields, (file, starts[first]));
                    }
                }
            },
        );
        *storage = std::sync::Arc::unwrap_or_clone(words);
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn discover_calls(
        &mut self, storage: &mut Vec<String>, namespace: &str, methods: bool, file: usize, starts: &[usize], imported: bool,
    ) {
        // Each header is a bounded view into the same token list. Return
        // ownership to the source before folding constants.
        let symbols = super::symbols::source_symbols(storage);
        let words = std::sync::Arc::new(std::mem::take(storage));
        let mut enclosing: (&[String], &[String]) = (&[], &[]);
        let mut previous: Option<(&[String], String)> = None;
        let mut public_contract = false;
        let mut contract = None;
        for symbol in symbols {
            let item = &words[symbol.first..symbol.end];
            let last = previous.take();
            let name = &item[1];
            if symbol.owner != 0 && item[0] == "type" {
                let owner = &words[symbol.owner];
                if words[symbol.owner-1] == "trait" {
                    self.typing.associated_declaration(owner, item);
                } else if let Some(contract) = contract {
                    self.typing.associated_definition(owner, contract, enclosing.0, item);
                }
                continue;
            }
            if matches!(item[0].as_str(), "struct" | "enum" | "type") {
                self.typing.layout_site(item, file, starts[symbol.first + 1],
                    symbol.variants.iter().map(|span| words[span.name].clone()));
            }
            if matches!(item[0].as_str(), "struct" | "enum") {
                let modifier = match &words[..symbol.first] {
                    [.., format, sparse] if format == "json" && sparse == "sparse" => "json",
                    [.., word] => word.as_str(),
                    [] => "",
                };
                self.typing.rules.declare(name, modifier);
                if matches!(modifier, "copy" | "ord" | "hash") {
                    for word in words[..symbol.first - 1].iter().rev().take(2) {
                        if !matches!(word.as_str(), "copy" | "ord" | "hash") { break; }
                        self.typing.rules.declare(name, word);
                    }
                }
                self.typing.type_requirements(item, file, starts[symbol.first + 1]);
            }
            match item[0].as_str() {
                "impl" => {
                    let implemented = symbol.owner >= symbol.first + 3 && words[symbol.owner - 1] == "for";
                    let limit = if implemented {
                        super::generics::after(&words[..symbol.owner], symbol.first + 1)
                    } else { symbol.owner };
                    contract = implemented.then(|| words[limit].as_str());
                    public_contract = implemented && self.contracts.exported.contains(&words[limit]);
                    enclosing = (&words[symbol.first + 1..limit], &words[symbol.owner..symbol.end]);
                    if implemented {
                        self.typing.rules.implement(enclosing.0, enclosing.1, &words[limit]);
                        self.methods.implements(&words[symbol.owner], &words[limit]);
                        self.typing.implementation(enclosing.0, enclosing.1, &words[limit..symbol.owner-1]);
                    }
                }
                "fn" => {
                    let open = super::generics::after(item, 2);
                    if item.get(open).is_none_or(|t| t != "(") { continue; }
                    let mut header = &item[open + 1..];
                    let target = if methods {
                        let owner = (symbol.owner != 0).then(|| words[symbol.owner].as_str());
                        let receiver = super::signatures::receiver_width(header);
                        if owner.is_some() && receiver > 0 {
                            header = &header[receiver..];
                            if header.first().is_some_and(|t| t == ",") { header = &header[1..]; }
                        }
                        let public = symbol.first > 0 && words[symbol.first - 1] == "pub"
                            || symbol.owner > 0 && public_contract;
                        self.methods.function(item, owner, public, receiver == 0)
                    } else {
                        format!("rv_{name}")
                    };
                    // Share adjacent free-function declarations only after
                    // comparing every token except the function name. Do
                    // not share receivers, body positions or inference IDs.
                    let shared = last.as_ref().filter(|(tokens, _)| symbol.owner == 0 && *tokens == &item[2..])
                        .and_then(|(_, key)| {
                            let layout = self.signatures.get(key)?.layout.clone();
                            self.typing.repeat(key, &target, file, starts[symbol.first]).then_some(layout)
                        });
                    if symbol.owner == 0 {
                        previous = Some((&item[2..], target.clone()));
                    }
                    let shape = shared.unwrap_or_else(|| {
                        self.typing.declare(&target, item, open, (symbol.owner != 0).then_some(enclosing),
                            (file, starts[symbol.first]));
                        std::rc::Rc::new(super::signatures::signature(&words, symbol.end - header.len()..symbol.end))
                    });
                    if symbol.owner > 0 && words[symbol.owner - 1] == "trait" {
                        let owner = &words[symbol.owner];
                        self.contracts.members.entry(owner.clone()).or_default().push(
                            super::constraints::Requirement {
                                name: name.clone(), labels: shape.names.clone(),
                                defaulted: words.get(symbol.end).is_some_and(|word| word == "{"),
                            }
                        );
                    }
                    // A precompiled interface has no body in this unit. Index
                    // its calls for arity checks without planning local inlining.
                    if imported && symbol.owner == 0 {
                        self.functions.insert(name.clone(), shape.names.len());
                        self.type_parameters(name, arity(&item[2..]));
                    }
                    let body = (!imported && symbol.owner == 0 && shape.defaults.is_empty() && shape.slots.is_empty())
                        .then_some((file, symbol.end));
                    let callback_body = !imported && symbol.owner == 0 && !shape.slots.is_empty()
                        && words.get(symbol.end).is_some_and(|word| word == "{");
                    self.signatures.insert(target, Signature {
                        callback_start: callback_body.then_some((file, symbol.end)), callback_body: false,
                        layout: shape, body, direct: false, scalar: false,
                        leaf_method: !imported && super::calls::leaf_method(
                            &words, symbol.owner, symbol.first, symbol.end,
                        ),
                    });
                }
                "trait" => {
                    public_contract = false;
                    contract = None;
                    let stop = super::generics::after(item, 2);
                    let params = &item[2..stop];
                    enclosing = (params, &[]);
                    if !params.is_empty() {
                        let count = super::generics::names(params).len();
                        self.contracts.arity.insert(name.clone(), count);
                        self.typing.type_requirements(&item[..stop], file, starts[symbol.first + 1]);
                    }
                    self.contracts.members.entry(name.clone()).or_default();
                    self.contracts.parents.discover(item, file, starts[symbol.first + 1]);
                    self.methods.trait_name(name);
                }
                "type" => {
                    if methods { self.methods.alias(item); }
                    self.aliases.discover(item, &mut self.typing);
                }
                "enum" => {
                    if methods { self.methods.record(item, namespace); }
                    self.typing.enumeration(item, &symbol.variants, &words, file, starts);
                }
                "struct" if symbol.end < words.len() => {
                    if methods { self.methods.record(item, namespace); }
                    let fields = super::signatures::record_names(&words[symbol.first..=symbol.end]);
                    if imported {
                        let count = arity(&item[2..]);
                        self.type_parameters(name, count);
                        self.type_arities.insert(name.clone(), count);
                        let names = fields.iter().map(|field| field.strip_prefix("p_").unwrap_or(field).to_owned()).collect();
                        self.types.insert(name.clone(), Declaration::Record(names));
                        self.functions.insert(name.clone(), fields.len());
                    }
                    self.typing.record(item, fields, (file, starts[symbol.first]));
                }
                _ => (),
            }
        }
        *storage = std::sync::Arc::unwrap_or_clone(words);
    }

    pub(super) fn has_field(&self, field: &str) -> bool {
        self.typing.has_field(field)
    }

    pub(super) fn constructor_fields(&self, target: &str) -> Option<&ConstructorFields> {
        self.typing.constructor_fields(target)
    }

    pub(super) fn optional_field(&self, words: &[String], parameters: &[String]) -> bool {
        self.aliases.optional(words, parameters)
    }

    pub(super) fn is_function(&self, target: &str) -> bool {
        self.signatures.contains_key(target)
    }

    #[cfg(rv_scanner)]
    pub(super) fn plan_calls(&mut self, files: &mut [super::constants::Source]) {
        use super::scanner::{RvList, rv_plan_awaits, rv_plan_reentry};
        // Lend the original token storage for the duration of both passes.
        let words = RvList::new(files.iter_mut()
            .map(|file| RvList::new(std::mem::take(&mut file.words))).collect());
        let items: Vec<_> = self.signatures.iter_mut().collect();
        let count = items.len() as u64;
        let cycles = rv_plan_reentry(words.clone(), count, |i| {
            let (name, entry) = &items[i as usize];
            let (file, at) = entry.callback_start?;
            Some(((*name).clone(), file as u64, at as u64))
        });
        let awaits = rv_plan_awaits(words.clone(), count, |i| {
            let (name, entry) = &items[i as usize];
            let site = entry.body.map(|(file, at)| (file as u64, at as u64));
            ((*name).clone(), site, self.typing.scalar_signature(name))
        }, |index, constructor| {
            items[index as usize].1.leaf_method && self.typing.constructor_fields(&constructor).is_some()
        });
        for (file, tokens) in files.iter_mut().zip(words.into_vec()) {
            file.words = tokens.into_vec();
        }
        for (i, (_, entry)) in items.into_iter().enumerate() {
            entry.callback_body = cycles.as_slice()[i];
            (entry.direct, entry.scalar) = awaits.as_slice()[i];
        }
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn plan_calls(&mut self, files: &mut [super::constants::Source]) {
        use std::sync::Arc;
        // Lend the token vectors to all bodies in their file without copying
        // the strings. Return them before the parser takes ownership.
        let words: Vec<_> = files.iter_mut()
            .map(|file| Arc::new(std::mem::take(&mut file.words))).collect();
        // Analyze only local callback declarations. An imported SDK
        // signature has no body and must keep the host calling convention.
        let candidates: Vec<_> = self.signatures.iter_mut().filter(|(_, item)| item.callback_start.is_some()).collect();
        if !candidates.is_empty() {
            let ids: HashMap<_, _> = candidates.iter().enumerate()
                .map(|(i, (name, _))| (name.as_str(), i as u64)).collect();
            let edges = candidates.iter().map(|(_, item)| {
                let (file, at) = item.callback_start.unwrap();
                super::calls::callback_edges(&words[file], at, |i| {
                    ids.get(format!("rv_{}", words[file][i]).as_str()).copied()
                })
            }).collect();
            for ((_, item), cyclic) in candidates.into_iter().zip(super::calls::callback_cycles(edges)) {
                item.callback_body = cyclic;
            }
        }
        let items = self.signatures.iter_mut().collect::<Vec<_>>();
        let names = items.iter().enumerate().map(|(index, (name, _))| (name.as_str(), index as u64))
            .collect();
        let bodies = items.iter().map(|(name, item)| {
            super::calls::body(&words, item.body, &names, self.typing.scalar_signature(name),
                |index, constructor| items[index].1.leaf_method && self.typing.constructor_fields(constructor).is_some())
        }).collect();
        for (file, tokens) in files.iter_mut().zip(words) {
            file.words = Arc::unwrap_or_clone(tokens);
        }
        for ((_, item), (cost, scalar)) in items.into_iter().zip(super::calls::direct_calls(bodies)) {
            item.direct = cost != 0;
            item.scalar = scalar;
        }
    }

    pub(super) fn leaf_method(&self, target: &str) -> bool {
        self.signatures.get(target).is_some_and(|signature| signature.leaf_method)
    }

    pub(super) fn scalar_call(&self, target: &str) -> bool {
        self.signatures.get(target).is_some_and(|signature| signature.scalar)
    }

    pub(super) fn direct_call(&self, target: &str) -> Option<bool> {
        self.signatures.get(target).map(|signature| signature.direct)
    }

    pub(super) fn callback_body(&self, target: &str) -> bool {
        self.signatures.get(target).is_some_and(|s| s.callback_body)
    }

    pub(super) fn callback_slot(&self, target: &str, position: usize) -> Option<CallbackSlot> {
        if let Some(item) = self.signatures.get(target) {
            return item.layout.slots.iter().find(|slot| slot.position == position).copied();
        }
        let arity = super::semantic_types::action_arity(target, position)?;
        Some(CallbackSlot { position, arity, writable: true })
    }

    pub(super) fn reference_slots(&self, target: &str) -> Vec<CallbackSlot> {
        if let Some(item) = self.signatures.get(target) {
            return item.layout.slots.clone();
        }
        let Some((_, slots)) = super::semantic_types::operation_layout(target) else { return Vec::new() };
        slots.iter().map(|&(position, arity)| CallbackSlot {
            position, arity, writable: self.callback_slot(target, position).is_some_and(|s| s.writable),
        }).collect()
    }

    pub(super) fn same_parameters(&self, left: &str, right: &str) -> bool {
        self.signatures.get(left).map(|s| &s.layout) == self.signatures.get(right).map(|s| &s.layout)
    }

    pub(super) fn defaults(&self, target: &str) -> &[usize] {
        self.signatures.get(target).map_or(&[], |s| &s.layout.defaults)
    }

    pub(super) fn parameter_names(&self, target: &str) -> Option<&[String]> {
        self.signatures.get(target).map(|s| s.layout.names.as_slice())
            .or_else(|| self.typing.operation_labels(target))
    }

    fn declare(&mut self, name: &str, decl: Declaration) -> Result<()> {
        if SIMPLE_TYPES.contains(&name) || CONTAINERS.contains(&name) {
            return Err(format!("reserved type name {name}"));
        }
        if self.contracts.members.contains_key(name) || self.types.insert(name.to_owned(), decl).is_some() {
            return Err(format!("duplicate type {name}"));
        }
        Ok(())
    }

    pub(super) fn type_alias(&mut self, name: &str, dependencies: AliasNames) -> Result<()> {
        // Each cycle closes when its last declaration is parsed, even across
        // files. Follow only other aliases. A record is a real type boundary.
        #[cfg(rv_scanner)]
        super::scanner::rv_alias_cycle(name.to_owned(), dependencies.clone(), |item| {
            match self.types.get(&item) {
                Some(Declaration::Alias(next)) => next.clone(),
                _ => AliasNames::new(Vec::new()),
            }
        })?;
        #[cfg(not(rv_scanner))]
        {
            let mut pending: Vec<_> = dependencies.iter().collect();
            let mut seen = BTreeSet::new();
            while let Some(item) = pending.pop() {
                if item == name { return Err(format!("recursive type alias {name}")); }
                if seen.insert(item) {
                    if let Some(Declaration::Alias(next)) = self.types.get(item) {
                        pending.extend(next);
                    }
                }
            }
        }
        self.declare(name, Declaration::Alias(dependencies))
    }

    pub(super) fn record(&mut self, name: &str, fields: BTreeSet<String>) -> Result<()> {
        self.function(name, fields.len())?;
        self.declare(name, Declaration::Record(fields))
    }

    pub(super) fn enumeration(
        &mut self,
        name: &str,
        variants: BTreeMap<String, Fields>,
    ) -> Result<()> {
        self.declare(name, Declaration::Enum(variants))
    }

    pub(super) fn function(&mut self, name: &str, count: usize) -> Result<()> {
        if self.constants.contains_key(name) {
            return Err(format!("function or constructor {name} conflicts with a constant"));
        }
        if self.functions.insert(name.to_owned(), count).is_some() {
            return Err(format!("duplicate function or constructor {name}"));
        }
        Ok(())
    }

    pub(super) fn type_parameters(&mut self, name: &str, count: usize) {
        if count != 0 { self.arities.insert(name.to_owned(), count); }
    }

    pub(super) fn type_arguments(&mut self, pos: usize, name: &str, count: usize) {
        self.pending.push((pos, Usage::TypeArguments(name.to_owned(), count)));
    }

    pub(super) fn value(&mut self, pos: usize, target: &str, fields: Supplied, rest: bool) {
        self.typing.construction(pos, target);
        self.shape(pos, target, fields, rest);
    }

    pub(super) fn shape(&mut self, pos: usize, target: &str, fields: Supplied, rest: bool) {
        if let Some(target) = target.strip_prefix("rv_") {
            self.pending.push((
                pos,
                Usage::Value {
                    target: target.to_owned(),
                    fields,
                    rest,
                },
            ));
        }
    }

    pub(super) fn callback(&mut self, pos: usize, target: &str, expected: usize) {
        if let Some(name) = target.strip_prefix("rv_") {
            self.pending
                .push((pos, Usage::Callback(name.to_owned(), expected)));
        }
    }

    pub(super) fn exhaustive(&mut self, pos: usize, name: &str, covered: BTreeSet<String>) {
        self.pending
            .push((pos, Usage::Match(name.to_owned(), covered)));
    }

    pub(super) fn product(&mut self, pos: usize, cases: super::parser::Product) {
        self.pending.push((pos, Usage::Product(cases)));
    }

    pub(super) fn pattern_tags(&self, owner: &str) -> Option<Vec<(String, Fields)>> {
        match self.types.get(owner)? {
            Declaration::Record(fields) => Some(vec![(format!("rv_{owner}"), Fields::Named(fields.clone()))]),
            Declaration::Enum(variants) if variants.len() <= 256 => Some(variants.iter().map(|(v, fields)| {
                (format!("rv_{owner}::v_{v}"), fields.clone())
            }).collect()),
            _ => None,
        }
    }

    pub(super) fn finish_file(&mut self, offsets: &[usize]) -> Checks {
        let mut checks = std::mem::take(&mut self.pending);
        for (pos, usage) in &mut checks {
            *pos = offsets[*pos];
            if let Usage::Value { fields: Fields::Named(fields), .. } = usage {
                for field in fields.values_mut() {
                    *field = offsets[*field];
                }
            }
        }
        Checks(checks)
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn validate(
        &self,
        checks: Checks,
        native_core: Option<&std::collections::HashSet<String>>,
        profile: Option<super::capabilities::Target>,
        mut report: impl FnMut(usize, String) -> bool,
    ) {
        for (mut offset, usage) in checks.0 {
            // A local definition, including one later in the file, can
            // share a name with a native-only prelude function.
            if let Some(profile) = profile {
                if let Usage::Value { target, fields: Fields::Positional(_), .. }
                    | Usage::Callback(target, _) = &usage
                {
                    if !self.functions.contains_key(target) {
                        if let Some(message) = profile.check("call", target) {
                            report(offset, message);
                            return;
                        }
                    }
                }
            }
            if let Some(native) = native_core {
                if let Usage::Value { target, fields: Fields::Positional(_), .. }
                    | Usage::Callback(target, _) = &usage
                {
                    if !self.functions.contains_key(target) && native.contains(target) {
                        let reason = if target == "sleep" {
                            "sleep requires the native scheduler".to_owned()
                        } else {
                            format!("{target} is unavailable in the playground")
                        };
                        report(offset, reason);
                        return;
                    }
                }
            }
            // Type references are independent after declaration collection.
            // Stop on structural errors that could cause cascading messages.
            let independent = matches!(usage, Usage::TypeName(..));
            if let Err(message) = self.check(usage, &mut offset) {
                if !report(offset, message) || !independent { return; }
            }
        }
    }

    #[cfg(not(rv_scanner))]
    fn check(&self, usage: Usage, at: &mut usize) -> Result<()> {
        match usage {
            Usage::TypeName(name, actual) => {
                if self.types.contains_key(&name) {
                    check_arity(&name, self.type_arities.get(&name).copied().unwrap_or(0), actual)?;
                } else if CONTAINERS.contains(&name.as_str()) {
                    if name == "result" { return Err("result expects 1 or 2 type arguments, got 0".into()); }
                    check_arity(&name, if name.starts_with("map") { 2 } else { 1 }, actual)?;
                } else if self.complete_types {
                    let visible = self.types.keys().map(String::as_str)
                        .filter(|s| !s.starts_with("__rv_local_"));
                    let choices = SIMPLE_TYPES.iter().chain(CONTAINERS).copied().chain(visible);
                    return Err(super::spelling::unknown("type", &name, choices));
                }
            }
            Usage::TypeArguments(name, actual) => {
                let expected = if self.functions.contains_key(&name) || self.types.contains_key(&name) {
                    self.arities.get(&name).copied().unwrap_or(0)
                } else {
                    super::semantic_types::explicit_parameters(&format!("rv_{name}"))
                        .map_or(0, |(_, _, count)| count)
                };
                check_arity(&name, expected, actual)?;
            }
            Usage::Value {
                target,
                fields,
                rest,
            } => {
                let owner = target.split_once("::v_").map_or(target.as_str(), |(name, _)| name);
                if matches!(self.types.get(owner), Some(Declaration::Alias(_))) && !self.functions.contains_key(owner) {
                    return Err(format!("{owner} is a type alias. Use the original constructor"));
                }
                if let Some((name, variant)) = target.split_once("::v_") {
                    match self.types.get(name) {
                        Some(Declaration::Enum(variants)) => {
                            let label = format!("{name}::{variant}");
                            let shape = variants
                                .get(variant)
                                .ok_or_else(|| format!("unknown variant {label}"))?;
                            shape.check(&label, fields, rest, at)?;
                        }
                        Some(Declaration::Record(_)) => {
                            return Err(format!("{name} is a record and has no variants"))
                        }
                        Some(Declaration::Alias(_)) | None => {}
                    }
                } else if let Fields::Positional(actual) = fields {
                    if let Some(&expected) = self.functions.get(&target) {
                        count(&target, expected, actual)?;
                    }
                } else if let Fields::Named(actual) = fields {
                    match self.types.get(&target) {
                        Some(Declaration::Record(expected)) => {
                            named(&target, expected, &actual, rest, at)?
                        }
                        Some(Declaration::Enum(_)) => {
                            return Err(format!("expected a variant of {target}"))
                        }
                        Some(Declaration::Alias(_)) | None => {}
                    }
                }
            }
            Usage::Callback(name, expected) => {
                if let Some(&actual) = self.functions.get(&name) {
                    callback(&name, expected, actual)?;
                }
            }
            Usage::Product(cases) => cases.check(self)?,
            Usage::Match(name, covered) => {
                if let Some(Declaration::Enum(variants)) = self.types.get(&name) {
                    exhaustive(&name, variants, &covered)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(not(rv_scanner))]
fn callback(name: &str, expected: usize, actual: usize) -> Result<()> {
    if actual != expected {
        return Err(format!("callback {name} must take {}, got {actual}", arguments(expected)));
    }
    Ok(())
}

#[cfg(not(rv_scanner))]
fn exhaustive(name: &str, variants: &BTreeMap<String, Fields>, covered: &BTreeSet<String>) -> Result<()> {
    if let Some(missing) = variants.keys().find(|v| !covered.contains(*v)) {
        return Err(format!("match needs an unconditional arm for {name}::{missing} or a final _ arm"));
    }
    Ok(())
}

#[cfg(not(rv_scanner))]
impl Fields {
    fn check(&self, label: &str, supplied: Supplied, rest: bool, at: &mut usize) -> Result<()> {
        match (self, supplied) {
            (Self::Unit, Fields::Unit) => Ok(()),
            (Self::Positional(expected), Fields::Positional(actual)) => {
                count(label, *expected, actual)
            }
            (Self::Named(expected), Fields::Named(actual)) => named(label, expected, &actual, rest, at),
            (Self::Unit, _) => Err(format!("{label} has no payload")),
            (Self::Positional(n), _) => {
                Err(format!("{label} expects {} in parentheses", arguments(*n)))
            }
            (Self::Named(_), _) => Err(format!("{label} expects named fields")),
        }
    }
}

#[cfg(not(rv_scanner))]
pub(super) fn arguments(n: usize) -> String {
    format!("{n} argument{}", if n == 1 { "" } else { "s" })
}

#[cfg(not(rv_scanner))]
fn count(label: &str, expected: usize, actual: usize) -> Result<()> {
    if actual != expected {
        return Err(format!(
            "{label} expects {}, got {actual}",
            arguments(expected)
        ));
    }
    Ok(())
}

#[cfg(not(rv_scanner))]
fn named(
    label: &str,
    expected: &BTreeSet<String>,
    actual: &BTreeMap<String, usize>,
    rest: bool,
    at: &mut usize,
) -> Result<()> {
    if let Some((extra, offset)) = actual.iter()
        .filter(|(name, _)| !expected.contains(*name))
        .min_by_key(|(_, pos)| *pos)
    {
        *at = *offset;
        let mut message = format!("unknown field {extra} in {label}");
        let choices = expected.iter().filter(|name| !actual.contains_key(*name));
        if let Some(name) = super::spelling::closest(extra, choices.map(String::as_str)) {
            message.push_str(&format!("\n  = did you mean `{name}`?"));
        }
        return Err(message);
    }
    if !rest {
        if let Some(missing) = expected.iter().find(|name| !actual.contains_key(*name)) {
            return Err(format!("missing field {missing} in {label}"));
        }
    }
    Ok(())
}
