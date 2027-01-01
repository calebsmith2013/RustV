use super::{
    abi::Interface,
    flow::Action as FlowOp,
    ir::{Argument, Call, ExitKind, Op, Value},
    declarations::{Declarations, Fields},
    Result,
};
#[cfg(not(rv_scanner))]
use super::ir::Instruction;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[path = "cleanup.rs"]
mod cleanup;
#[path = "expression_ir.rs"]
mod expression_ir;

#[path = "reads.rs"]
mod reads;

#[cfg(not(rv_scanner))]
#[path = "tables.rs"]
mod tables;

#[cfg(not(rv_scanner))]
#[path = "syntax_seed.rs"]
mod syntax;
#[cfg(rv_scanner)]
use super::scanner as syntax;

#[cfg(not(rv_scanner))]
fn check_arity(module: &str, name: &str, expected: usize, actual: usize) -> Result<()> {
    // Most explicit calls match their declarations. Only copy the names
    // when resolving an alternative arity or explaining a mismatch.
    if expected == actual { return Ok(()); }
    let issue = syntax::rv_type_argument_issue(
        module.to_owned(), name.to_owned(), expected as u64, actual as u64,
    );
    if issue.is_empty() { Ok(()) } else { Err(issue) }
}

// Keep angle brackets separate in the scanner, since list<list<int>> and
// similar types need one closing token per argument list. Only an expression
// with a left operand may combine them into a shift or a >= comparison.
#[cfg(rv_scanner)]
pub(super) fn infix_at(words: &[String]) -> Option<(Op, usize)> {
    use super::ir::operator_chars;
    let first = operator_chars(words.first()?);
    let second = operator_chars(words.get(1).map_or("", String::as_str));
    let (op, width) = super::scanner::rv_read_operator(first, second)?;
    Some((op, width as usize))
}

#[cfg(not(rv_scanner))]
pub(super) fn infix_at(words: &[String]) -> Option<(Op, usize)> {
    let token = binary_operator(words)?;
    let (op, false) = Instruction::decode(token)? else { return None };
    let width = if token.len() > words.first()?.len() { 2 } else { 1 };
    Some((op, width))
}

#[cfg(not(rv_scanner))]
pub(super) fn binary_operator(words: &[String]) -> Option<&str> {
    let first = words.first()?.as_str();
    Some(match (first, words.get(1).map(String::as_str)) {
        // This separator belongs to a condition, not a binary expression.
        // Its zero precedence also stops the playground at the same token.
        ("&&", Some("let")) => "&& let",
        ("<", Some("<")) => "<<",
        (">", Some(">")) => ">>",
        (">", Some("=")) => ">=",
        _ => first,
    })
}

// A shift assignment and the end of a nested type can both spell >>=.
// Combine these tokens only after an assignment target. Keep the editor,
// formatter and seed in step with assignment_at in compiler/syntax.rv.
#[cfg(not(rv_scanner))]
pub(super) fn bit_assignment(words: &[String]) -> Option<(&'static str, usize)> {
    let [first, second, rest @ ..] = words else { return None };
    Some(match (first.as_str(), second.as_str()) {
        ("&", "=") => ("&=", 2),
        ("|", "=") => ("|=", 2),
        ("^", "=") => ("^=", 2),
        ("<", "<=") => ("<<=", 2),
        ("<", "<") if rest.first().is_some_and(|s| s == "=") => ("<<=", 3),
        (">", ">") if rest.first().is_some_and(|s| s == "=") => (">>=", 3),
        _ => return None,
    })
}

const PREFIX: u8 = 10;

#[cfg(not(rv_scanner))]
pub(super) fn precedence(token: &str) -> u8 {
    match super::ir::Instruction::decode(token) {
        Some((op, false)) => operator_level(op),
        _ => 0,
    }
}

#[cfg(all(rv_scanner, browser_frontend))]
pub(super) fn operator_level(op: super::ir::Op) -> u8 {
    super::scanner::rv_binary_operator(op) as u8
}

#[cfg(not(rv_scanner))]
pub(super) fn operator_level(op: super::ir::Op) -> u8 {
    use super::ir::Op::*;
    match op {
        v_Or => 1,
        v_And => 2,
        v_Greater | v_Less | v_Equal | v_Unequal | v_LessEqual | v_GreaterEqual => 3,
        v_BitOr => 4,
        v_BitXor => 5,
        v_BitAnd => 6,
        v_ShiftLeft | v_ShiftRight => 7,
        v_Add | v_Subtract => 8,
        v_Multiply | v_Divide | v_Remainder => 9,
        v_Store => 0,
    }
}

#[path = "operations.rs"]
mod operations;

#[cfg(rv_scanner)]
pub(super) use syntax::rv_ScopeBinding as Binding;

// Seed counterpart of compiler/scope_bindings.rv.
#[cfg(not(rv_scanner))]
#[allow(non_camel_case_types)]
#[derive(Clone, Copy)]
pub(super) enum Binding {
    v_Immutable,
    v_Mutable,
    v_LocalList(u64),
    v_Lent(bool),
    v_Callback(u64, bool),
    v_FrozenCallback,
}

enum ArgumentContext<'a> {
    Ordinary,
    Method(&'a super::ir::Method),
    Spawn,
}

// Only a complete initializer can choose local storage. Nested
// expressions and loop sources cannot change the binding's representation.
enum ExpressionSite<'a> {
    Value,
    // A direct text read already produces the iterator for the for loop.
    LoopSource(&'a mut bool),
    MutableInitializer { name: usize, binding: &'a mut Binding },
}

// Only the innermost loop may receive a break. A callback starts a new
// control-flow scope even when it captures bindings from the outer loop.
#[derive(Clone, Copy, Default, PartialEq)]
enum LoopKind {
    #[default]
    Outside,
    Iteration,
    Value,
}

struct Place {
    indices: String,
    place: String,
    element: Option<String>,
    ty: super::inference::Id,
}

#[derive(Clone, Default)]
struct Scope {
    bindings: super::locals::Locals,
    return_type: super::inference::Id,
    stored_body: bool,
    in_callback: bool,
    action: bool,
    callback_refs: bool,
    uses: Option<function_values::Uses>,
    callback_body: usize,
    transfer: Option<usize>,
    // Present only in an arm consisting of one integer counter update.
    counter_guard: Option<Box<str>>,
    return_end: usize,
    return_block: usize,
    output_hint: Option<std::rc::Rc<str>>,
    tail_type: super::inference::Id,
    receivers: HashMap<String, String>,
    cleanup: Option<std::sync::Arc<Vec<u64>>>,
    iteration_start: usize,
    loop_kind: LoopKind,
    loop_target: Option<u64>,
    loop_value: super::inference::Id,
    try_target: Option<(usize, super::inference::Id)>,
}

impl Scope {
    #[cfg(rv_scanner)]
    fn comparison_operand(&self, words: &std::sync::Arc<Vec<String>>, start: usize, end: usize) -> bool {
        syntax::comparison(words.clone(), start, end, |pos| self.bindings.contains_key(&words[pos]))
    }

    // Rust comparisons read both places by reference. A call, indexing
    // operation with effects or larger expression can mutate a binding
    // before the comparison. Only elide snapshots for two complete reads.
    #[cfg(not(rv_scanner))]
    fn comparison_operand(&self, words: &std::sync::Arc<Vec<String>>, start: usize, end: usize) -> bool {
        let (before, after) = (&words[..start], &words[end..]);
        let left = |s: &str| matches!(s, "(" | "{" | "}" | ";" | "if" | "while" | "return" | "break" | "=" | "&&" | "||" | ",");
        let right = |s: &str| matches!(s, ")" | "}" | "{" | "]" | ";" | "," | "&&" | "||");
        let comparison = |op: &str| matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=");
        let simple = |word: &str| {
            matches!(word, "true" | "false") || word.starts_with('"')
                || word.as_bytes().first().is_some_and(u8::is_ascii_digit)
                || self.bindings.contains_key(word)
        };
        let (Some((prev, head)), Some((next, tail))) = (before.split_last(), after.split_first())
            else { return false };
        if left(prev) && comparison(next) {
            let mut rhs = if next == ">" && tail.first().is_some_and(|word| word == "=") {
                &tail[1..]
            } else { tail };
            if let [name, open, close, end, ..] = rhs {
                if name == "none" && open == "(" && close == ")" { return right(end); }
            }
            let Some((first, fields)) = rhs.split_first() else { return false };
            if !simple(first) { return false; }
            rhs = fields;
            if let [open, key, close, rest @ ..] = rhs {
                if open == "[" {
                    if close != "]" || !self.bindings.contains_key(first)
                        || !self.pure_offset(std::slice::from_ref(key))
                    {
                        return false;
                    }
                    rhs = rest;
                }
            }
            while let [dot, _, rest @ ..] = rhs {
                if dot != "." { break; }
                rhs = rest;
            }
            return rhs.first().is_some_and(|word| right(word));
        }
        if !right(next) { return false; }
        let mut lhs = match head {
            [prefix @ .., greater] if prev == "=" && greater == ">" => prefix,
            _ if comparison(prev) => head,
            _ => return false,
        };
        if let [.., start, name, open, close] = lhs {
            if name == "none" && open == "(" && close == ")" { return left(start); }
        }
        while let [rest @ .., dot, _] = lhs {
            if dot != "." { break; }
            lhs = rest;
        }
        // The left index has already been evaluated when we read the
        // right place. Borrow through a simple index only, never a call.
        if let [.., start, name, open, key, close] = lhs {
            if close == "]" && open == "[" && left(start) && self.bindings.contains_key(name)
                && self.pure_offset(std::slice::from_ref(key))
            {
                return true;
            }
        }
        matches!(lhs, [.., start, first] if left(start) && simple(first))
    }

    #[cfg(rv_scanner)]
    fn pure_offset(&self, key: &[String]) -> bool {
        super::scanner::rv_read_offset(reads::tokens(self, None, key), 0, key.len() as u64)
    }

    #[cfg(rv_scanner)]
    fn simple_place(&self, words: &[String]) -> Option<String> {
        super::scanner::rv_read_place(reads::tokens(self, None, words), 0, words.len() as u64)
    }

    // Computing this offset cannot modify the receiver. Include the
    // common case of a cursor plus or minus a constant.
    #[cfg(not(rv_scanner))]
    fn pure_offset(&self, key: &[String]) -> bool {
        let numeric = |s: &String| s.as_bytes().first().is_some_and(u8::is_ascii_digit);
        match key {
            [word] => numeric(word) || self.bindings.contains_key(word),
            [name, op, offset] if self.bindings.contains_key(name)
                && matches!(op.as_str(), "+" | "-" | "*" | "/" | "%" | "&" | "^" | "|") && numeric(offset) => true,
            _ => self.simple_place(key).is_some(),
        }
    }

    // A field path with no evaluation of its own. A value computed by a
    // function, subscript, or other expression still uses the normal call.
    #[cfg(not(rv_scanner))]
    fn simple_place(&self, words: &[String]) -> Option<String> {
        let (root, fields) = words.split_first()?;
        if !self.bindings.contains_key(root) {
            return None;
        }
        Self::field_path(self.place(root), fields)
    }

    fn local_list(&self, name: &str) -> bool {
        matches!(self.bindings.get(name), Some(Binding::v_LocalList(_)))
    }

    #[cfg(not(rv_scanner))]
    fn list_read(&self, name: &str, place: &str, index: &str) -> String {
        let method = if self.local_list(name) { "slice_ref" } else { "element_ref" };
        format!("RvList::{method}(&{place},{index})")
    }

    #[cfg(not(rv_scanner))]
    fn field_path(mut place: String, fields: &[String]) -> Option<String> {
        let mut fields = match fields {
            [rest @ .., comma] if comma == "," => rest,
            _ => fields,
        };
        while let [dot, field, rest @ ..] = fields {
            if dot != "." { return None; }
            place.push_str(if field.bytes().all(|byte| byte.is_ascii_digit()) { "." } else { ".p_" });
            place.push_str(field);
            fields = rest;
        }
        fields.is_empty().then_some(place)
    }
}

#[cfg(not(rv_scanner))]
pub(super) fn tuple_code(items: Vec<String>) -> String {
    if items.is_empty() { "()".into() } else { format!("({},)", items.join(",")) }
}

struct ParameterText {
    rendered: String,
    names: Vec<String>,
}

#[derive(Default)]
struct Parameters {
    shared: Option<std::rc::Rc<ParameterText>>,
    interface: super::semantic_types::Interface,
    params: Vec<String>,
    names: Vec<String>,
    defaults: Vec<(usize, String)>,
    external: Vec<(String, String)>,
    scope: Scope,
    exported: bool,
}

// The type declaration and the positional constructor carry the bounds.
// The constructed type mentions just the parameter names.
#[derive(Clone, Default)]
struct TypeParameters {
    bounds: Vec<String>,
    names: Vec<String>,
}

impl TypeParameters {
    #[cfg(not(rv_scanner))]
    fn lengths(&self) -> impl Iterator<Item = String> + '_ {
        self.names.iter().zip(&self.bounds).filter(|(_, bound)| bound.starts_with("const "))
            .map(|(name, _)| name[3..].to_owned())
    }
    #[cfg(rv_scanner)]
    fn declaration(&self) -> String {
        syntax::rv_generic_clause(syntax::RvList::new(self.bounds.clone()))
    }

    #[cfg(not(rv_scanner))]
    fn declaration(&self) -> String {
        if self.bounds.is_empty() { String::new() } else { format!("<{}>", self.bounds.join(",")) }
    }
    #[cfg(rv_scanner)]
    fn arguments(&self) -> String {
        syntax::rv_generic_clause(syntax::RvList::new(self.names.clone()))
    }

    #[cfg(not(rv_scanner))]
    fn arguments(&self) -> String {
        if self.names.is_empty() { String::new() } else { format!("<{}>", self.names.join(",")) }
    }
}

#[cfg(not(rv_scanner))]
impl TypeParameters {
    fn direct_bounds(&self) -> String {
        let extra = self.names.iter().zip(&self.bounds)
            .filter(|(_, bound)| !bound.contains("::json::Record") && !bound.starts_with("const "))
            .map(|(name, _)| format!("{name}: rustv_modules::json::Record"))
            .collect::<Vec<_>>().join(",");
        if extra.is_empty() { extra } else { format!(" where {extra}") }
    }

    fn direct_writer(&self, name: &str, fields: &[(String, bool)]) -> String {
        let mut out = format!("rustv_modules::__rustv_record! {{ direct const _: () = {{ use rustv_modules::json::record; impl{} record::Visit for rv_{name}{}{} {{ fn visit(&self, {}: &mut dyn record::Row) -> Result<(),String> {{ ",
            self.declaration(), self.arguments(), self.direct_bounds(),
            if fields.is_empty() { "_row" } else { "row" });
        for (field, omit) in fields {
            if *omit { out.push_str(&format!("if self.p_{field}.is_some() {{ ")); }
            out.push_str(&format!("row.field(\"{field}\",&self.p_{field})?; "));
            if *omit { out.push_str("} "); }
        }
        out.push_str("Ok(()) } } }; }\n");
        out
    }

    fn direct_reader(&self, name: &str, fields: &[(String, Vec<String>, String)], strict: bool) -> String {
        let mut keys = Vec::new();
        let mut labels = Vec::new();
        let mut slots = String::new();
        let mut reads = String::new();
        let mut values = Vec::new();
        for (i, (field, spellings, fallback)) in fields.iter().enumerate() {
            let slot = format!("p_{field}");
            labels.push(format!("{field:?}"));
            for spelling in spellings { keys.push(format!("({spelling},{i})")); }
            slots.push_str(&format!("let mut {slot} = None; "));
            reads.push_str(&format!("{i} => _field.slot(&mut {slot}),"));
            values.push(if fallback.is_empty() {
                format!("{slot}: end.required({i},{slot})?")
            } else {
                format!("{slot}: {slot}.unwrap_or_else({fallback})")
            });
        }
        format!("rustv_modules::__rustv_record! {{ direct const _: () = {{ use rustv_modules::json::record; impl{} \
            record::Unpack for rv_{name}{}{} {{ fn unpack(input: record::Reader) -> record::Decoded<Self> {{ \
            static LAYOUT: ::std::sync::OnceLock<record::Layout> = ::std::sync::OnceLock::new(); \
            let layout = LAYOUT.get_or_init(|| record::layout(\"{name}\",&[{}],&[{}],{strict})); \
            {slots}let end = input.fields(layout,|index,_field| match index {{ {reads}_ => unreachable!() }})?; \
            Ok((Self {{ {} }},end.position())) }} }} }}; }}\n",
            self.declaration(), self.arguments(), self.direct_bounds(),
            labels.join(","), keys.join(","), values.join(","))
    }

    fn record_bounds(&self, writing: bool) -> String {
        let bound = if writing { "Serialize" } else { "Deserialize<'de>" };
        self.names.iter().zip(&self.bounds)
            .filter(|(_, bound)| !bound.contains("::json::Record") && !bound.starts_with("const "))
            .map(|(name, _)| format!("{name}: rustv_modules::serde::{bound}"))
            .collect::<Vec<_>>().join(",")
    }

    fn record_reader(&self, name: &str, fields: &[(String, Vec<String>, String)], strict: bool) -> String {
        let label = format!("rv_{name}");
        let target = format!("{label}{}", self.arguments());
        let count = fields.len();
        let plural = if count == 1 { "" } else { "s" };
        let expected = format!("struct {label} with {count} element{plural}");
        let header = if self.bounds.is_empty() {
            "impl<'de> ".to_owned()
        } else {
            format!("impl<'de,{}> ", self.bounds.join(","))
        };
        let mut extra = self.record_bounds(false);
        if !extra.is_empty() { extra.insert_str(0, " where "); }
        let mut keys = Vec::new();
        let mut cases = String::new();
        let mut slots = String::new();
        let mut reads = String::new();
        let mut named = Vec::new();
        let mut positional = Vec::new();
        for (index, (field, spellings, default)) in fields.iter().enumerate() {
            keys.extend_from_slice(spellings);
            cases.push_str(&format!("{} => Some({index}),", spellings.join("|")));
            slots.push_str(&format!("let mut p_{field} = None; "));
            reads.push_str(&format!("Some({index}) => {{ if p_{field}.is_some() {{ return Err(de::Error::duplicate_field({field:?})); }} p_{field} = Some(map.next_value()?); }} "));
            let (missing, short) = if default.is_empty() {
                (format!("record::missing::<_,A::Error>({field:?})?"),
                 format!("return Err(de::Error::invalid_length({index},&{expected:?}))"))
            } else {
                (format!("{default}()"), format!("{default}()"))
            };
            named.push(format!("p_{field}: match p_{field} {{ Some(v) => v, None => {missing} }}"));
            positional.push(format!("p_{field}: match seq.next_element()? {{ Some(v) => v, None => {short} }}"));
        }
        let source = if count == 0 { "_" } else { "mut seq" };
        let direct = self.direct_reader(name, fields, strict);
        format!("{direct}rustv_modules::__rustv_record! {{ serde const _: () = {{ use rustv_modules::{{json::record,serde::{{self,de}}}}; \
            const NAMES: &[&str] = &[{}]; \
            struct Reader<T>(::std::marker::PhantomData<fn() -> T>); \
            {header}de::Visitor<'de> for Reader<{target}>{extra} {{ type Value = {target}; \
            fn expecting(&self, out: &mut ::std::fmt::Formatter) -> ::std::fmt::Result {{ out.write_str(\"struct {label}\") }} \
            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> ::std::result::Result<Self::Value,A::Error> {{ \
            {slots}let key = record::Field {{ names: NAMES, count: {count}, strict: {strict}, lookup: |name| match name {{ {cases}_ => None }} }}; \
            while let Some(index) = map.next_key_seed(key)? {{ match index {{ {reads}_ => {{ map.next_value::<de::IgnoredAny>()?; }} }} }} \
            Ok({label} {{ {} }}) }} \
            fn visit_seq<A: de::SeqAccess<'de>>(self, {source}: A) -> ::std::result::Result<Self::Value,A::Error> {{ Ok({label} {{ {} }}) }} }} \
            {header}serde::Deserialize<'de> for {target}{extra} {{ fn deserialize<D: serde::Deserializer<'de>>(input: D) -> ::std::result::Result<Self,D::Error> {{ \
            input.deserialize_struct(\"{label}\",NAMES,Reader::<Self>(::std::marker::PhantomData)) }} }} }}; }}\n",
            keys.join(","), named.join(","), positional.join(","))
    }

    fn record_writer(&self, name: &str, fields: &[(String, bool)]) -> String {
        let declaration = self.declaration();
        let applied = self.arguments();
        let direct = self.direct_writer(name, fields);
        let mut out = format!("{direct}rustv_modules::__rustv_record! {{ serde const _: () = {{ use rustv_modules::serde; use serde::ser::SerializeStruct; impl{declaration} serde::Serialize for rv_{name}{applied}");
        let bounds = self.record_bounds(true);
        if !bounds.is_empty() { out.push_str(&format!(" where {bounds}")); }
        out.push_str(" { fn serialize<S: serde::Serializer>(&self, output: S) -> ::std::result::Result<S::Ok,S::Error> { let ");
        if !fields.is_empty() { out.push_str("mut "); }
        out.push_str(&format!("record = output.serialize_struct(\"rv_{name}\",{}", fields.len()));
        for (field, omit) in fields {
            if *omit { out.push_str(&format!(" - usize::from(self.p_{field}.is_none())")); }
        }
        out.push_str(")?; ");
        for (field, omit) in fields {
            if *omit {
                out.push_str(&format!("if self.p_{field}.is_none() {{ record.skip_field({field:?})?; }} else {{ "));
            }
            out.push_str(&format!("record.serialize_field({field:?},&self.p_{field})?; "));
            if *omit { out.push_str("} "); }
        }
        out.push_str("record.end() } } }; }\n");
        out
    }
}

// Preserve host diagnostics that list each field's spellings in lexical
// order. Compare decoded aliases, including escaped controls and quotes.
#[cfg(not(rv_scanner))]
fn record_spellings(field: &str, aliases: &[String]) -> Result<Vec<String>> {
    if aliases.is_empty() { return Ok(vec![format!("{field:?}")]); }
    let mut keys = vec![(field.to_owned(), format!("{field:?}"))];
    for literal in aliases {
        let mut value = String::new();
        let mut chars = literal[1..literal.len() - 1].chars();
        while let Some(ch) = chars.next() {
            value.push(if ch == '\\' { super::literals::escape(&mut chars)? } else { ch });
        }
        keys.push((value, literal.clone()));
    }
    keys.sort_unstable();
    Ok(keys.into_iter().map(|(_, token)| token).collect())
}

pub(super) struct Tokens {
    all: std::sync::Arc<Vec<String>>,
    pos: usize,
    try_blocks: bool,
    #[cfg(browser_frontend)]
    literals: Vec<usize>,
    #[cfg(browser_frontend)]
    labels: Vec<(usize, usize)>,
    #[cfg(browser_frontend)]
    metadata: BTreeMap<usize, Vec<String>>,
}

impl From<Vec<String>> for Tokens {
    fn from(words: Vec<String>) -> Self {
        Self {
            try_blocks: words.windows(2).any(|pair| pair[0] == "try"
                && matches!(pair[1].as_str(), "option" | "result")),
            all: std::sync::Arc::new(words),
            pos: 0,
            #[cfg(browser_frontend)]
            literals: Vec::new(),
            #[cfg(browser_frontend)]
            labels: Vec::new(),
            #[cfg(browser_frontend)]
            metadata: BTreeMap::new(),
        }
    }
}

impl Tokens {
    // Send scope-dependent decisions to the browser, so set[i] is still
    // an index when the source declares a local named set. Keep offsets.
    #[cfg(browser_frontend)]
    pub(super) fn browser_words(mut self, starts: &[usize]) -> super::constants::Source {
        let mut words = std::sync::Arc::unwrap_or_clone(self.all);
        for pos in self.literals {
            words[pos].insert(0, '@');
        }
        for (pos, parameter) in self.labels {
            words[pos] = format!("@arg{parameter}");
        }
        if self.metadata.is_empty() {
            return super::constants::Source { words, starts: starts.to_owned() };
        }
        let mut marked = super::constants::Source::default();
        for (pos, (word, &start)) in words.into_iter().zip(starts).enumerate() {
            for marker in self.metadata.remove(&pos).into_iter().flatten() {
                marked.words.push(marker);
                marked.starts.push(start);
            }
            marked.words.push(word);
            marked.starts.push(start);
        }
        marked
    }

    pub(super) fn tokens(&self) -> &[String] { &self.all }

    fn as_slice(&self) -> &[String] {
        &self.all[self.pos..]
    }
    pub(super) fn len(&self) -> usize {
        self.all.len() - self.pos
    }
}

#[derive(Clone, Copy)]
enum ClosureMode {
    Stored,
    Borrowed { arity: usize, writable: bool, wait: bool },
    Action { arity: usize },
    Job(usize),
}

#[cfg(all(not(rv_scanner), not(target_arch = "wasm32")))]
pub(super) fn mutates_argument(name: &str) -> bool {
    Mutation::named(name).is_some()
}

#[derive(Default)]
struct DataProperties {
    copy: bool,
    equal: bool,
    ordered: bool,
    hash: bool,
}

impl DataProperties {
    #[cfg(rv_scanner)]
    fn traits(&self) -> String {
        super::scanner::rv_data_traits(self.copy, self.equal, self.ordered, self.hash)
    }

    #[cfg(not(rv_scanner))]
    fn traits(&self) -> &'static str {
        if self.hash {
            return match (self.copy, self.ordered) {
                (true, true) => "Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash",
                (true, false) => "Clone, Copy, Debug, PartialEq, Eq, Hash",
                (false, true) => "Clone, PartialEq, Eq, PartialOrd, Ord, Hash",
                (false, false) => "Clone, PartialEq, Eq, Hash",
            };
        }
        match (self.copy, self.ordered) {
            (true, true) => "Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord",
            (true, false) => "Clone, Copy, Debug, PartialEq",
            (false, true) => "Clone, PartialEq, Eq, PartialOrd, Ord",
            (false, false) if self.equal => "Clone, PartialEq",
            (false, false) => "Clone",
        }
    }
}

// Keep one parsed declaration of each shape per file. Reuse syntax
// only, including the token following the declaration. Each occurrence
// still binds fresh type variables and receives its own reference checks.
#[cfg(rv_scanner)]
#[derive(Default)]
pub(super) struct HeaderSyntax {
    generics: Option<ParsedHeader<TypeParameters>>,
    signature: Option<ParsedHeader<PreparedSignature>>,
}

#[cfg(rv_scanner)]
struct PreparedSignature {
    parameters: Vec<(usize, Binding, Option<String>)>,
    output: String,
    text: std::rc::Rc<ParameterText>,
}

#[cfg(rv_scanner)]
struct ParsedHeader<T> {
    start: usize,
    next: usize,
    value: T,
}

#[cfg(rv_scanner)]
impl<T> ParsedHeader<T> {
    fn matches(&self, tokens: &Tokens) -> bool {
        let width = self.next - self.start;
        tokens.as_slice().get(..=width) == Some(&tokens.all[self.start..=self.next])
    }
}

pub(super) struct Probe {
    pub pos: usize,
    // A statement has no arm. Otherwise identify the decision by its
    // starting token and the outcome by its zero-based index.
    pub branch: Option<(&'static str, usize)>,
}

pub(super) struct Parser {
    pub(super) failure_code: Option<&'static str>,
    pub(super) flow: super::flow::Flow,
    pub(super) declarations: Declarations,
    pub(super) trace: Option<super::diagnostics::Trace>,
    pub(super) assertion_sites: Option<Vec<usize>>,
    pub(super) error_sites: Vec<usize>,
    pub(super) runtime_sites: Option<Vec<(usize, String)>>,
    pub(super) runtime_function: String,
    pub(super) probes: Option<(usize, Vec<Probe>)>,
    pub(super) assets: super::assets::Assets,
    pub(super) playground: Option<super::PlaygroundCalls>,
    pub(super) target: Option<super::capabilities::Target>,
    pub(super) asset_source: Option<std::path::PathBuf>,
    pub(super) compiled_web: bool,
    pub(super) synchronous: bool,
    pub(super) freestanding: bool,
    pub(super) spawned: bool,
    // Unlike the current function's join list, this flag spans the whole file.
    pub(super) has_spawn: bool,
    pub(super) deferred_calls: HashSet<String>,
    pub(super) folded: Option<expression_ir::Constant>,
    pub(super) closure_inputs: super::semantic_types::Inputs,
    // A complete, simple task wait can supply its enclosing callback's
    // future. Require an exact span so a postfix or branch still awaits.
    pub(super) wait_call: Option<(usize, usize)>,
    pub(super) shared_callbacks: BTreeSet<String>,
    pub(super) game_loop: bool,
    pub(super) canvas: bool,
    pub(super) exports: Vec<String>,
    pub(super) host_exports: Vec<String>,
    pub(super) standard: HashSet<String>,
    pub(super) external: HashSet<String>,
    pub(super) aliases: BTreeMap<String, String>,
    #[cfg(rv_scanner)]
    pub(super) type_imports: std::cell::OnceCell<syntax::TypeImports>,
    #[cfg(rv_scanner)]
    pub(super) headers: HeaderSyntax,
    pub(super) words: Tokens,
}

#[path = "collection_literals.rs"]
mod collection_literals;
use collection_literals::Collection;

#[path = "function_values.rs"]
mod function_values;

#[path = "implementations.rs"]
mod implementations;
use implementations::FunctionKind;

#[path = "named_arguments.rs"]
mod named_arguments;
use named_arguments::{Arguments, Order};

#[path = "mutations.rs"]
mod mutations;
#[path = "patterns.rs"]
mod patterns;
pub(super) use patterns::matrix::Product;
use mutations::Mutation;

pub(super) fn integer_value(token: &str, negative: bool) -> Result<(i128, super::integers::Integer)> {
    super::integers::Integer::read(token, negative)
}

fn integer_literal(token: &str, negative: bool) -> Result<String> {
    let (value, kind) = integer_value(token, negative)?;
    Ok(format!("{value}{}", kind.host()))
}

impl Parser {
    fn unknown_value(&self, scope: &Scope, name: &str) -> String {
        if name == "try" && self.at("{") {
            return "choose try option { ... } or try result { ... }".into();
        }
        let names = scope.bindings.keys().chain(self.declarations.constants.keys());
        super::spelling::unknown("value", name, names.map(String::as_str))
    }

    #[cfg(rv_scanner)]
    fn check_binding(&self, name: &str) -> Result<()> {
        let constant = self.declarations.constants.contains_key(name)
            || self.declarations.lengths.contains(name);
        syntax::rv_binding_conflict(name.to_owned(), constant)
    }

    #[cfg(not(rv_scanner))]
    fn check_binding(&self, name: &str) -> Result<()> {
        if name == "defer" { return Err("defer is a reserved keyword".into()); }
        if self.declarations.constants.contains_key(name) || self.declarations.lengths.contains(name) {
            return Err(format!("binding {name} conflicts with a constant"));
        }
        Ok(())
    }

    fn take(&mut self) -> Result<String> {
        let word = self
            .words
            .as_slice()
            .first()
            .ok_or("unexpected end of file")?
            .clone();
        self.words.pos += 1;
        Ok(word)
    }
    fn discard(&mut self) -> Result<()> {
        if self.words.as_slice().is_empty() { return Err("unexpected end of file".into()); }
        self.words.pos += 1;
        Ok(())
    }
    pub(super) fn at(&self, word: &str) -> bool {
        self.words.as_slice().first().is_some_and(|s| s == word)
    }
    pub(super) fn expect(&mut self, word: &str) -> Result<()> {
        if self.at(word) {
            self.words.pos += 1;
            return Ok(());
        }
        let got = self.take()?;
        #[cfg(rv_scanner)]
        return Err(syntax::rv_required_token(got, word.to_owned()));
        #[cfg(not(rv_scanner))]
        if got == "@}" {
            Err(format!("expected {word} before the end of the interpolation field"))
        } else {
            Err(format!("expected {word}, got {got}"))
        }
    }
    #[cfg(rv_scanner)]
    pub(super) fn end_arguments(&mut self) -> Result<()> {
        let words = syntax::shared_tokens(self.words.all.clone());
        let end = syntax::rv_fixed_argument_end(words, self.words.pos as u64)
            .map_err(|(at, issue)| { self.words.pos = at as usize; issue })?;
        self.words.pos = end as usize;
        Ok(())
    }

    #[cfg(rv_scanner)]
    pub(super) fn name(&mut self) -> Result<String> {
        let words = syntax::shared_tokens(self.words.all.clone());
        let (next, name) = syntax::rv_pattern_identifier(words, self.words.pos as u64)
            .map_err(|(at, issue)| { self.words.pos = at as usize; issue })?;
        self.words.pos = next as usize;
        Ok(name)
    }

    #[cfg(not(rv_scanner))]
    // Fixed-arity operations reach here after parsing a nonempty argument
    // list. Do not accept a leading comma in an empty call or grouping.
    pub(super) fn end_arguments(&mut self) -> Result<()> {
        if self.at(",") && self.words.as_slice().get(1).is_some_and(|next| next == ")") {
            self.discard()?;
        }
        self.expect(")")
    }
    #[cfg(not(rv_scanner))]
    pub(super) fn name(&mut self) -> Result<String> {
        self.name_ref().map(str::to_owned)
    }
    #[cfg(not(rv_scanner))]
    fn name_ref(&mut self) -> Result<&str> {
        self.discard()?;
        let name = &self.words.all[self.words.pos - 1];
        if name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            Ok(name)
        } else if name == "@}" {
            Err("expected an identifier before the end of the interpolation field".into())
        } else {
            Err(format!("expected identifier, got {name}"))
        }
    }
    #[cfg(not(rv_scanner))]
    // Grouping and a one-element tuple differ by the trailing comma. The
    // opening parenthesis has already been consumed by the caller.
    pub(super) fn parenthesized<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> Result<T>,
        tuple: impl FnOnce(Vec<T>) -> T,
    ) -> Result<T> {
        let mut items = Vec::new();
        while !self.at(")") {
            let next = item(self)?;
            if !self.at(",") {
                self.expect(")")?;
                if items.is_empty() { return Ok(next); }
                items.push(next);
                return Ok(tuple(items));
            }
            items.push(next);
            self.discard()?;
        }
        self.expect(")")?;
        Ok(tuple(items))
    }

    #[cfg(rv_scanner)]
    fn projection(&mut self, output: &mut String) -> Result<()> {
        let tokens = syntax::shared_tokens(self.words.all.clone());
        let field = syntax::rv_field_projection(tokens, self.words.pos as u64)
            .map_err(|(pos, error)| { self.words.pos = pos as usize; error })?;
        self.words.pos = field.0 as usize;
        output.push_str(&field.1);
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    fn projection(&mut self, output: &mut String) -> Result<()> {
        if self.words.as_slice().first().is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit())) {
            self.discard()?;
            let index = &self.words.all[self.words.pos - 1];
            if (index.len() > 1 && index.starts_with('0')) || index.parse::<u32>().is_err() {
                return Err(format!("invalid tuple index {index}. Use decimal digits without leading zeros"));
            }
            output.push_str(index);
        } else {
            let name = self.name_ref()?;
            output.push_str("p_");
            output.push_str(name);
        }
        Ok(())
    }

    // Reuse the suffix just written to the generated place for type lookup.
    // Both reads and assignment targets must check exactly the same field.
    fn append_field(&mut self, place: &mut String, receiver: super::inference::Id)
        -> Result<super::inference::Id>
    {
        place.push('.');
        let start = place.len();
        self.projection(place)?;
        Ok(self.declarations.typing.field(self.words.pos - 1, receiver, &place[start..]))
    }
    #[cfg(not(rv_scanner))]
    pub(super) fn reserved_name(name: &str) -> bool {
        matches!(name, "_" | "lantern" | "as" | "use" | "fn" | "mut" | "let" | "const"
            | "struct" | "enum" | "copy" | "return" | "spawn" | "defer" | "if" | "else" | "match"
            | "for" | "in" | "while" | "break" | "continue" | "true" | "false" | "unit")
    }

    // Lend the file's tokens and consult the host catalogs on demand.
    // Keep the cursor after the failing token for byte and JSON locations.
    #[cfg(rv_scanner)]
    pub(super) fn file_imports(&mut self, libraries: &mut super::Libraries) -> Result<bool> {
        let mode = syntax::rv_ImportMode {
            p_synchronous: libraries.synchronous,
            p_frontend: libraries.frontend_only,
            p_sdk_only: libraries.sdk_only,
        };
        let plan = syntax::rv_file_imports(
            syntax::shared_tokens(self.words.all.clone()), libraries.abi.is_some(),
            libraries.host_declarations, mode,
            |group, name| libraries.target.and_then(|target| target.check(&group, &name)),
            |kind, name| (kind == "sdk" && libraries.cargo_imports.contains(&name))
                || (kind == "rust" && libraries.packages.contains(&name)),
            |name| super::synchronous::supports(&name),
            |name| self.declarations.typing.sdk_package(&name),
            |name| {
                if !super::is_standard_module(&name) {
                    return Some(super::spelling::unknown("standard module", &name,
                        super::STANDARD_MODULES.iter().map(|&(name, _)| name)));
                }
                self.playground.as_ref().filter(|calls| !calls.modules.contains_key(&name))
                    .map(|_| format!("use std {name} is unavailable in the playground"))
            },
        ).map_err(|(at, issue)| { self.words.pos = at as usize; issue })?;
        self.words.pos = plan.p_next as usize;
        self.standard.extend(plan.p_standard.as_set().iter().cloned());
        self.aliases = plan.p_aliases.into_map();
        for (name, sdk) in plan.p_packages.into_map() {
            if sdk {
                libraries.packages.insert(name.clone());
            } else {
                libraries.external = true;
                libraries.cargo_imports.insert(name.clone());
            }
            self.external.insert(name);
        }
        Ok(plan.p_lantern)
    }

    #[cfg(not(rv_scanner))]
    fn module_alias_conflict(&self, name: &str, alias: bool) -> Result<()> {
        let taken = self.aliases.contains_key(name)
            || (alias && (self.standard.contains(name) || self.external.contains(name)));
        if alias && (taken || Self::reserved_name(name)) {
            Err(format!("duplicate or reserved module alias {name}"))
        } else if taken {
            Err(format!("module {name} conflicts with an earlier alias"))
        } else {
            Ok(())
        }
    }

    // Keep canonical module identities for SDK selection, ABI checks and
    // callbacks. Only a name to the left of a module dot has a short form.
    #[cfg(not(rv_scanner))]
    pub(super) fn import_name(&mut self, module: String) -> Result<()> {
        self.module_alias_conflict(&module, false)?;
        if self.at("as") {
            self.discard()?;
            let alias = self.name()?;
            self.module_alias_conflict(&alias, true)?;
            self.aliases.insert(alias, module);
        }
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    fn module_name(&self, name: String) -> String {
        if self.at(".") {
            if let Some(module) = self.aliases.get(&name) {
                return module.clone();
            }
        }
        name
    }
    #[cfg(rv_scanner)]
    fn unknown_module(&self, kind: &str, name: &str) -> String {
        syntax::rv_module_error(
            self.type_imports().values(), kind.to_owned(), name.to_owned(), super::is_standard_module(name),
        )
    }

    #[cfg(not(rv_scanner))]
    fn unknown_module(&self, kind: &str, name: &str) -> String {
        if super::is_standard_module(name) {
            return format!("unknown {kind} {name}\n  = add `use std {name};` at the top of this file");
        }
        let imports = self.standard.iter().chain(&self.external).chain(self.aliases.keys());
        super::spelling::unknown(kind, name, imports.map(String::as_str))
    }

    fn check_feature(&self, feature: &str) -> Result<()> {
        match self.target.and_then(|target| target.check("feature", feature)) {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    #[cfg(rv_scanner)]
    fn restricted_item(&self, module: &str, item: &str) -> Option<String> {
        super::scanner::rv_restricted_item(
            module.to_owned(), item.to_owned(), self.synchronous, self.compiled_web,
            self.target.is_some(), |name| self.target.and_then(|target| target.check("call", &name)),
        )
    }

    #[cfg(not(rv_scanner))]
    fn restricted_item(&self, module: &str, item: &str) -> Option<String> {
        if (self.synchronous || self.compiled_web) && module == "stats" && operations::native_statistics(item) {
            return Some(format!("stats.{item} requires the native table runtime\n  = Use `rustv build` with a native SDK."));
        }
        if let Some(target) = self.target {
            if let Some(message) = target.check("call", &format!("{module}.{item}")) {
                return Some(message);
            }
        }
        if self.synchronous {
            match module {
                "encoding" if matches!(item, "open_aes256_gcm" | "sha1" | "sha1_bucket" | "sha1_parts"
                    | "sha256" | "sha256_parts" | "Sha1" | "Sha256") => {
                    return Some(format!("encoding.{item} is unavailable in synchronous modules\n  = only encoding conversions can be embedded"));
                }
                "url" if !matches!(item, "ip" | "Ip" | "network" | "Network" |
                                   "contains_ip" | "contains_network" | "segment" | "decode_segment") => {
                    return Some(format!("url.{item} is unavailable in synchronous modules\n  = only IP addresses, CIDR networks and URL segment conversions can be embedded"));
                }
                "unicode" if !matches!(item, "utf16" | "from_utf16" | "utf16_len" | "utf16_offset" | "utf16_index") => {
                    return Some(format!("unicode.{item} is unavailable in synchronous modules\n  = only UTF-16 conversions can be embedded"));
                }
                _ => {}
            }
        }
        None
    }

    #[cfg(rv_scanner)]
    fn qualified(&mut self, first: String) -> Result<String> {
        let choices = |module: &str| self.playground.as_ref().and_then(|calls| calls.modules.get(module));
        let parsed = syntax::rv_qualified_value(
            syntax::shared_tokens(self.words.all.clone()), self.words.pos as u64, first,
            self.type_imports().values(), self.freestanding, self.synchronous, self.compiled_web, self.target.is_some(),
            |name| super::is_standard_module(&name),
            |key| self.target.and_then(|target| target.check("call", &key)),
            |module, item| self.playground.as_ref().map(|_| {
                choices(&module).is_some_and(|names| names.contains(&item))
            }),
            |module, item| {
                super::spelling::closest(&item, choices(&module).into_iter().flatten().map(String::as_str))
                    .map(str::to_owned)
            },
        );
        let (end, value) = match parsed {
            Ok((at, code)) => (at, Ok(code)),
            Err((at, message)) => (at, Err(message)),
        };
        self.words.pos = end as usize;
        value
    }

    #[cfg(not(rv_scanner))]
    fn module_value(&mut self, module: &str) -> Result<String> {
        self.expect(".")?;
        let item = self.name()?;
        if let Some(message) = self.restricted_item(module, &item) {
            return Err(message);
        }
        self.seed_module_value(module, &item)
    }

    #[cfg(not(rv_scanner))]
    fn seed_module_value(&self, module: &str, item: &str) -> Result<String> {
        if self.freestanding && module == "math" && item == "fixed64" {
            return Err("math.fixed64 requires text allocation. Format the number in the host application.".into());
        }
        if let Some(calls) = &self.playground {
            let choices = calls.modules.get(module);
            if !choices.is_some_and(|names| names.contains(item)) {
                let mut message = format!("{module}.{item} is unavailable in the playground");
                if let Some(best) = super::spelling::closest(item,
                    choices.into_iter().flatten().map(String::as_str)) {
                    message.push_str(&format!("\n  = did you mean `{module}.{best}`?"));
                }
                return Err(message);
            }
        }
        match module {
            "host" if !self.synchronous => Ok(format!("host::rv_{item}")),
            "audio" | "parquet" => Ok(format!("rustv_{module}::rv_{item}")),
            "lantern" => Ok(format!("lantern::rv_{item}")),
            _ => Ok(format!("rustv_modules::{module}::rv_{item}")),
        }
    }

    #[cfg(not(rv_scanner))]
    fn qualified(&mut self, first: String) -> Result<String> {
        let first = self.module_name(first);
        if self.external.contains(&first) && self.at(".") {
            let mut path = format!("::{first}");
            while self.at(".") {
                self.discard()?;
                path.push_str("::");
                path.push_str(&self.name()?);
            }
            Ok(path)
        } else if (self.standard.contains(&first) || first == "lantern") && self.at(".") {
            self.module_value(&first)
        } else if self.at(".") {
            Err(self.unknown_module("value", &first))
        } else {
            Ok(format!("rv_{first}"))
        }
    }

    #[cfg(rv_scanner)]
    fn type_imports(&self) -> &syntax::TypeImports {
        self.type_imports.get_or_init(|| syntax::TypeImports::new(
            &self.standard, &self.external, &self.aliases, self.synchronous,
        ))
    }

    fn ty(&mut self) -> Result<String> {
        self.read_type(false)
    }

    #[cfg(rv_scanner)]
    fn reference_types(&mut self, range: std::ops::Range<usize>) -> Result<()> {
        let restricted = syntax::rv_restricted_annotations(
            self.synchronous, self.compiled_web, |name| self.standard.contains(&name),
        );
        let lengths = !self.declarations.lengths.is_empty();
        if restricted || lengths {
            let words = &self.words.all;
            if let Some((cursor, message)) = syntax::rv_annotation_issue(
                syntax::shared_tokens(words.clone()), range.start as u64, range.end as u64, restricted, lengths,
                |owner, item| {
                    let name = &words[owner as usize];
                    self.restricted_item(self.aliases.get(name).unwrap_or(name), &words[item as usize])
                },
                |i| self.declarations.lengths.contains(&words[i as usize]),
            ) {
                self.words.pos = cursor as usize;
                return Err(message);
            }
        }
        self.declarations.reference_types(&self.words.all, range);
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    fn reference_types(&mut self, range: std::ops::Range<usize>) -> Result<()> {
        if ((self.synchronous || self.compiled_web) && self.standard.contains("stats"))
            || (self.synchronous && (self.standard.contains("url") || self.standard.contains("unicode")
                || self.standard.contains("encoding")))
        {
            for (i, path) in self.words.all[range.clone()].windows(3).enumerate() {
                if path[1] != "." { continue; }
                let module = self.aliases.get(&path[0]).unwrap_or(&path[0]);
                if let Some(message) = self.restricted_item(module, &path[2]) {
                    self.words.pos = range.start + i + 3;
                    return Err(message);
                }
            }
        }
        if !self.declarations.lengths.is_empty() {
            for i in range.clone() {
                let token = &self.words.all[i];
                if self.declarations.lengths.contains(token) {
                    self.words.pos = i + 1;
                    return Err(format!("const {token} is an array length, not a type"));
                }
            }
        }
        self.declarations.reference_types(&self.words.all, range);
        Ok(())
    }

    fn read_type(&mut self, infer: bool) -> Result<String> {
        let start = self.words.pos;
        let code = self.parse_type(infer)?;
        self.reference_types(start..self.words.pos)?;
        Ok(code)
    }

    #[cfg(rv_scanner)]
    fn type_result<T>(&mut self, next: usize, result: Result<T>) -> Result<T> {
        self.words.pos = next;
        result.map_err(|message| {
            if message == "unknown type module" {
                if let Some(name) = self.words.all.get(next.saturating_sub(1)) {
                    return self.unknown_module("type module", name);
                }
            }
            message
        })
    }

    #[cfg(rv_scanner)]
    fn parse_type(&mut self, infer: bool) -> Result<String> {
        let (next, result) = super::scanner::parse_type(
            self.words.all.clone(),
            self.words.pos,
            self.type_imports(),
            infer,
        );
        self.type_result(next, result)
    }

    #[cfg(not(rv_scanner))]
    fn named_type(&mut self, base: String, infer: bool, depth: usize) -> Result<String> {
        if !self.at("<") { return Ok(base); }
        self.discard()?;
        let mut types = vec![self.seed_type(infer, depth + 1)?];
        while self.at(",") {
            self.discard()?;
            if self.at(">") { break; }
            types.push(self.seed_type(infer, depth + 1)?);
        }
        self.expect(">")?;
        Ok(format!("{base}<{}>", types.join(",")))
    }

    #[cfg(not(rv_scanner))]
    fn parse_type(&mut self, infer: bool) -> Result<String> {
        self.seed_type(infer, 0)
    }

    #[cfg(not(rv_scanner))]
    fn seed_type(&mut self, infer: bool, depth: usize) -> Result<String> {
        if depth > 96 {
            if !self.words.as_slice().is_empty() { self.take()?; }
            return Err("type nesting exceeds 96 levels".into());
        }
        if self.words.as_slice().first().is_some_and(|w| w.starts_with("@#")) {
            let length = self.take()?;
            let n = &length[2..];
            return Ok(if n.parse::<u32>().is_ok() { n.to_owned() } else { format!("rv_{n}") });
        }
        if self.at("fn") {
            self.discard()?;
            self.expect("(")?;
            let mut args = Vec::new();
            while !self.at(")") {
                args.push(self.seed_type(infer, depth + 1)?);
                if !self.at(",") { break; }
                self.discard()?;
            }
            self.expect(")")?;
            self.expect("-")?;
            self.expect(">")?;
            let output = self.seed_type(infer, depth + 1)?;
            return Ok(if self.synchronous {
                format!("std::sync::Arc<dyn Fn({}) -> {output} + Send + Sync>", args.join(","))
            } else {
                format!("RvFunction<{},{}>", tuple_code(args), output)
            });
        }
        if self.at("_") {
            let hole = self.take()?;
            if infer { return Ok(hole); }
            return Err("a declaration needs a concrete type or a type parameter instead of _".into());
        }
        if self.at("(") {
            self.discard()?;
            return self.parenthesized(|p| p.seed_type(infer, depth + 1), tuple_code);
        }
        let name = self.name()?;
        if self.at(":") && self.words.as_slice().get(1).is_some_and(|t| t == ":") {
            self.path_separator()?;
            let member = self.name()?;
            let owner = if name == "Self" { name } else { format!("rv_{name}") };
            return Ok(format!("{owner}::rv_{member}"));
        }
        let name = self.module_name(name);
        Ok(match name.as_str() {
            "Self" => "Self".to_owned(),
            "result" | "option" if self.at("<") => {
                self.expect("<")?;
                let value = self.seed_type(infer, depth + 1)?;
                let error = if name == "result" && self.at(",") {
                    self.discard()?;
                    self.seed_type(infer, depth + 1)?
                } else {
                    "String".into()
                };
                self.expect(">")?;
                if name == "option" {
                    format!("Option<{value}>")
                } else {
                    format!("std::result::Result<{value},{error}>")
                }
            }
            "map" | "map_key_view" | "map_value_view" if self.at("<") => {
                self.expect("<")?;
                let k = self.seed_type(infer, depth + 1)?;
                self.expect(",")?;
                let v = self.seed_type(infer, depth + 1)?;
                self.expect(">")?;
                let base = match name.as_str() {
                    "map_key_view" => "RvMapKeys",
                    "map_value_view" => "RvMapValues",
                    _ => "RvMap",
                };
                format!("{base}<{k},{v}>")
            }
            "unit" => "()".into(),
            _ if self.standard.contains(&name) && self.at(".") => {
                self.discard()?;
                let item = self.name()?;
                if name == "task" && matches!(item.as_str(), "Group" | "Cache" | "Slot" | "ReadSlot") {
                    self.expect("<")?;
                    let output = self.seed_type(infer, depth + 1)?;
                    self.expect(">")?;
                    return Ok(format!("rustv_modules::task::{item}<{output}>"));
                }
                if name == "parquet" {
                    format!("rustv_parquet::{item}")
                } else if name == "host" && !self.synchronous {
                    self.named_type(format!("host::{item}"), infer, depth)?
                } else {
                    self.named_type(format!("rustv_modules::{name}::{item}"), infer, depth)?
                }
            }
            "path" => "std::path::PathBuf".into(),
            "Mount" => "RvMount".into(),
            "Space" => "RvSpace".into(),
            "array" if self.at("<") => {
                self.expect("<")?;
                let element = self.seed_type(infer, depth + 1)?;
                self.expect(",")?;
                let mut size = self.take()?;
                if let Some(n) = size.strip_prefix("@#") {
                    size = format!("rv_{n}");
                } else if size.parse::<u32>().is_err() {
                    return Err("an array length must be a constant int".into());
                }
                self.expect(">")?;
                format!("RvArray<{element},{size}>")
            }
            "list" | "set" | "box" if self.at("<") => {
                self.expect("<")?;
                let element = self.seed_type(infer, depth + 1)?;
                self.expect(">")?;
                let base = match name.as_str() {
                    "box" => "RvBox",
                    "set" => "RvSet",
                    _ => "RvList",
                };
                format!("{base}<{element}>")
            }
            "text" => "String".into(),
            "image" => "Image".into(),
            "model" => "glb::Handle".into(),
            "bytes" => "std::sync::Arc<[u8]>".into(),
            "int" => "u64".into(),
            "i8" | "u8" | "i16" | "u16" | "i32" | "u32" | "i64" | "f32" | "f64" => name.to_owned(),
            "bool" => "bool".into(),
            "lantern" if self.at(".") => {
                self.discard()?;
                let item = self.name()?;
                self.named_type(format!("lantern::rv_{item}"), infer, depth)?
            }
            _ if self.at("<") => self.named_type(format!("rv_{name}"), infer, depth)?,
            _ if self.at(".") && !self.external.contains(&name) => {
                return Err(self.unknown_module("type module", &name));
            }
            _ => self.qualified(name)?,
        })
    }

    fn type_alias(&mut self) -> Result<String> {
        self.expect("type")?;
        let name = self.name()?;
        if Self::reserved_type(&name) {
            return Err(format!("reserved type alias {name}"));
        }
        let parameters = self.words.pos;
        let params = self.type_parameters(Some(&name))?;
        #[cfg(rv_scanner)]
        syntax::rv_alias_header((self.words.pos - parameters) as u64,
            |i| self.words.all[parameters + i as usize].clone())?;
        #[cfg(not(rv_scanner))]
        if self.words.all[parameters..self.words.pos].iter().any(|word| word == ":") {
            return Err("type alias parameters cannot have bounds. Put bounds on the function or record".into());
        }
        self.expect("=")?;
        let start = self.words.pos;
        let target = self.ty()?;
        let words = &self.words.all[start..self.words.pos];
        #[cfg(rv_scanner)]
        let (code, dependencies) = syntax::rv_alias_declaration(
            name.clone(), syntax::RvList::new(params.names), syntax::RvList::new(params.bounds),
            target, words.len() as u64, |i| words[i as usize].clone(),
        )?;
        #[cfg(not(rv_scanner))]
        let dependencies = {
            let mut dependencies: BTreeSet<_> = words.iter().enumerate()
                .filter(|(i, word)| super::modules::ident(word)
                    && (*i == 0 || words[*i - 1] != ".")
                    && words.get(*i + 1).is_none_or(|next| next != "."))
                .map(|(_, word)| word.clone())
                .collect();
            for parameter in &params.names {
                let plain = parameter.strip_prefix("rv_").unwrap();
                if !dependencies.remove(plain) && !words.iter().any(|t| t.strip_prefix("@#") == Some(plain)) {
                    return Err(format!("unused type parameter {plain} in alias {name}"));
                }
            }
            dependencies
        };
        self.declarations.type_alias(&name, dependencies)?;
        self.expect(";")?;
        self.exports.push(format!("rv_{name}"));
        #[cfg(rv_scanner)]
        return Ok(code);
        #[cfg(not(rv_scanner))]
        {
            let args = params.names.iter().zip(&params.bounds).map(|(n, b)|
                if b.starts_with("const ") { b.as_str() } else { n }).collect::<Vec<_>>();
            let args = if args.is_empty() { String::new() } else { format!("<{}>", args.join(",")) };
            Ok(format!("pub type rv_{name}{args} = {target};\n"))
        }
    }

    #[cfg(rv_scanner)]
    fn data_modifiers(&mut self) -> Result<DataProperties> {
        let words = self.words.as_slice();
        let flags = super::scanner::rv_data_modifiers(|i| {
            words.get(i as usize).cloned().unwrap_or_default()
        });
        self.words.pos += flags.p_consumed as usize;
        if !flags.p_failure.is_empty() {
            return Err(flags.p_failure);
        }
        Ok(DataProperties {
            copy: flags.p_copied,
            equal: flags.p_equal,
            ordered: flags.p_ordered,
            hash: flags.p_hashed,
        })
    }

    #[cfg(not(rv_scanner))]
    fn data_modifiers(&mut self) -> Result<DataProperties> {
        let mut data = DataProperties::default();
        while self.at("copy") || self.at("eq") || self.at("ord") || self.at("hash") {
            let modifier = self.take()?;
            let flag = match modifier.as_str() {
                "copy" => &mut data.copy,
                "ord" => &mut data.ordered,
                "hash" => &mut data.hash,
                _ => &mut data.equal,
            };
            if *flag { return Err(format!("duplicate {modifier} modifier")); }
            *flag = true;
            if !data.equal && (self.at("copy") || self.at("ord") || self.at("hash")) {
                continue;
            }
            if !self.at("struct") && !self.at("enum") {
                return Err(format!("{modifier} requires a struct or enum declaration"));
            }
        }
        Ok(data)
    }

    fn data_field(&mut self, data: &DataProperties) -> Result<String> {
        let start = self.words.pos;
        let field = self.ty()?;
        if data.ordered {
            self.declarations.field_bound(start, &self.words.all[start..self.words.pos], "ord");
        }
        if data.hash {
            self.declarations.field_bound(start, &self.words.all[start..self.words.pos], "hash");
        }
        Ok(field)
    }

    fn record(&mut self, format: Option<&str>, abi: Option<&mut Interface>, data: DataProperties) -> Result<String> {
        let sparse = format == Some("json") && self.at("sparse");
        if sparse {
            self.discard()?;
        }
        self.expect("struct")?;
        let name = self.name()?;
        self.exports.push(format!("rv_{name}"));
        if self.at("<") && abi.is_some() {
            return Err("native record layouts cannot have type parameters".into());
        }
        let parameters = self.type_header(Some(&name))?;
        self.declarations.type_parameters(&name, parameters.names.len());
        let declaration = parameters.declaration();
        let applied = parameters.arguments();
        let rules = self.declarations.typing.records().schema(&name);
        #[cfg(browser_frontend)]
        if rules.strict {
            self.words.metadata.entry(self.words.pos).or_default().push("@strict".into());
        }
        let mut defaults = String::new();
        let mut aliases = Vec::new();
        self.expect("(")?;
        let mut fields = Vec::new();
        let mut args = Vec::new();
        let mut init = Vec::new();
        let mut layout_fields = Vec::new();
        let mut encoded = Vec::new();
        let mut decoded = Vec::new();
        let mut columns = Vec::new();
        let mut cells = BTreeSet::new();
        let mut names = BTreeSet::new();
        while !self.at(")") {
            let start = self.words.pos;
            let ty = self.data_field(&data)?;
            let type_end = self.words.pos;
            let field = self.name()?;
            if !names.insert(field.clone()) {
                return Err(format!("duplicate field {field} in {name}"));
            }
            let migration = rules.migrations.get(&field);
            let default = migration.and_then(|m| m.default.as_deref());
            let optional = (sparse || default.is_some())
                && self.declarations.optional_field(&self.words.all[start..type_end], &parameters.names);
            #[cfg(browser_frontend)]
            if let Some(migration) = migration {
                for old in &migration.aliases {
                    self.words.metadata.entry(start).or_default().push(format!("@alias{old}"));
                }
            }
            let mut fallback = String::new();
            if let Some(tokens) = default {
                let value = super::record_rules::default_value(tokens, &self.declarations)
                    .map_err(|error| format!("{name}.{field} needs a constant default ({error})"))?;
                let expected = self.declarations.annotation(&self.words.all[start..type_end]);
                let graph = &mut self.declarations.typing.graph;
                let mut actual = graph.atom(&value.ty());
                let code = value.literal();
                #[cfg(browser_frontend)]
                self.words.metadata.entry(start).or_default().push(format!("@default{code}"));
                #[cfg(rv_scanner)]
                {
                    let result = super::scanner::rv_constant_storage(value.clone(), "String".into());
                    let code = super::scanner::rv_constant_expression(value, code);
                    let (helper, body) = super::scanner::rv_field_default(
                        name.clone(), fields.len() as u64, result, code, optional,
                    );
                    defaults.push_str(&body);
                    fallback = helper;
                }
                #[cfg(not(rv_scanner))]
                {
                    let mut code = code;
                    let result = match &value {
                        super::constants::Value::Text(_) => {
                            code = format!("String::from({code})");
                            "String"
                        }
                        super::constants::Value::Integer(_, width) => width.host(),
                        _ => value.ty(),
                    };
                    let result = if optional {
                        code = format!("Some({code})");
                        format!("Option<{result}>")
                    } else {
                        result.to_owned()
                    };
                    let helper = format!("__rv_default_{}_{name}_{}", name.len(), fields.len());
                    defaults.push_str(&format!("fn {helper}() -> {result} {{ {code} }}\n"));
                    fallback = helper;
                }
                if optional {
                    actual = graph.term("option", [actual]);
                }
                graph.expect(start, expected, actual);
            }
            let old = migration.map(|m| m.aliases.as_slice()).unwrap_or_default();
            let (key, declaration, parameter, spellings, pairs) = syntax::record_slot(
                &field, &ty, rules.private.contains(&field), format.is_some(), format == Some("csv"), old,
            )?;
            if format.is_some() {
                encoded.push((field.clone(), sparse && optional));
                decoded.push((field.clone(), spellings, fallback.clone()));
            }
            if format == Some("csv") {
                cells.insert(ty.clone());
                aliases.extend(pairs);
                columns.push((field, ty.clone(), fallback));
            }
            if abi.is_some() {
                layout_fields.push((key.clone(), ty));
            }
            args.push(parameter);
            fields.push(declaration);
            init.push(key);
            if !self.at(",") {
                break;
            }
            self.discard()?;
        }
        self.expect(")")?;
        self.expect(";")?;
        let layout = abi.is_some();
        if let Some(abi) = abi {
            abi.record(&name, layout_fields)?;
        }
        let writer = if format.is_some() {
            #[cfg(rv_scanner)]
            {
                super::scanner::rv_render_record_writer(
                    name.clone(), declaration.clone(), applied.clone(),
                    super::scanner::RvList::new(parameters.names.clone()),
                    super::scanner::RvList::new(parameters.bounds.clone()),
                    super::scanner::RvList::new(encoded),
                )
            }
            #[cfg(not(rv_scanner))]
            { parameters.record_writer(&name, &encoded) }
        } else {
            String::new()
        };
        let reader = if format.is_some() {
            #[cfg(rv_scanner)]
            {
                super::scanner::render_record_reader(
                    name.clone(), applied.clone(), parameters.names, parameters.bounds, decoded, rules.strict,
                )
            }
            #[cfg(not(rv_scanner))]
            { parameters.record_reader(&name, &decoded, rules.strict) }
        } else {
            String::new()
        };
        #[cfg(rv_scanner)]
        let attrs = super::scanner::rv_record_attributes(layout, data.traits());
        #[cfg(not(rv_scanner))]
        let attrs = {
            let prefix = if layout { "#[repr(C)] " } else { "" };
            format!("{prefix}#[derive({})] ", data.traits())
        };
        self.declarations.record(&name, names)?;
        syntax::record_finish(&name, &init,
            self.declarations.constructor_fields(&format!("rv_{name}")), format == Some("csv"))?;
        // Typed CSV keeps a schema even if there are no records to
        // serialize. Use the declared order and resolve aliases via Cell.
        let schema = if format == Some("csv") {
            #[cfg(rv_scanner)]
            {
                super::scanner::render_csv_schema(
                    name.clone(), declaration.clone(), applied.clone(), columns,
                    cells.into_iter().collect(), aliases, rules.strict,
                )
            }
            #[cfg(not(rv_scanner))]
            {
                let bounds = cells.into_iter().map(|ty| format!("{ty}: rustv_modules::csv::Cell"))
                    .collect::<Vec<_>>().join(",");
                let writes = columns.iter().map(|(name, _, _)| {
                    format!("rustv_modules::csv::Cell::encode(&self.p_{name})")
                }).collect::<Vec<_>>().join(",");
                let reads = columns.iter().map(|(name, _, fallback)| {
                    if fallback.is_empty() {
                        format!("p_{name}: row.read()?")
                    } else {
                        format!("p_{name}: row.read_or({fallback})?")
                    }
                }).collect::<Vec<_>>().join(",");
                let columns = columns.into_iter().map(|(field, ty, fallback)| {
                    let defaulted = !fallback.is_empty();
                    format!("rustv_modules::csv::column::<{ty}>({field:?},{defaulted})")
                }).collect::<Vec<_>>().join(",");
                let mut input = String::new();
                if !aliases.is_empty() {
                    input.push_str(&format!(" const ALIASES: &'static [(&'static str,&'static str)] = &[{}];", aliases.join(",")));
                }
                if rules.strict { input.push_str(" const STRICT: bool = true;"); }
                format!("impl{declaration} rustv_modules::csv::Record for rv_{name}{applied} where {bounds} {{ \
                    const COLUMNS: &'static [rustv_modules::csv::Column] = &[{columns}];{input} \
                    fn csv_fields(&self) -> rustv_modules::csv::Encoded {{ vec![{writes}] }} \
                    fn csv_record(mut row: rustv_modules::csv::Decoded) -> std::result::Result<Self,String> {{ Ok(Self {{ {reads} }}) }} }}\n")
            }
        } else {
            String::new()
        };
        #[cfg(rv_scanner)]
        let record = super::scanner::render_record(
            name,
            attrs,
            self.synchronous,
            !rules.private.is_empty(),
            declaration,
            applied,
            fields,
            args,
            init,
        );
        #[cfg(not(rv_scanner))]
        let prefix = if self.synchronous { "" } else { "async " };
        #[cfg(not(rv_scanner))]
        let visibility = if rules.private.is_empty() { "pub" } else { "pub(crate)" };
        #[cfg(not(rv_scanner))]
        let record = format!("{attrs}pub struct rv_{name}{declaration} {{ {} }}\n {visibility} {prefix}fn rv_{name}{declaration}({}) -> rv_{name}{applied} {{ rv_{name} {{ {} }} }}\n",
            fields.join(","), args.join(","), init.join(","));
        Ok(record + &writer + &reader + &schema + &defaults)
    }

    fn enumeration(&mut self, data: DataProperties) -> Result<String> {
        self.expect("enum")?;
        let name = self.name()?;
        self.exports.push(format!("rv_{name}"));
        let parameters = self.type_header(Some(&name))?;
        self.declarations.type_parameters(&name, parameters.names.len());
        let declaration = parameters.declaration();
        self.expect("{")?;
        self.enum_body(name, declaration, data)
    }

    #[cfg(rv_scanner)]
    fn enum_body(&mut self, name: String, declaration: String, data: DataProperties) -> Result<String> {
        use syntax::{rv_VariantLayout as Layout, rv_VariantRead as Read};
        let words = self.words.all.clone();
        let (body, shapes) = syntax::rv_enum_declaration(
            name.clone(), declaration, data.traits(), self.words.pos as u64,
            |i| words.get(i as usize).cloned().unwrap_or_default(),
            |step| {
                let value = match step {
                    Read::v_Name => self.name()?,
                    Read::v_Field => self.data_field(&data)?,
                    Read::v_Expect(word) => { self.expect(&word)?; String::new() }
                };
                Ok((self.words.pos as u64, value))
            },
        )?;
        let layouts = shapes.into_vec().into_iter().map(|(label, shape)| {
            let fields = match shape {
                Layout::v_Unit => Fields::Unit,
                Layout::v_Positional(n) => Fields::Positional(n as usize),
                Layout::v_Named(names) => Fields::Named(names.into_vec().into_iter().collect()),
            };
            (label, fields)
        }).collect();
        self.declarations.enumeration(&name, layouts)?;
        Ok(body)
    }

    #[cfg(not(rv_scanner))]
    fn enum_body(&mut self, name: String, declaration: String, data: DataProperties) -> Result<String> {
        let mut variants = Vec::new();
        let mut layouts = BTreeMap::new();
        while !self.at("}") {
            let label = self.name()?;
            if layouts.contains_key(&label) {
                return Err(format!("duplicate variant {name}::{label}"));
            }
            let mut fields = Vec::new();
            let mut shape = None;
            let mut layout = Fields::Unit;
            if self.at("(") || self.at("{") {
                let named = self.at("{");
                let close = if named { "}" } else { ")" };
                self.discard()?;
                shape = Some(named);
                let mut names = BTreeSet::new();
                while !self.at(close) {
                    let ty = self.data_field(&data)?;
                    let field = if named {
                        let field = self.name()?;
                        if !names.insert(field.clone()) {
                            return Err(format!("duplicate field {field} in {name}::{label}"));
                        }
                        field
                    } else {
                        String::new()
                    };
                    fields.push((field, ty));
                    if !self.at(",") {
                        break;
                    }
                    self.discard()?;
                }
                self.expect(close)?;
                layout = if named { Fields::Named(names) } else { Fields::Positional(fields.len()) };
            }
            let variant = {
                let mut variant = format!("v_{label}");
                if let Some(named) = shape {
                    let fields = fields.into_iter().map(|(field, ty)| {
                        if named { format!("p_{field}: {ty}") } else { ty }
                    }).collect::<Vec<_>>().join(", ");
                    if named {
                        variant.push_str(&format!(" {{ {fields} }}"));
                    } else {
                        variant.push_str(&format!("({fields})"));
                    }
                }
                variant
            };
            layouts.insert(label, layout);
            variants.push(variant);
            if !self.at(",") {
                break;
            }
            self.discard()?;
        }
        self.expect("}")?;
        self.declarations.enumeration(&name, layouts)?;
        Ok(format!(
            "#[derive({})] pub enum rv_{name}{declaration} {{ {} }}\n",
            data.traits(), variants.join(", ")
        ))
    }

    fn path_separator(&mut self) -> Result<()> {
        self.expect(":")?;
        self.expect(":")
    }

    #[cfg(rv_scanner)]
    fn named_entries(&mut self, scope: &Scope, target: &str, pos: usize, variant: bool,
                     signature: &super::semantic_types::Interface) -> Result<String> {
        use syntax::rv_NamedRead as Read;
        self.expect("{")?;
        let words = self.words.all.clone();
        let (body, names, rest) = syntax::rv_named_fields(
            variant, self.words.pos as u64,
            |i| words.get(i as usize).cloned().unwrap_or_default(),
            |step| {
                let value = match step {
                    Read::v_Name => self.name()?,
                    Read::v_Skip => { self.discard()?; String::new() }
                    Read::v_Expression => self.expression(scope, 0)?,
                    Read::v_Short(name, at) => {
                        if scope.bindings.contains_key(&name) {
                            scope.record(&name, at as usize);
                            format!("Clone::clone(&{})", scope.place(&name))
                        } else if let Some(value) = self.declarations.constants.get(&name) {
                            let graph = &mut self.declarations.typing.graph;
                            let ty = graph.atom(&value.ty());
                            graph.remember(at as usize, self.words.pos, ty);
                            value.reference(&name)
                        } else {
                            return Err(self.unknown_value(scope, &name));
                        }
                    }
                    Read::v_Expect(label, at) => {
                        let expected = if label.is_empty() {
                            Some(signature.output)
                        } else {
                            self.declarations.constructor_fields(target)
                                .and_then(|labels| labels.iter().position(|s| s == &label))
                                .and_then(|index| signature.inputs.get(index).copied())
                        };
                        if let Some(id) = expected { self.expect_expression(scope, at as usize, id); }
                        String::new()
                    }
                };
                Ok((self.words.pos as u64, value))
            },
        )?;
        self.expect("}")?;
        let fields = names.into_vec().into_iter().map(|(key, at)| (key, at as usize)).collect();
        self.declarations.value(pos, target, Fields::Named(fields), rest);
        Ok(body)
    }

    #[cfg(not(rv_scanner))]
    fn named_entries(&mut self, scope: &Scope, target: &str, pos: usize, variant: bool,
                     signature: &super::semantic_types::Interface) -> Result<String> {
        self.expect("{")?;
        let mut fields = Vec::new();
        let mut seen = BTreeMap::new();
        let mut rest = false;
        while !self.at("}") {
            if self.at("..") {
                self.discard()?;
                if variant {
                    return Err("only records support a base value".into());
                }
                rest = true;
                let start = self.words.pos;
                fields.push(format!("..({})", self.expression(scope, 0)?));
                self.expect_expression(scope, start, signature.output);
                if !self.at("}") {
                    return Err("the base value must be last in a record".into());
                }
                break;
            }
            let name = self.name()?;
            if seen.insert(name.clone(), self.words.pos - 1).is_some() {
                return Err(format!("duplicate field {name}"));
            }
            let mut start = self.words.pos - 1;
            let value = if self.at(":") {
                self.discard()?;
                start = self.words.pos;
                self.expression(scope, 0)?
            } else if scope.bindings.contains_key(&name) {
                scope.record(&name, start);
                format!("Clone::clone(&{})", scope.place(&name))
            } else if let Some(value) = self.declarations.constants.get(&name) {
                let graph = &mut self.declarations.typing.graph;
                let ty = graph.atom(&value.ty());
                graph.remember(start, self.words.pos, ty);
                value.reference(&name)
            } else {
                return Err(self.unknown_value(scope, &name));
            };
            let label = format!("p_{name}");
            if let Some(&expected) = self.declarations.constructor_fields(target)
                .and_then(|labels| labels.iter().position(|s| s == &label))
                .and_then(|index| signature.inputs.get(index))
            {
                self.expect_expression(scope, start, expected);
            }
            fields.push(format!("{label}: {value}"));
            if !self.at(",") {
                break;
            }
            self.discard()?;
        }
        self.expect("}")?;
        self.declarations.value(pos, target, Fields::Named(seen), rest);
        Ok(format!("{{ {} }}", fields.join(", ")))
    }

    fn starts_library_type(&self, module: &str) -> bool {
        self.at(".") && self.words.as_slice().get(2).is_some_and(|t| t == ":") && self.library_module(module)
    }

    fn library_module(&self, module: &str) -> bool {
        let module = self.aliases.get(module).map_or(module, String::as_str);
        module == "lantern" || self.standard.contains(module)
    }

    #[cfg(rv_scanner)]
    fn construct_named_type(&mut self, target: String, scope: &Scope, pos: usize,
                            types: &str, slots: &[super::inference::Id]) -> Result<String> {
        use syntax::rv_ConstructorAction as Action;
        self.path_separator()?;
        let variant = !self.at("{");
        if self.declarations.complete_types {
            self.declarations.typing.constructor_owner(pos, &target, variant);
        }
        let member = if variant { Some(self.name()?) } else { None };
        syntax::rv_construct_value(target, types.into(), member, self.at("("), self.at(":"), |action| {
            let (target, variant, unit) = match action {
                Action::v_Arguments(target, path) => {
                    return Ok(self.call_arguments(&target, scope, pos, slots)?.render(&path));
                }
                Action::v_Finish(target, variant, unit) => (target, variant, unit),
            };
            let signature = if self.declarations.constructor_fields(&target).is_some() {
                self.declarations.typing.instantiate(&target, Some(pos), slots)
            } else {
                super::semantic_types::Interface::default()
            };
            let fields = if unit {
                self.declarations.value(pos, &target, Fields::Unit, false);
                String::new()
            } else {
                if variant { self.path_separator()?; }
                self.declarations.typing.graph.constructor(pos, signature.output);
                self.named_entries(scope, &target, pos, variant, &signature)?
            };
            self.declarations.typing.graph.remember(pos, self.words.pos, signature.output);
            Ok(fields)
        })
    }

    #[cfg(not(rv_scanner))]
    fn construct_named_type(&mut self, mut target: String, scope: &Scope, pos: usize,
                            types: &str, slots: &[super::inference::Id]) -> Result<String> {
        self.path_separator()?;
        let mut path = format!("{target}{types}");
        // A qualified record's generated module path also contains ::.
        // Only a variant has a name between the type and its payload.
        let variant = !self.at("{");
        if self.declarations.complete_types {
            self.declarations.typing.constructor_owner(pos, &target, variant);
        }
        if variant {
            let suffix = format!("::v_{}", self.name()?);
            target.push_str(&suffix);
            path.push_str(&suffix);
            if self.at("(") {
                return Ok(self.call_arguments(&target, scope, pos, slots)?.render(&path));
            }
        }
        let signature = if self.declarations.constructor_fields(&target).is_some() {
            self.declarations.typing.instantiate(&target, Some(pos), slots)
        } else {
            super::semantic_types::Interface::default()
        };
        let code = if variant && !self.at(":") {
            self.declarations.value(pos, &target, Fields::Unit, false);
            path
        } else {
            if variant { self.path_separator()?; }
            self.declarations.typing.graph.constructor(pos, signature.output);
            let fields = self.named_entries(scope, &target, pos, variant, &signature)?;
            format!("({path} {fields})")
        };
        self.declarations.typing.graph.remember(pos, self.words.pos, signature.output);
        Ok(code)
    }

    // The synchronous host may expose native enums. Preserve their actual
    // type and variant names, including when they appear in match arms.
    fn imported_variant(&mut self, module: &str) -> Result<String> {
        self.expect(".")?;
        let ty = self.name()?;
        self.path_separator()?;
        let variant = self.name()?;
        let module = self.aliases.get(module).map_or(module, String::as_str);
        #[cfg(rv_scanner)]
        { syntax::rv_imported_variant(module.to_owned(), ty, variant, self.at("(")) }
        #[cfg(not(rv_scanner))]
        {
            if self.at("(") {
                return Err("imported variants cannot take arguments".into());
            }
            Ok(format!("rustv_modules::{module}::{ty}::{variant}"))
        }
    }

    #[cfg(rv_scanner)]
    fn starts_imported_variant(&self, module: &str) -> bool {
        syntax::rv_native_variant(
            self.synchronous, self.at("."), self.words.as_slice().get(2).is_some_and(|t| t == ":"),
            || self.aliases.get(module).cloned().unwrap_or_else(|| module.to_owned()),
            |name| self.standard.contains(&name),
        )
    }

    #[cfg(not(rv_scanner))]
    fn starts_imported_variant(&self, module: &str) -> bool {
        if !self.synchronous || !self.at(".") || self.words.as_slice().get(2).is_none_or(|t| t != ":") {
            return false;
        }
        let module = self.aliases.get(module).map_or(module, String::as_str);
        matches!(module, "host" | "engine") && self.standard.contains(module)
    }

    fn call(&mut self, target: &str, scope: &Scope) -> Result<String> {
        Ok(self.call_arguments(target, scope, self.words.pos - 1, &[])?.render(target))
    }

    // Each slot specifies whether the callee may advance captured state.
    // Reborrow a stateful parameter for one call so the owner can reuse it.
    #[cfg(rv_scanner)]
    fn callback_argument(
        &mut self, scope: &Scope, arity: usize, inline: bool, writable: bool, forward: bool,
    ) -> Result<String> {
        let token = self.words.as_slice().first().cloned().unwrap_or_default();
        if syntax::rv_callback_literal(token, inline)? {
            return self.closure(scope, ClosureMode::Borrowed { arity, writable, wait: false });
        }
        let pos = self.words.pos;
        let name = self.name()?;
        let binding = scope.bindings.get(&name);
        let parameter = match binding {
            Some(Binding::v_Callback(arity, writable)) => {
                scope.record(&name, pos);
                Some((*arity, *writable))
            }
            _ => None,
        };
        if let Some((code, share)) = syntax::rv_callback_binding(
            name.clone(), matches!(binding, Some(Binding::v_FrozenCallback)), parameter,
            arity as u64, writable, self.synchronous, forward, scope.action, scope.callback_refs,
            || self.move_callback(scope, pos, &name),
        )? {
            if share { self.shared_callbacks.insert(name); }
            return Ok(code);
        }
        let target = self.qualified(name)?;
        self.runtime_use(&target)?;
        let (types, slots) = if self.has_type_arguments() {
            self.path_separator()?;
            self.expect("<")?;
            let (types, slots) = self.call_instantiation(&target)?;
            self.check_function_types(pos, &target, types.len())?;
            (Some(syntax::RvList::new(types)), slots)
        } else {
            (None, Vec::new())
        };
        self.declarations.typing.function_reference(&target, pos, self.words.pos, &slots);
        self.declarations.callback(pos, &target, arity);
        let layout = syntax::reference_slots(&self.declarations.reference_slots(&target));
        Ok(syntax::rv_callback_reference(
            target, types, arity as u64, layout, self.synchronous, || self.error_site(pos),
        ))
    }

    #[cfg(not(rv_scanner))]
    fn callback_argument(
        &mut self, scope: &Scope, arity: usize, inline: bool, writable: bool, forward: bool,
    ) -> Result<String> {
        if !self.at("|") && !self.at("||") {
            let pos = self.words.pos;
            let name = self.name()?;
            if matches!(scope.bindings.get(&name), Some(Binding::v_FrozenCallback)) {
                return Err(format!("cannot use mutable callback {name} inside a read-only callback"));
            }
            if let Some(Binding::v_Callback(count, stateful)) = scope.bindings.get(&name) {
                scope.record(&name, pos);
                if *count != arity as u64 {
                    return Err(format!(
                        "callback {name} expects {} but this operation supplies {arity}",
                        super::declarations::arguments(*count as usize)
                    ));
                }
                if self.synchronous && forward && (!*stateful || writable) {
                    let args = vec!["_"; arity].join(",");
                    return Ok(if *stateful {
                        format!("&mut p_{name} as &mut dyn FnMut({args}) -> _")
                    } else {
                        format!("&p_{name} as &dyn Fn({args}) -> _")
                    });
                }
                if *stateful {
                    if !writable {
                        return Err(format!("mutable callback {name} requires a mut fn parameter"));
                    }
                    if self.synchronous { return Ok(format!("&mut p_{name}")); }
                    if forward { return Ok(scope.reborrow(&name)); }
                    return Ok(function_values::native_callback(&name, arity));
                }
                if !self.synchronous {
                    // Some runtime calls take Fn(...) -> Future. A borrowed AsyncFn
                    // alone doesn't implement that trait. Return its future from a
                    // closure so the same callback also works with those calls.
                    let args = (0..arity).map(|i| format!("arg{i}")).collect::<Vec<_>>().join(",");
                    if forward {
                        if self.move_callback(scope, pos, &name) {
                            return Ok(format!("p_{name}"));
                        }
                        if !scope.callback_refs { self.shared_callbacks.insert(name.clone()); }
                        return Ok(format!("{{ let relay = std::sync::Arc::clone(&p_{name}); async move |{args}| relay({args}).await }}"));
                    }
                    return Ok(format!("|{args}| p_{name}({args})"));
                }
                return Ok(format!("&p_{name}"));
            }
            let callback = self.qualified(name)?;
            self.runtime_use(&callback)?;
            let (suffix, slots) = if self.has_type_arguments() {
                self.path_separator()?;
                self.expect("<")?;
                let (types, slots) = self.call_instantiation(&callback)?;
                self.check_function_types(pos, &callback, types.len())?;
                (format!("::<{}>", types.join(",")), slots)
            } else {
                (String::new(), Vec::new())
            };
            self.declarations.typing.function_reference(&callback, pos, self.words.pos, &slots);
            self.declarations.callback(pos, &callback, arity);
            if syntax::rv_error_target(callback.clone()) {
                let index = self.error_site(pos);
                return Ok(syntax::rv_error_reference(index, arity as u64, self.synchronous));
            }
            return Ok(self.direct_reference(callback, &suffix, arity));
        }
        if !inline {
            return Err("this call requires a named callback".into());
        }
        self.closure(scope, ClosureMode::Borrowed { arity, writable, wait: false })
    }

    fn closure(&mut self, scope: &Scope, mode: ClosureMode) -> Result<String> {
        let first = self.words.pos;
        let (expected, writable) = match mode {
            ClosureMode::Stored => (None, false),
            ClosureMode::Borrowed { arity, writable, .. } => (Some(arity), writable),
            ClosureMode::Action { arity, .. } => (Some(arity), true),
            ClosureMode::Job(arity) => (Some(arity), false),
        };
        #[cfg(rv_scanner)]
        let layout = syntax::rv_closure_layout(function_values::closure_style(mode), self.synchronous);
        #[cfg(rv_scanner)]
        let (stored, send, tupled) = (layout.p_stored, layout.p_send, layout.p_tupled);
        #[cfg(not(rv_scanner))]
        let (stored, send, tupled) = {
            let stored = matches!(mode, ClosureMode::Stored | ClosureMode::Job(_));
            (stored, !self.synchronous && stored,
             !self.synchronous && matches!(mode, ClosureMode::Stored | ClosureMode::Action { .. }))
        };
        let mut inner = scope.callable_scope();
        inner.stored_body |= stored;
        let uses = inner.begin_capture(mode, writable);
        let mut params = Vec::new();
        let mut parts = Vec::new();
        let mut setup = String::new();
        #[cfg(rv_scanner)]
        let result = {
            use syntax::rv_ClosureRead::*;
            let mut output = None;
            let end = syntax::rv_closure_header(
                syntax::shared_tokens(self.words.all.clone()), first as u64, expected.map(|n| n as u64),
                |at, step| {
                    self.words.pos = at as usize;
                    match step {
                        v_Pattern(index) => {
                            let ty = self.declarations.typing.graph.fresh();
                            let pattern = self.callback_pattern(&mut inner, index as usize, &mut setup, ty)
                                .map_err(|e| (self.words.pos as u64, e))?;
                            params.push(pattern);
                            parts.push(ty);
                        }
                        v_Input | v_Output => {
                            let value = self.read_type(true).map_err(|e| (self.words.pos as u64, e))?;
                            let declared = self.declarations.annotation(&self.words.all[at as usize..self.words.pos]);
                            if matches!(step, v_Output) {
                                output = Some(value);
                                inner.return_type = declared;
                            } else {
                                self.declarations.typing.graph.expect(at as usize, declared, *parts.last().unwrap());
                            }
                        }
                    }
                    Ok(self.words.pos as u64)
                },
            ).map_err(|(at, error)| { self.words.pos = at as usize; error })?;
            self.words.pos = end as usize;
            if output.is_none() { inner.return_type = self.declarations.typing.graph.fresh(); }
            output
        };
        #[cfg(not(rv_scanner))]
        let result = {
            if self.take()? == "|" {
                while !self.at("|") {
                    let ty = self.declarations.typing.graph.fresh();
                    params.push(self.callback_pattern(&mut inner, params.len(), &mut setup, ty)?);
                    if self.at(":") {
                        self.discard()?;
                        let at = self.words.pos;
                        self.read_type(true)?;
                        let declared = self.declarations.annotation(&self.words.all[at..self.words.pos]);
                        self.declarations.typing.graph.expect(at, declared, ty);
                    }
                    parts.push(ty);
                    if !self.at(",") { break; }
                    self.discard()?;
                }
                self.expect("|")?;
            }
            if let Some(arity) = expected {
                if params.len() != arity {
                    let noun = if arity == 1 { "argument" } else { "arguments" };
                    return Err(format!("inline callback must take {arity} {noun}, got {}", params.len()));
                }
            }
            // A leading minus can also start an expression such as |n| -n.
            if self.at("-") && self.words.as_slice().get(1).is_some_and(|word| word == ">") {
                self.discard()?;
                self.expect(">")?;
                let start = self.words.pos;
                let result = self.read_type(true)?;
                inner.return_type = self.declarations.annotation(&self.words.all[start..self.words.pos]);
                if !self.at("{") {
                    return Err("inline callback with a return type needs a block".into());
                }
                Some(result)
            } else {
                inner.return_type = self.declarations.typing.graph.fresh();
                None
            }
        };
        // A stored asynchronous closure moves its parameters into a Send
        // future even when there are no captures from its enclosing scope.
        if send {
            for &ty in &parts {
                self.declarations.typing.graph.bound(first, ty, "send", None);
            }
        }
        parts.push(inner.return_type);
        let id = self.declarations.typing.graph.closure(first, parts);
        let body_start = self.words.pos;
        self.flow.push(FlowOp::v_Closure);
        let mut forward = false;
        let block = self.at("{");
        let body = if block {
            self.callable_body(inner, result.as_deref())?
        } else {
            self.probe(&mut setup);
            let mut value = self.expression(&inner, 0)?;
            self.expect_expression(&inner, body_start, inner.return_type);
            if matches!(mode, ClosureMode::Borrowed { writable: false, wait: true, .. })
                && self.wait_call == Some((body_start, self.words.pos))
                && setup.is_empty() && value.ends_with(".await")
            {
                value.truncate(value.len() - ".await".len());
                forward = true;
            }
            value
        };
        self.flow.close();
        self.declarations.typing.graph.remember(first, self.words.pos, id);
        #[cfg(rv_scanner)]
        let body = syntax::rv_closure_body(setup, body, block);
        #[cfg(not(rv_scanner))]
        let body = {
            let body = if block { body } else { format!("{{ {body} }}") };
            if setup.is_empty() { body } else { format!("{{ {setup}{body} }}") }
        };
        let args = self.closure_inputs.register(id, params, tupled, self.synchronous);
        self.finish_closure(scope, uses, mode, args, result, body, forward)
    }

    fn call_arguments(&mut self, target: &str, scope: &Scope, first: usize, types: &[super::inference::Id]) -> Result<Arguments> {
        let signature = if let Some(name) = target.strip_prefix("p_") {
            let ty = scope.bindings.ty(name).copied().unwrap_or_default();
            self.declarations.typing.callable(first, ty)
        } else {
            self.declarations.typing.instantiate(target, Some(self.words.pos - 1), types)
        };
        self.arguments_for(target, scope, first, signature)
    }

    // A function reference may execute far from its original name. Keep
    // the same target checks and runtime requirements as a direct call.
    fn runtime_use(&mut self, target: &str) -> Result<(syntax::rv_RuntimeFamily, Option<(u64, u64, String)>)> {
        use syntax::rv_RuntimeFamily::*;
        let (family, lantern) = syntax::rv_runtime_call(target.to_owned());
        self.game_loop |= matches!(family, v_Game);
        self.canvas |= matches!(family, v_Frame);
        if self.synchronous {
            if let Some(message) = syntax::rv_runtime_issue(target.to_owned(), lantern.is_some(), |name| {
                self.target.and_then(|t| t.check("call", &name))
            }) {
                return Err(message);
            }
        }
        Ok((family, lantern))
    }

    fn arguments_for(
        &mut self, target: &str, scope: &Scope, first: usize, signature: super::semantic_types::Interface,
    ) -> Result<Arguments> {
        self.read_arguments(target, scope, first, signature, ArgumentContext::Ordinary)
    }

    fn read_arguments(
        &mut self, target: &str, scope: &Scope, first: usize, signature: super::semantic_types::Interface,
        context: ArgumentContext<'_>,
    ) -> Result<Arguments> {
        let pos = self.words.pos - 1;
        use syntax::rv_RuntimeFamily::*;
        let (family, lantern) = self.runtime_use(target)?;
        let wait = matches!(family, v_Task) && !self.synchronous && syntax::rv_wait_callback(target.to_owned());
        let operations::Resolution { operation: standard, direct } = operations::lookup(target)?;
        if matches!(family, v_Job) {
            self.declarations.typing.graph.bound(pos, signature.output, "send", signature.definition);
        }
        self.expect("(")?;
        let mut args = Vec::new();
        let mut order = Order::default();
        let mut call = match context {
            ArgumentContext::Method(method) => method.start(&mut self.declarations.typing.graph),
            _ => Call::new(pos, Value { token: first, ty: signature.output }),
        };
        call.library_direct = direct;
        if signature.output != 0 && self.declarations.constructor_fields(target).is_some() {
            self.declarations.typing.graph.constructor(first, signature.output);
        }
        let mut read = |parser: &mut Self, part: syntax::rv_ArgumentItem| -> Result<u64> {
            use syntax::rv_ArgumentItem::*;
            let position = match part {
                v_Label(index, name) => return order.parameter(parser, target, index as usize, name).map(|n| n as u64),
                v_Value(slot) => slot as usize,
            };
            let declared = parser.declarations.callback_slot(target, position);
            let arity = syntax::rv_parameter_callback(
                family, position as u64, declared.map(|slot| slot.arity as u64),
                lantern.as_ref().map(|(count, n, _)| (*count, *n)), standard.is_some(),
                || standard.as_ref()?.callbacks.iter()
                    .find_map(|&(index, arity)| (index == position).then_some(arity as u64)),
            ).map(|n| n as usize);
            let start = parser.words.pos;
            let expected = match context {
                ArgumentContext::Method(method) => method.input(&mut parser.declarations.typing.graph, start, position),
                _ => parser.declarations.typing.input(&signature, start, position),
            };
            if let Some(arity) = arity {
                use syntax::rv_CallbackRoute as Route;
                let name = parser.words.as_slice().first().map(String::as_str).unwrap_or("");
                let plan = match syntax::rv_callback_plan(
                    family, declared.map(|slot| slot.writable), standard.is_some(), lantern.is_some(), parser.synchronous,
                    function_values::callable_source(scope, name), matches!(name, "|" | "||"),
                    || parser.stored_argument(scope),
                ) {
                    Ok(plan) => plan,
                    Err(message) => { parser.discard()?; return Err(message); }
                };
                let relay = scope.callback_refs && matches!(context, ArgumentContext::Ordinary)
                    && parser.declarations.callback_body(target);
                if !plan.p_stored { order.inline_callback(position); }
                let callback = match plan.p_route {
                    Route::v_Action => parser.action_argument(scope, arity, plan.p_stored)?,
                    Route::v_Stored => parser.forward_value(scope, arity)?,
                    Route::v_Job => parser.closure(scope, ClosureMode::Job(arity))?,
                    Route::v_Named(true, _) if wait && name == "|" && !plan.p_writable => {
                        parser.closure(scope, ClosureMode::Borrowed { arity, writable: false, wait: true })?
                    }
                    Route::v_Named(inline, forward) => {
                        parser.callback_argument(scope, arity, inline, plan.p_writable, forward)?
                    }
                };
                if declared.is_some() {
                    if let Some(trace) = &mut parser.trace {
                        trace.record(start..parser.words.pos, &callback);
                    }
                }
                if !parser.at(")") && !parser.at(",") {
                    syntax::rv_callback_boundary(family, declared.is_some(), || {
                        standard.as_ref().map(|op| format!("{}.{}", op.module, op.name))
                    })?;
                }
                args.push(if relay {
                    syntax::rv_relay_callback(callback, parser.words.all[start].clone(), plan.p_borrowed, plan.p_writable)
                } else { callback });
            } else {
                args.push(parser.expression(scope, 0)?);
            }
            let crosses_threads = syntax::rv_thread_argument(
                family, matches!(context, ArgumentContext::Spawn), arity.is_some(),
            );
            let ty = if expected == 0 && !crosses_threads { 0 } else { parser.expression_type(scope, start) };
            if crosses_threads {
                parser.declarations.typing.graph.bound(start, ty, "send", signature.definition);
            }
            let input = Argument { parameter: position, expected, actual: Value { token: start, ty } };
            parser.declarations.typing.graph.argument(&mut call, input, signature.definition);
            Ok(parser.words.pos as u64)
        };
        let words = self.words.all.clone();
        #[cfg(rv_scanner)]
        let words = syntax::shared_tokens(words);
        let end = syntax::rv_argument_items(words, self.words.pos as u64, |at, part| {
            self.words.pos = at as usize;
            read(self, part).map_err(|issue| (self.words.pos as u64, issue))
        }).map_err(|(at, issue)| {
            self.words.pos = at as usize;
            issue
        })?;
        self.words.pos = end as usize;
        self.declarations.typing.graph.remember(call.result.token, self.words.pos, call.result.ty);
        let callback = target.strip_prefix("p_").and_then(|name| match scope.bindings.get(name) {
            Some(Binding::v_Callback(arity, _)) => Some(*arity),
            _ => None,
        });
        syntax::rv_runtime_count(family, args.len() as u64, lantern, callback, || target.to_owned())?;
        let count = call.count;
        let arguments = order.finish(self, pos + 2, target, args, call)?;
        if let Some(op) = standard {
            syntax::rv_library_count(op.arguments as u64, count as u64, !op.callbacks.is_empty(), || {
                format!("{}.{}", op.module, op.name)
            })?;
        }
        if let Err(error) = self.declarations.typing.check_call(target, arguments.values.len()) {
            self.words.pos = pos + 1;
            return Err(error);
        }
        // A variant immediately precedes its payload, even in E::<T>::V(x).
        // A record name can be separated from the call by type arguments.
        let constructor = if target.contains("::v_") { pos } else { first };
        self.declarations.value(constructor, target, Fields::Positional(arguments.values.len()), false);
        if wait && arguments.setup.is_empty() && !arguments.omitted {
            let input = &self.words.all[pos + 2..self.words.pos - 1];
            if syntax::rv_wait_inputs(input.len() as u64, |i| input[i as usize].clone(),
                |name| scope.bindings.contains_key(&name)) {
                self.wait_call = Some((first, self.words.pos));
            }
        }
        Ok(arguments)
    }

    #[cfg(rv_scanner)]
    fn place_path(&mut self, scope: &Scope, assignment: bool) -> Result<Place> {
        let tokens = syntax::shared_tokens(self.words.all.clone());
        let (next, local) = syntax::rv_place_head(tokens.clone(), self.words.pos as u64, |name| {
            let constant = self.declarations.constants.contains_key(&name) || self.declarations.lengths.contains(&name);
            syntax::rv_assignment_access(constant, scope.bindings.get(&name).copied(), || {
                super::spelling::unknown("local", &name, scope.bindings.keys().map(String::as_str))
            })
        }).map_err(|(pos, error)| { self.words.pos = pos as usize; error })?;
        let mut ty = scope.bindings.ty(&local).copied().unwrap_or_default();
        scope.access(&local, next as usize - 1, true);
        let path = syntax::rv_place_suffix(tokens, next, scope.place(&local), assignment, |at, field| {
            self.words.pos = at as usize;
            if let Some(name) = field {
                ty = self.declarations.typing.field(at as usize, ty, &name);
                return Ok((at + 1, String::new()));
            }
            let pos = at as usize - 1;
            let expr = self.index_expression(scope).map_err(|error| (self.words.pos as u64, error))?;
            self.check_fixed_index(pos, ty, scope);
            ty = self.declarations.typing.graph.subscript(pos, ty, false);
            Ok((self.words.pos as u64, expr))
        }).map_err(|(pos, error)| { self.words.pos = pos as usize; error })?;
        self.words.pos = path.p_next as usize;
        Ok(Place { indices: path.p_setup, place: path.p_target, element: path.p_element, ty })
    }

    #[cfg(not(rv_scanner))]
    // Evaluate subscript expressions in source order before the RHS. The
    // generated mutable borrow starts only once all those values are ready.
    fn place_path(&mut self, scope: &Scope, assignment: bool) -> Result<Place> {
        let local = self.name()?;
        if self.declarations.constants.contains_key(&local) || self.declarations.lengths.contains(&local) {
            return Err(format!("cannot modify constant {local}"));
        }
        match scope.bindings.get(&local) {
            None => return Err(super::spelling::unknown("local", &local, scope.bindings.keys().map(String::as_str))),
            Some(Binding::v_Immutable | Binding::v_Lent(false) | Binding::v_Callback(..) | Binding::v_FrozenCallback) => {
                return Err(format!("cannot modify immutable binding {local}"))
            }
            Some(Binding::v_Mutable | Binding::v_LocalList(_) | Binding::v_Lent(true)) => {}
        }
        let mut ty = scope.bindings.ty(&local).copied().unwrap_or_default();
        scope.access(&local, self.words.pos - 1, true);
        let mut place = scope.place(&local);
        let mut indices = String::new();
        while self.at(".") || self.at("[") {
            if self.at(".") {
                self.discard()?;
                ty = self.append_field(&mut place, ty)?;
            } else {
                self.discard()?;
                let pos = self.words.pos - 1;
                let index = self.words.pos as u64;
                if self.at_range() {
                    return Err("cannot assign to a slice".into());
                }
                let expr = self.index_expression(scope)?;
                self.check_fixed_index(pos, ty, scope);
                ty = self.declarations.typing.graph.subscript(pos, ty, false);
                if self.at_range() {
                    return Err("cannot assign to a slice".into());
                }
                self.expect("]")?;
                let last = assignment && !self.at(".") && !self.at("[");
                let (setup, path, element) = syntax::rv_assignment_index(place, index, expr, last);
                indices.push_str(&setup);
                place = path;
                if element.is_some() { return Ok(Place { indices, place, element, ty }); }
            }
        }
        Ok(Place { indices, place, element: None, ty })
    }

    fn at_range(&self) -> bool {
        self.at("..") || self.at("..=")
    }

    fn check_fixed_index(&mut self, pos: usize, id: super::inference::Id, scope: &Scope) {
        if self.words.pos != pos + 2 || !self.at("]") { return; }
        if let Some((kind, _)) = self.declarations.typing.graph.parts(id) {
            if kind != "array" { return; }
        }
        let word = &self.words.all[pos + 1];
        let value = if word.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            integer_value(word, false).ok().map(|(n, _)| n)
        } else if !scope.bindings.contains_key(word) {
            let known = self.declarations.constants.get(word);
            #[cfg(rv_scanner)]
            {
                known.cloned().and_then(super::scanner::rv_constant_index).map(i128::from)
            }
            #[cfg(not(rv_scanner))]
            match known {
                Some(super::constants::Value::Integer(n, _)) => Some(*n),
                _ => None,
            }
        } else { None };
        if let Some(index) = value.and_then(|n| u64::try_from(n).ok()) {
            self.declarations.typing.graph.constant_index(pos + 1, id, index);
        }
    }

    fn index_expression(&mut self, scope: &Scope) -> Result<String> {
        let start = self.words.pos;
        let value = self.expression(scope, 0)?;
        let index = self.declarations.typing.graph.atom("int");
        self.expect_expression(scope, start, index);
        Ok(value)
    }

    fn subscript(&mut self, first: usize, value: &str, scope: &Scope) -> Result<String> {
        let pos = self.words.pos;
        let receiver = self.expression_type(scope, first);
        self.expect("[")?;
        let start = if self.at_range() { "0u64".into() } else { self.index_expression(scope)? };
        let slice = self.at_range();
        self.check_fixed_index(pos, receiver, scope);
        let start = self.located(pos, start);
        let (mut indexed, project) = if slice {
            let range = self.words.pos;
            let inclusive = self.take()? == "..=";
            let end = if self.at("]") { None } else { Some(self.index_expression(scope)?) };
            let end = syntax::rv_subscript_end(inclusive, end)?;
            let graph = &self.declarations.typing.graph;
            let input = if self.external.is_empty() && matches!(graph.parts(receiver), Some(("text", _))) {
                let words = &self.words.all;
                let reads = reads::Reads { scope, graph };
                reads.text_slice(&words[first..pos], &words[pos + 1..range], &words[range + 1..self.words.pos])
            } else {
                None
            };
            (syntax::rv_subscript_slice(value.to_owned(), start, end, inclusive, input), false)
        } else {
            let words = &self.words.all;
            let close = self.words.pos;
            let input = syntax::rv_IndexInput {
                p_value: value.to_owned(), p_offset: start,
                p_sequence: matches!(self.declarations.typing.graph.parts(receiver), Some(("list", _))),
                p_local: scope.local_list(&words[first]), p_external: !self.external.is_empty(),
            };
            // Ask the scope for binding information only on candidate reads.
            syntax::subscript_value(
                words.clone(), first, pos, close, input,
                || scope.comparison_operand(words, first, close + 1),
                || {
                    if !scope.pure_offset(&words[pos + 1..close]) { return None; }
                    scope.simple_place(&words[first..pos])
                },
            )
        };
        self.expect("]")?;
        let mut result = self.declarations.typing.graph.subscript(pos, receiver, slice);
        if project {
            while self.at(".") && !self.has_type_arguments()
                && self.words.as_slice().get(2).is_none_or(|word| word != "(")
            {
                self.discard()?;
                result = self.append_field(&mut indexed, result)?;
            }
            indexed = syntax::rv_finish_projection(
                indexed, self.declarations.typing.graph.is_copy_scalar(result),
            );
        }
        self.declarations.typing.graph.remember(first, self.words.pos, result);
        Ok(indexed)
    }

    fn sorted_by(
        &mut self, scope: &Scope, pos: usize, target: &str,
        types: &str, slots: &[super::inference::Id],
    ) -> Result<String> {
        let (arity, by_key) = syntax::rv_sort_callback(target.to_owned());
        let signature = self.declarations.typing.instantiate(target, Some(pos), slots);
        let [items, callback, rest @ ..] = signature.inputs.as_slice() else {
            return Err("missing sorting signature".into());
        };
        self.expect("(")?;
        let values_at = self.words.pos;
        let values = self.expression(scope, 0)?;
        self.expect_expression(scope, values_at, *items);
        self.expect(",")?;
        let callback_at = self.words.pos;
        let stored = self.stored_argument(scope);
        let arity = arity as usize;
        let key = if stored { self.forward_value(scope, arity)? }
            else { self.callback_argument(scope, arity, true, false, false)? };
        self.expect_expression(scope, callback_at, *callback);
        let limit = if by_key && self.at(",")
            && self.words.as_slice().get(1).is_none_or(|next| next != ")")
        {
            self.discard()?;
            let start = self.words.pos;
            let limit = self.expression(scope, 0)?;
            self.expect_expression(scope, start, *rest.first().ok_or("missing sort limit type")?);
            Some(limit)
        } else {
            None
        };
        self.end_arguments()?;
        self.declarations.typing.graph.remember(pos, self.words.pos, signature.output);
        Ok(syntax::rv_sort_expression(by_key, types.to_owned(), values, key, limit, stored, self.synchronous))
    }

    fn runtime_site(&mut self, pos: usize) -> Option<usize> {
        Self::register_site(&mut self.runtime_sites, &self.runtime_function, pos)
    }

    fn register_site(
        sites: &mut Option<Vec<(usize, String)>>,
        function: &str,
        pos: usize,
    ) -> Option<usize> {
        let sites = sites.as_mut()?;
        let index = sites.len();
        sites.push((pos, function.to_owned()));
        Some(index)
    }

    fn located(&mut self, pos: usize, value: String) -> String {
        let Some(i) = self.runtime_site(pos) else { return value };
        #[cfg(rv_scanner)]
        { syntax::rv_trace_expression(syntax::rv_TraceStep::v_Call, i as u64, value) }
        #[cfg(not(rv_scanner))]
        { format!("rustv_std::trace::located(&__RUSTV_SITES[{i}], {value})") }
    }

    fn framed(&mut self, pos: usize, ty: &str, body: String, scalar: bool) -> String {
        let Some(i) = self.runtime_site(pos) else { return body };
        #[cfg(rv_scanner)]
        {
            let frame = syntax::rv_TraceStep::v_Frame(ty.to_owned(), scalar);
            syntax::rv_trace_expression(frame, i as u64, body)
        }
        #[cfg(not(rv_scanner))]
        // No suspension in the lowered Rust block means one poll owns
        // the whole frame. A spurious match in a string is conservative.
        if scalar || !body.contains(".await") {
            format!("{{ let _frame = rustv_std::trace::Frame::enter(&__RUSTV_SITES[{i}]); {body} }}")
        } else {
            format!("{{ rustv_std::trace::frame(&__RUSTV_SITES[{i}], std::pin::pin!(async move {{ let __result: {ty} = {body}; __result }})).await }}")
        }
    }

    // Only test executables need assertion locations. Resolve aliases before
    // checking the target, but record the token that appeared in the file.
    fn assertion_site(&mut self, pos: usize, target: &str) -> Option<u64> {
        if let Some(sites) = &mut self.assertion_sites {
            #[cfg(rv_scanner)]
            let assertion = syntax::rv_assertion_target(target.to_owned());
            #[cfg(not(rv_scanner))]
            let assertion = matches!(target.strip_prefix("rustv_modules::test::rv_"),
                Some("expect" | "equal" | "not_equal" | "close" | "close64"));
            if assertion {
                let index = sites.len();
                sites.push(pos);
                return Some(index as u64);
            }
        }
        None
    }

    fn test_call(&mut self, pos: usize, target: &str, call: String) -> String {
        let Some(index) = self.assertion_site(pos, target) else { return call };
        #[cfg(rv_scanner)]
        { syntax::rv_assertion_expression(index, call) }
        #[cfg(not(rv_scanner))]
        { format!("__rustv_assert(__RUSTV_TEST_SITES[{index}], {call})") }
    }

    #[cfg(rv_scanner)]
    fn has_type_arguments(&self) -> bool {
        syntax::rv_explicit_type_arguments(syntax::shared_tokens(self.words.all.clone()), self.words.pos as u64)
    }

    #[cfg(not(rv_scanner))]
    fn has_type_arguments(&self) -> bool {
        let words = self.words.as_slice();
        let rest = match words {
            [dot, _, rest @ ..] if dot == "." => rest,
            _ => words,
        };
        matches!(rest, [a, b, open, ..] if a == ":" && b == ":" && open == "<")
    }

    #[cfg(rv_scanner)]
    fn call_types(&mut self) -> Result<Vec<String>> {
        let (next, result) = super::scanner::parse_type_arguments(
            self.words.all.clone(), self.words.pos, self.type_imports(),
        );
        if result.is_ok() {
            self.reference_types(self.words.pos..next)?;
        }
        self.type_result(next, result)
    }

    #[cfg(not(rv_scanner))]
    fn call_types(&mut self) -> Result<Vec<String>> {
        if self.at(">") { return Err("expected at least one type argument".into()); }
        let mut types = Vec::new();
        while !self.at(">") {
            types.push(self.read_type(true)?);
            if !self.at(",") { break; }
            self.discard()?;
        }
        self.expect(">")?;
        Ok(types)
    }

    // Keep source types alongside their lowered spelling. The signature
    // ranges skip commas inside tuples, nested generics and callbacks.
    fn instantiation(&mut self) -> Result<(Vec<String>, Vec<super::inference::Id>)> {
        let open = self.words.pos - 1;
        let types = self.call_types()?;
        let slots = super::signatures::parameters(&self.words.all, open, self.words.pos - 1)
            .into_iter()
            .map(|arg| self.declarations.annotation(&self.words.all[arg.start..arg.end]))
            .collect();
        Ok((types, slots))
    }

    #[cfg(rv_scanner)]
    fn check_function_types(&mut self, pos: usize, target: &str, n: usize) -> Result<()> {
        let local = syntax::rv_typed_arguments(target.to_owned(), n as u64, || {
            let (owner, name, count) = super::semantic_types::explicit_parameters(target)?;
            Some((owner.to_owned(), name.to_owned(), count as u64))
        })?;
        if let Some(name) = local { self.declarations.type_arguments(pos, &name, n); }
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    fn check_function_types(&mut self, pos: usize, target: &str, n: usize) -> Result<()> {
        match target {
            _ if target.starts_with("rv_") => self.declarations.type_arguments(pos, &target[3..], n),
            _ => {
                let Some((module, name, expected)) = super::semantic_types::explicit_parameters(target) else {
                    return Err("explicit types require a generic declaration, an option or result constructor, or a JSON decoder".into());
                };
                check_arity(module, name, expected, n)?;
            }
        }
        Ok(())
    }

    fn intrinsic_cast(&self, target: &str) -> bool {
        #[cfg(rv_scanner)]
        return syntax::rv_intrinsic_cast(
            target.to_owned(), || self.declarations.is_function(target),
            || self.declarations.constructor_fields(target).is_some(),
        );
        #[cfg(not(rv_scanner))]
        {
            target == "rv_bit_cast" && !self.declarations.is_function(target)
                && self.declarations.constructor_fields(target).is_none()
        }
    }

    // Keep the declaration key independent of the rendered path. Callback
    // slots, record fields and arity checks still use the unadorned name.
    #[cfg(rv_scanner)]
    fn explicit_call(&mut self, token: String, scope: &Scope) -> Result<String> {
        use syntax::{rv_TypedInput as Input, rv_TypedTarget as Target};
        let pos = self.words.pos - 1;
        let target = self.qualified(token)?;
        self.path_separator()?;
        self.expect("<")?;
        let (types, mut slots) = self.call_instantiation(&target)?;
        let count = types.len();
        let input = syntax::rv_typed_input(
            target.clone(), syntax::RvList::new(types), self.intrinsic_cast(&target),
        )?;
        let suffix = match input {
            Input::v_Cast(ty) => {
                self.expect("(")?;
                let start = self.words.pos;
                let value = self.expression(scope, 0)?;
                let source = self.expression_type(scope, start);
                self.end_arguments()?;
                let output = slots[0];
                let code = super::integers::bit_cast_expression(&ty, value)?;
                let graph = &mut self.declarations.typing.graph;
                graph.bit_cast(start, source, output);
                graph.remember(pos, self.words.pos, output);
                return Ok(code);
            }
            Input::v_Value(form, spelling) => {
                if form.p_default_error {
                    slots.push(self.declarations.typing.graph.atom("text"));
                }
                self.expect("(")?;
                let expected = form.p_input.map(|slot| slots.get(slot as usize).copied().unwrap_or_default());
                let kind = if form.p_optional { "option" } else { "result" };
                let output = self.declarations.typing.graph.term(kind, slots);
                self.declarations.typing.graph.incomplete_value(pos, output);
                let value = if let Some(expected) = expected {
                    let start = self.words.pos;
                    let value = self.expression(scope, 0)?;
                    self.expect_expression(scope, start, expected);
                    self.end_arguments()?;
                    value
                } else {
                    self.expect(")")?;
                    String::new()
                };
                self.declarations.typing.graph.remember(pos, self.words.pos, output);
                return Ok(syntax::rv_value_expression(form, spelling, value));
            }
            Input::v_Path(suffix) => suffix,
        };
        self.check_function_types(pos, &target, count)?;
        let next = self.words.as_slice().first().cloned().unwrap_or_default();
        match syntax::rv_typed_target(
            target.clone(), next, |name| self.declarations.methods.declared(&name),
            || self.declarations.is_function(&target) || operations::prelude_value(&target),
        )? {
            Target::v_Associated(owner) => {
                let ty = self.declarations.typing.graph.record(&owner, &slots);
                self.associated_call(scope, pos, &owner, format!("{target}{suffix}"), ty)
            }
            Target::v_Variant => self.construct_named_type(target, scope, pos, &suffix, &slots),
            Target::v_Stored => self.stored_reference(pos, target, &suffix, &slots),
            Target::v_Invoke => self.resolved_call(pos, target, &suffix, &slots, scope, None),
        }
    }

    #[cfg(not(rv_scanner))]
    fn explicit_call(&mut self, token: String, scope: &Scope) -> Result<String> {
        let pos = self.words.pos - 1;
        let target = self.qualified(token)?;
        self.path_separator()?;
        self.expect("<")?;
        let (mut types, mut slots) = self.call_instantiation(&target)?;
        let n = types.len();
        if self.intrinsic_cast(&target) {
            check_arity("", "bit_cast", 1, n)?;
            self.expect("(")?;
            let start = self.words.pos;
            let value = self.expression(scope, 0)?;
            let input = self.expression_type(scope, start);
            self.end_arguments()?;
            let output = slots[0];
            let code = super::integers::bit_cast_expression(&types[0], value)?;
            let graph = &mut self.declarations.typing.graph;
            graph.bit_cast(start, input, output);
            graph.remember(pos, self.words.pos, output);
            return Ok(code);
        }
        if let Some(form) = syntax::rv_value_constructor(target.clone(), n as u64) {
            check_arity("", &target[3..], 1, n)?;
            if form.p_default_error {
                types.push("String".into());
                slots.push(self.declarations.typing.graph.atom("text"));
            }
            self.expect("(")?;
            let expected = form.p_input.map(|slot| slots.get(slot as usize).copied().unwrap_or_default());
            let kind = if form.p_optional { "option" } else { "result" };
            let output = self.declarations.typing.graph.term(kind, slots);
            self.declarations.typing.graph.incomplete_value(pos, output);
            let value = if let Some(expected) = expected {
                let start = self.words.pos;
                let value = self.expression(scope, 0)?;
                self.expect_expression(scope, start, expected);
                self.end_arguments()?;
                value
            } else {
                self.expect(")")?;
                String::new()
            };
            self.declarations.typing.graph.remember(pos, self.words.pos, output);
            return Ok(syntax::rv_value_expression(form, types.join(","), value));
        }
        self.check_function_types(pos, &target, n)?;
        let suffix = format!("::<{}>", types.join(","));
        if self.at(".") {
            if let Some(owner) = target.strip_prefix("rv_").filter(|t| self.declarations.methods.declared(t)) {
                let ty = self.declarations.typing.graph.record(owner, &slots);
                return self.associated_call(scope, pos, owner, format!("{target}{suffix}"), ty);
            }
        }
        if self.at(":") {
            return self.construct_named_type(target, scope, pos, &suffix, &slots);
        }
        if !self.at("(") {
            if target.starts_with("rv_") && !self.declarations.is_function(&target)
                && !operations::prelude_value(&target)
            {
                return Err("expected a call or constructor after type arguments".into());
            }
            return self.stored_reference(pos, target, &suffix, &slots);
        }
        self.resolved_call(pos, target, &suffix, &slots, scope, None)
    }

    #[cfg(rv_scanner)]
    fn named_call(&mut self, token: String, scope: &Scope, loop_source: Option<&mut bool>) -> Result<String> {
        use syntax::rv_NamedInvocation::*;
        let pos = self.words.pos - 1;
        let source = function_values::callable_source(scope, &token);
        match syntax::rv_named_invocation(token.clone(), source, self.at("("), || {
            self.declarations.is_function(&format!("rv_{token}"))
        })? {
            v_Callback(writable) => {
                scope.record(&token, pos);
                let target = format!("p_{token}");
                let args = self.call_arguments(&target, scope, pos, &[])?;
                Ok(syntax::rv_callback_invocation(
                    target, self.synchronous, writable, args.setup, syntax::RvList::new(args.values), args.omitted,
                ))
            }
            v_Local => {
                scope.record(&token, pos);
                self.invoke_value(pos, &scope.place(&token), scope)
            }
            v_Update(op) => Mutation(op).parse(self, scope),
            v_Resolved => {
                let target = self.qualified(token)?;
                if self.intrinsic_cast(&target) {
                    return Err("specify a destination type with bit_cast::<T>(value)".into());
                }
                self.resolved_call(pos, target, "", &[], scope, loop_source)
            }
        }
    }

    #[cfg(not(rv_scanner))]
    fn named_call(&mut self, token: String, scope: &Scope, loop_source: Option<&mut bool>) -> Result<String> {
        if matches!(scope.bindings.get(&token), Some(Binding::v_FrozenCallback)) {
            return Err(format!("cannot use mutable callback {token} inside a read-only callback"));
        }
        if self.at("(") && matches!(scope.bindings.get(&token), Some(Binding::v_Callback(..))) {
            scope.record(&token, self.words.pos - 1);
            if !self.synchronous && matches!(scope.bindings.get(&token), Some(Binding::v_Callback(_, true))) {
                let args = self.call_arguments(&format!("p_{token}"), scope, self.words.pos - 1, &[])?;
                return Ok(format!("p_{token}.rv_invoke({}).await", tuple_code(args.values)));
            }
            let call = self.call(&format!("p_{token}"), scope)?;
            return Ok(if self.synchronous { call } else { format!("Box::pin({call}).await") });
        }
        if self.at("(") && scope.bindings.contains_key(&token)
            && !self.declarations.is_function(&format!("rv_{token}"))
        {
            scope.record(&token, self.words.pos - 1);
            return self.invoke_value(self.words.pos - 1, &scope.place(&token), scope);
        }
        if self.at("(") {
            if let Some(mutation) = Mutation::named(&token) {
                return mutation.parse(self, scope);
            }
        }
        let pos = self.words.pos - 1;
        let target = self.qualified(token)?;
        if self.intrinsic_cast(&target) {
            return Err("specify a destination type with bit_cast::<T>(value)".into());
        }
        self.resolved_call(pos, target, "", &[], scope, loop_source)
    }

    fn error_site(&mut self, pos: usize) -> u64 {
        let index = self.error_sites.len();
        self.error_sites.push(pos);
        index as u64
    }

    #[cfg(rv_scanner)]
    fn native_table(&mut self, kind: &str) -> Result<String> {
        let words = self.words.as_slice();
        let table = super::scanner::rv_native_table(kind.to_owned(), |i| {
            words.get(i as usize).cloned().unwrap_or_default()
        });
        self.words.pos += table.p_consumed as usize;
        if !table.p_error.is_empty() {
            return Err(table.p_error);
        }
        Ok(table.p_code)
    }

    fn resolved_call(&mut self, pos: usize, target: String, types: &str, slots: &[super::inference::Id], scope: &Scope, loop_source: Option<&mut bool>) -> Result<String> {
        use syntax::{rv_CallInputs as Inputs, rv_CallRead as Read, rv_SpecialCall as Special};
        match syntax::rv_special_call(target.clone(), || {
            self.declarations.is_function(&target) || self.declarations.constructor_fields(&target).is_some()
        }) {
            Special::v_Sort => return self.sorted_by(scope, pos, &target, types, slots),
            Special::v_Table(kind) => {
                let code = self.native_table(&kind)?;
                let graph = &mut self.declarations.typing.graph;
                let view = graph.atom("native.View");
                graph.remember(pos, self.words.pos, view);
                return Ok(code);
            }
            Special::v_Ordinary => {}
        }
        let start = self.words.pos + 1;
        let Arguments { setup, values: args, omitted, call } = self.call_arguments(&target, scope, pos, slots)?;
        if syntax::rv_error_target(target.clone()) {
            let call = syntax::rv_error_call(self.error_site(pos), args.join(","));
            return Ok(named_arguments::with_setup(setup, call));
        }
        // A record can share a helper's name. Its constructor must take
        // precedence for a variable or field just as it does for a literal.
        if let Some(fields) = self.declarations.constructor_fields(&target) {
            // The pending declaration check owns arity errors. Never zip a
            // mismatched call into a partial record or discard an argument.
            #[cfg(rv_scanner)]
            let value = syntax::rv_record_expression(
                target, types.to_owned(), syntax::RvList::new(fields.to_vec()),
                syntax::RvList::new(args), self.synchronous,
            );
            #[cfg(not(rv_scanner))]
            let value = if self.synchronous || fields.len() != args.len() {
                format!("{target}{types}({})", args.join(","))
            } else {
                let values = fields.iter().zip(args).map(|(field, value)| format!("{field}: {value}"))
                    .collect::<Vec<_>>().join(",");
                format!("({target}{types} {{ {values} }})")
            };
            return Ok(named_arguments::with_setup(setup, value));
        }
        let direct = self.declarations.direct_call(&target);
        let reads = reads::Reads { scope, graph: &self.declarations.typing.graph };
        let inputs = syntax::rv_resolved_inputs(
            target.clone(), !setup.is_empty(), !types.is_empty(), omitted, direct.is_some(),
            scope.stored_body, loop_source.is_some() && self.at("{"), self.standard.contains("iter"),
            |request| {
                let words = &self.words.all[start..self.words.pos - 1];
                match request {
                    Read::v_Json(op) => reads.json_read(&op, words, args.len()),
                    Read::v_Loop => reads.text_loop(&target, words),
                    Read::v_Value => reads.value_read(&target, words, &args),
                }
            },
        );
        let (entry, builtin) = match inputs {
            Inputs::v_Read(code, iterator) => {
                if iterator { *loop_source.unwrap() = true; }
                if let Some(trace) = &mut self.trace { trace.borrow_arguments(start, &code); }
                return Ok(code);
            }
            Inputs::v_Retry => {
                // A stored callable or forwarded action can still capture a borrow.
                let named = args.last().is_some_and(|value| self.declarations.is_function(value));
                let retry = syntax::rv_retry_expression(target, named, args.join(","));
                return Ok(named_arguments::with_setup(setup, retry));
            }
            Inputs::v_Invoke(entry, builtin, deferred) => {
                if deferred { self.deferred_calls.insert(target); }
                (entry, builtin)
            }
        };
        let relay = scope.callback_refs && self.declarations.callback_body(&entry);
        let scalar = direct == Some(true) && self.declarations.scalar_call(&entry);
        let conversion = builtin.then(|| call.conversion(&self.declarations.typing.graph, &entry)).flatten();
        let call = syntax::rv_finish_invocation(
            entry.clone(), types.to_owned(), args.join(","), relay, omitted, self.synchronous,
            scalar, direct, call.library_direct, conversion, || operations::prelude_value(&entry),
            |assertion| if assertion { self.assertion_site(pos, &entry) }
                else { self.runtime_site(pos).map(|i| i as u64) },
        );
        Ok(named_arguments::with_setup(setup, call))
    }

    fn expression_type(&mut self, scope: &Scope, start: usize) -> super::inference::Id {
        self.declarations.typing.graph.expression(&self.words.all, &scope.bindings, start, self.words.pos)
    }

    fn expect_expression(&mut self, scope: &Scope, start: usize, expected: super::inference::Id) {
        if expected != 0 {
            let found = self.expression_type(scope, start);
            self.declarations.typing.graph.expect(start, expected, found);
        }
    }

    fn expression(&mut self, scope: &Scope, minimum: u8) -> Result<String> {
        self.expression_in(scope, minimum, ExpressionSite::Value)
    }

    #[cfg(rv_scanner)]
    fn interpolated_text(&mut self, scope: &Scope) -> Result<String> {
        use syntax::rv_TextRead as Read;
        syntax::rv_interpolated_text(|step| {
            match step {
                Read::v_Word => Ok((0, 0, self.take()?)),
                Read::v_Expression => {
                    let start = self.words.pos;
                    let value = self.expression(scope, 0)?;
                    Ok((start as u64, self.expression_type(scope, start), value))
                }
                Read::v_Require(start, id, style) => {
                    self.declarations.typing.graph.field(start as usize, id, style);
                    Ok((0, 0, String::new()))
                }
            }
        }, |literal| format!("{literal:?}"))
    }

    #[cfg(not(rv_scanner))]
    fn interpolated_text(&mut self, scope: &Scope) -> Result<String> {
        let mut code = String::from("{ let mut output = String::new();");
        while !self.at("@end") {
            if self.at("@{") {
                self.discard()?;
                let start = self.words.pos;
                let field = self.expression(scope, 0)?;
                let actual = self.expression_type(scope, start);
                let requirement = if self.words.as_slice().first().is_some_and(|word| word.starts_with("@:")) {
                    let token = self.take()?;
                    super::interpolation::formatted(&mut code, field, &token[2..])
                } else {
                    super::interpolation::append_piece(&mut code, field, false);
                    super::interpolation::Field::Display
                };
                self.declarations.typing.graph.field(start, actual, requirement);
                if !self.at("@}") {
                    self.discard()?;
                    return Err("expected one expression per interpolation field".into());
                }
                self.discard()?;
            } else {
                let part = self.take()?;
                if !part.starts_with('"') {
                    return Err("expected text or an interpolation field".into());
                }
                super::interpolation::append_piece(&mut code, part, true);
            }
        }
        self.discard()?;
        code.push_str("output }");
        Ok(code)
    }

    fn expression_in(&mut self, scope: &Scope, minimum: u8, site: ExpressionSite<'_>) -> Result<String> {
        use syntax::rv_Primary::*;
        let first = self.words.pos;
        #[cfg(not(rv_scanner))]
        let (form, next) = {
            if self.at("|") || self.at("||") {
                let value = self.closure(scope, ClosureMode::Stored)?;
                return self.finish_expression(scope, first, minimum, value);
            }
            let bound = self.words.as_slice().first()
                .is_some_and(|name| matches!(name.as_str(), "map" | "list" | "set" | "array")
                    && (scope.bindings.contains_key(name) || self.declarations.constants.contains_key(name)));
            syntax::primary(self.words.all.clone(), first, bound, !self.external.is_empty(), self.synchronous)
        };
        #[cfg(rv_scanner)]
        let (form, next) = {
            let parsed = syntax::rv_parse_primary(
                syntax::shared_tokens(self.words.all.clone()), first as u64,
                || {
                    let name = &self.words.all[first];
                    scope.bindings.contains_key(name) || self.declarations.constants.contains_key(name)
                },
                !self.external.is_empty(), self.synchronous,
            );
            (parsed.p_form, parsed.p_next as usize)
        };
        self.words.pos = next;
        let lhs = match form {
            #[cfg(rv_scanner)]
            v_Closure => self.closure(scope, ClosureMode::Stored)?,
            v_Failure(message) => return Err(message),
            v_Code(value) => {
                if self.words.all[first] == "none" {
                    let graph = &mut self.declarations.typing.graph;
                    let ty = graph.wrapped_type("none", first, first, 0);
                    graph.remember(first, self.words.pos, ty);
                }
                value
            }
            v_Interpolation => {
                let value = self.interpolated_text(scope)?;
                let graph = &mut self.declarations.typing.graph;
                let text = graph.atom("text");
                graph.remember(first, self.words.pos, text);
                value
            }
            v_Wrap { p_left: left, p_right: right, p_prefix: prefix } => {
                let start = self.words.pos;
                let value = self.expression(scope, if prefix { PREFIX } else { 0 })?;
                let item = self.expression_type(scope, start);
                if prefix {
                    let graph = &mut self.declarations.typing.graph;
                    let ty = graph.prefix(first, &self.words.all[first], item);
                    graph.remember(first, self.words.pos, ty);
                } else {
                    self.end_arguments()?;
                    let graph = &mut self.declarations.typing.graph;
                    let wrapped = graph.wrapped_type(&self.words.all[first], first, start, item);
                    graph.remember(first, self.words.pos, wrapped);
                }
                format!("{left}{value}{right}")
            }
            v_Embedded { p_path: literal, p_string: text } => {
                let source = self.asset_source.as_deref()
                    .ok_or("embedded files require an application or a standard module")?;
                let value = self.assets.expression(source, &literal, text)?;
                self.end_arguments()?;
                value
            }
            v_Bytes { p_value: literal, p_hex: hex } => {
                let native = self.standard.contains("native");
                let value = syntax::rv_byte_expression(literal, hex, native)
                    .ok_or("hex byte literal requires pairs of hexadecimal digits")?;
                let graph = &mut self.declarations.typing.graph;
                let ty = graph.atom(if native { "native.View" } else { "bytes" });
                graph.remember(first, self.words.pos, ty);
                value
            }
            v_Collection(token) => self.collection(scope, &token, first, site)?,
            v_List => self.list_literal(scope)?,
            v_Group => {
                let mut items = vec![];
                #[cfg(rv_scanner)]
                let (code, tuple) = {
                    let words = syntax::shared_tokens(self.words.all.clone());
                    let (end, code, tuple) = syntax::rv_group_value(words, self.words.pos as u64, |item| {
                        // The shared reader accepts a rest only for list patterns.
                        let syntax::rv_PatternMember::v_Item(at) = item else { unreachable!() };
                        self.words.pos = at as usize;
                        let value = self.expression(scope, 0).map_err(|e| (self.words.pos as u64, e))?;
                        items.push(self.expression_type(scope, at as usize));
                        Ok((self.words.pos as u64, value))
                    }).map_err(|(at, issue)| { self.words.pos = at as usize; issue })?;
                    self.words.pos = end as usize;
                    (code, tuple)
                };
                #[cfg(not(rv_scanner))]
                let (code, tuple) = {
                    let mut tuple = false;
                    let code = self.parenthesized(|p| {
                        let start = p.words.pos;
                        let value = p.expression(scope, 0)?;
                        items.push(p.expression_type(scope, start));
                        Ok(value)
                    }, |parts| { tuple = true; tuple_code(parts) })?;
                    (code, tuple)
                };
                let graph = &mut self.declarations.typing.graph;
                let id = if tuple {
                    graph.term("tuple", items)
                } else {
                    graph.group(first, items[0]);
                    items[0]
                };
                graph.remember(first, self.words.pos, id);
                code
            }
            v_Negative(token) => format!("({})", integer_literal(&token, true)?),
            v_Number => {
                let token = &self.words.all[first];
                if super::literals::is_float(token) { token.clone() } else { integer_literal(token, false)? }
            }
            v_Match => format!("({})", self.match_body(scope)?),
            v_Loop => format!("({})", self.loop_expression(scope)?),
            v_TryBlock(kind) => self.try_block(scope, first, &kind)?,
            v_Conditional => format!("({})", self.conditional(scope, true)?.0),
            v_Name => {
                let all = self.words.all.clone();
                let direct = match site {
                    ExpressionSite::LoopSource(output) => Some(output),
                    _ => None,
                };
                self.primary_name(&all[first], scope, direct)?
            }
        };
        self.finish_expression(scope, first, minimum, lhs)
    }

    // Only the name form needs the current scope, import and callback tables.
    fn primary_name(&mut self, token: &str, scope: &Scope, loop_source: Option<&mut bool>) -> Result<String> {
        use syntax::{rv_NameAction as Action, rv_NameQuery as Query};
        let (binding, local_ty, declared) = scope.bindings.read(token);
        let start = self.words.pos - 1;
        let callback = matches!(binding, Some(Binding::v_Callback(..) | Binding::v_FrozenCallback));
        let action = syntax::name_action(self.words.all.clone(), start, binding.is_some(), callback, |query| {
            match query {
                Query::v_Receiver => scope.receivers.contains_key("Self"),
                Query::v_Method => self.declarations.methods.declared(token),
                Query::v_Standard => self.standard.contains(token),
                Query::v_Alias => self.aliases.contains_key(token),
                Query::v_ExternalAlias => self.aliases.get(token).is_some_and(|module| self.external.contains(module)),
                Query::v_External => self.external.contains(token),
                Query::v_NativeVariant => self.starts_imported_variant(token),
                Query::v_Library => self.library_module(token),
            }
        });
        Ok(match action {
            Action::v_Failure(message) => return Err(message),
            Action::v_Receiver => {
                self.associated_call(scope, start, &scope.receivers["Self"], "Self".into(),
                    local_ty)?
            }
            Action::v_Associated => self.associated_call(scope, start, token, format!("rv_{token}"), 0)?,
            Action::v_Generic => self.explicit_call(token.to_owned(), scope)?,
            Action::v_Constructor => self.construct_named_type(format!("rv_{token}"), scope, start, "", &[])?,
            Action::v_Variant => self.imported_variant(token)?,
            Action::v_LibraryConstructor => {
                let target = self.qualified(token.to_owned())?;
                self.construct_named_type(target, scope, self.words.pos - 1, "", &[])?
            }
            Action::v_Call => self.named_call(token.to_owned(), scope, loop_source)?,
            Action::v_Read(limit, extra) => {
                scope.record(token, start);
                let mut place = scope.place_with_capacity(token, extra as usize);
                let mut ty = local_ty;
                while self.words.pos < limit as usize {
                    self.discard()?;
                    ty = self.append_field(&mut place, ty)?;
                }
                if self.words.pos > start + 1 {
                    self.declarations.typing.graph.remember(start, self.words.pos, ty);
                }
                let site = syntax::rv_BindingRead {
                    p_declared: declared,
                    p_block: scope.return_block as u64,
                    p_limit: scope.return_end as u64,
                    p_transfer: scope.transfer.map(|pos| pos as u64),
                    p_finish: match binding {
                        Some(Binding::v_LocalList(finish)) => Some(finish),
                        _ => None,
                    },
                    p_scalar: self.declarations.typing.graph.is_copy_scalar(ty),
                    p_external: !self.external.is_empty() && !self.declarations.methods.enabled(),
                };
                let words = &self.words.all;
                syntax::binding_value(words.clone(), start, self.words.pos, place, site,
                    || scope.comparison_operand(words, start, self.words.pos))
            }
            Action::v_UnknownModule => return Err(self.unknown_module("value", token)),
            Action::v_Qualified => {
                let target = self.qualified(token.to_owned())?;
                self.stored_reference(start, target, "", &[])?
            }
            Action::v_Stored => {
                use syntax::{rv_StoredName as Name, rv_StoredQuery as Fact};
                let target = format!("rv_{token}");
                let resolved = syntax::rv_stored_name(
                    self.declarations.typing.records().restricted(&target), || token.to_owned(),
                    |fact| match fact {
                        Fact::v_Function => self.declarations.is_function(&target),
                        Fact::v_Length => self.declarations.lengths.contains(token),
                        Fact::v_Builtin => operations::core_function(&target),
                    },
                    || self.declarations.constants.get(token).map(|value| (value.ty().into(), value.reference(token))),
                );
                match resolved {
                    Name::v_Private(message) => {
                        self.failure_code = Some("E0451");
                        return Err(message);
                    }
                    Name::v_Value(kind, code) => {
                        let graph = &mut self.declarations.typing.graph;
                        let ty = graph.atom(&kind);
                        graph.remember(start, self.words.pos, ty);
                        code
                    }
                    Name::v_Missing => return Err(self.unknown_value(scope, token)),
                    Name::v_Routine => self.stored_reference(start, target, "", &[])?,
                }
            }
        })
    }

    fn projected_value(&mut self, first: usize, receiver: super::inference::Id, lhs: String, field: &str) -> String {
        let ty = self.declarations.typing.field(self.words.pos - 1, receiver, field);
        self.declarations.typing.graph.remember(first, self.words.pos, ty);
        format!("({lhs}).{field}")
    }

    fn propagate_value(&mut self, scope: &Scope, first: usize, value: String) -> String {
        let receiver = self.expression_type(scope, first);
        self.words.pos += 1;
        let site = self.words.pos - 1;
        syntax::rv_propagate_operand(
            value, scope.try_target.map(|(at, ty)| (at as u64, ty)), scope.return_type,
            self.declarations.typing.opaque_imports, !self.external.is_empty(),
            scope.cleanup.is_some(), self.probes.is_some(),
            |exit, local, tracked| {
                if local { self.flow.push(FlowOp::v_Propagate); }
                let graph = &mut self.declarations.typing.graph;
                let ty = graph.payload(site, receiver, exit, local);
                graph.remember(first, self.words.pos, ty);
                if !tracked { return (String::new(), String::new()); }
                let next = self.arm_probe(site, "?", 0);
                let mut failed = self.arm_probe(site, "?", 1);
                self.exit_actions(scope, ExitKind::v_Propagate, &mut failed);
                (next, failed)
            },
        )
    }

    // The type graph belongs to this parser. Leave the cursor on the
    // receiver until its type is known, even when RustV has scanned ahead.
    #[cfg(rv_scanner)]
    fn postfix(&mut self, scope: &Scope, first: usize, mut value: String) -> Result<String> {
        use syntax::rv_Postfix::*;
        let tokens = syntax::shared_tokens(self.words.all.clone());
        let result = syntax::rv_postfix_expression(tokens, self.words.pos as u64, |step, at| {
            let lhs = std::mem::take(&mut value);
            value = match step {
                v_Field(field) => {
                    let receiver = self.expression_type(scope, first);
                    self.words.pos = at as usize;
                    Ok(self.projected_value(first, receiver, lhs, &field))
                }
                v_Method(name) => {
                    let receiver = self.expression_type(scope, first);
                    self.words.pos = at as usize;
                    self.method_call(scope, first, lhs, &name, receiver)
                }
                v_Call => self.invoke_value(first, &lhs, scope),
                v_Index => self.subscript(first, &lhs, scope),
                v_Propagate => Ok(self.propagate_value(scope, first, lhs)),
            }.map_err(|error| (self.words.pos as u64, error))?;
            Ok(self.words.pos as u64)
        });
        match result {
            Ok(_) => Ok(value),
            Err((next, error)) => {
                self.words.pos = next as usize;
                Err(error)
            }
        }
    }

    #[cfg(not(rv_scanner))]
    fn postfix(&mut self, scope: &Scope, first: usize, mut lhs: String) -> Result<String> {
        loop {
            if self.at(".") {
                let receiver = self.expression_type(scope, first);
                self.discard()?;
                let mut field = String::new();
                self.projection(&mut field)?;
                let call = self.at("(") || self.at(":") && self.has_type_arguments();
                if let Some(name) = field.strip_prefix("p_").filter(|_| call) {
                    lhs = self.method_call(scope, first, lhs, name, receiver)?;
                } else {
                    lhs = self.projected_value(first, receiver, lhs, &field);
                }
            } else if self.at("(") {
                lhs = self.invoke_value(first, &lhs, scope)?;
            } else if self.at("[") {
                lhs = self.subscript(first, &lhs, scope)?;
            } else if self.at("?") {
                lhs = self.propagate_value(scope, first, lhs);
            } else {
                return Ok(lhs);
            }
        }
    }

    // A branch can be a statement, the last value in a block, or just
    // the start of a longer expression such as `match ... { ... }?`.
    fn finish_expression(&mut self, scope: &Scope, first: usize, minimum: u8, lhs: String) -> Result<String> {
        let mut lhs = self.postfix(scope, first, lhs)?;
        // A prefix operand stops before every binary operator. Its caller
        // inspects the same token and decides whether to include it.
        if minimum >= PREFIX {
            // Keep the span of a right operand even on this fast path.
            if let Some(trace) = &mut self.trace {
                trace.record(first..self.words.pos, &lhs);
            }
            return Ok(lhs);
        }
        if let Some(op) = self.infix(minimum) {
            lhs = self.binary_tail(scope, first, minimum, lhs, op)?;
        }
        if let Some(trace) = &mut self.trace {
            trace.record(first..self.words.pos, &lhs);
        }
        Ok(lhs)
    }

    #[cfg(rv_scanner)]
    pub(super) fn items(&mut self, mut abi: Option<&mut Interface>, host_declarations: bool) -> Result<String> {
        use syntax::rv_ModuleAction as Action;
        let mut first = self.words.pos;
        let mut data = DataProperties::default();
        syntax::rv_module_items(
            self.synchronous, host_declarations,
            self.standard.contains("json"), self.standard.contains("csv"),
            self.probes.is_some(), |action| {
                let code = match action {
                    Action::v_Next => {
                        if self.words.len() == 0 { return Ok(String::new()); }
                        self.declarations.begin_item();
                        first = self.words.pos;
                        data = self.data_modifiers()?;
                        return Ok(self.words.as_slice().first().cloned().unwrap_or_default());
                    }
                    Action::v_Prefix(feature) => {
                        self.discard()?;
                        if !feature.is_empty() { self.check_feature(&feature)?; }
                        return Ok(String::new());
                    }
                    Action::v_DisplayName => {
                        return Ok(self.words.as_slice().get(1).cloned()
                            .map(super::modules::display).unwrap_or_default());
                    }
                    Action::v_Constant => {
                        self.discard()?;
                        let name = self.name()?;
                        self.discard()?; // canonical literal for the playground
                        self.exports.push(format!("c_{name}"));
                        self.declarations.constants[&name].declaration(&name)
                    }
                    Action::v_Host => self.function(None, false, FunctionKind::Host)?,
                    Action::v_Alias => self.type_alias()?,
                    Action::v_Implementation => self.implementation()?,
                    Action::v_Trait => self.trait_definition()?,
                    Action::v_Enumeration => self.enumeration(std::mem::take(&mut data))?,
                    Action::v_Record => {
                        let public = abi.as_deref_mut().filter(|_| data.copy);
                        self.record(None, public, std::mem::take(&mut data))?
                    }
                    Action::v_Formatted(format) => {
                        self.record(Some(&format), None, DataProperties::default())?
                    }
                    Action::v_Function(export, trace) => {
                        // Only C library interfaces use raw views for borrowed slices.
                        let borrowed = abi.as_deref().map_or_else(
                            || self.standard.contains("native"), Interface::uses_slices);
                        let saved = if trace { None } else { self.probes.take() };
                        let result = self.function(abi.as_deref_mut().filter(|_| export), borrowed, FunctionKind::Free);
                        if !trace { self.probes = saved; }
                        result?
                    }
                };
                if let Some(trace) = &mut self.trace {
                    trace.record(first..self.words.pos, &code);
                }
                Ok(code)
            },
        )
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn items(&mut self, mut abi: Option<&mut Interface>, host_declarations: bool) -> Result<String> {
        let mut out = String::new();
        while self.words.len() > 0 {
            self.declarations.begin_item();
            let first = self.words.pos;
            let offset = out.len();
            let data = self.data_modifiers()?;
            if self.at("@constant") {
                self.discard()?;
                let name = self.name()?;
                self.discard()?; // canonical literal for the playground
                self.exports.push(format!("c_{name}"));
                out.push_str(&self.declarations.constants[&name].declaration(&name));
            } else if self.at("host") {
                self.discard()?;
                self.check_feature("host-functions")?;
                if !host_declarations {
                    return Err("host fn requires an embedded module. Use check --fast --lib, emit-sync, emit-module or a Rust host".into());
                }
                out.push_str(&self.function(None, false, FunctionKind::Host)?);
            } else if self.at("type") {
                out.push_str(&self.type_alias()?);
            } else if self.at("impl") {
                out.push_str(&self.implementation()?);
            } else if self.at("trait") {
                out.push_str(&self.trait_definition()?);
            } else if self.at("enum") || self.at("struct") {
                if self.at("enum") {
                    out.push_str(&self.enumeration(data)?);
                } else {
                    out.push_str(&self.record(None, abi.as_deref_mut().filter(|_| data.copy), data)?);
                }
            } else if (self.at("json") && self.standard.contains("json"))
                || (self.at("csv") && self.standard.contains("csv"))
            {
                let format = self.take()?;
                self.check_feature(if format == "csv" { "csv-records" } else { "json-records" })?;
                out.push_str(&self.record(Some(&format), None, DataProperties::default())?);
            } else {
                let export = self.at("export");
                if export {
                    self.discard()?;
                    if !self.synchronous {
                        return Err("export fn requires build-lib, emit-header or a synchronous module".into());
                    }
                }
                // Ordinary synchronous hosts can borrow slices alongside
                // collections, text and callbacks. C libraries use raw views.
                let borrowed = abi.as_deref().map_or_else(
                    || self.standard.contains("native"), Interface::uses_slices);
                // Inline test and benchmark functions don't measure the code under test.
                let skipped = self.probes.is_some() && self.words.as_slice().get(1).is_some_and(|name| {
                    let name = super::modules::display(name.clone());
                    let short = name.rsplit('.').next().unwrap();
                    short.starts_with("test_") || short.starts_with("bench_")
                });
                let saved = if skipped { self.probes.take() } else { None };
                out.push_str(&self.function(abi.as_deref_mut().filter(|_| export), borrowed, FunctionKind::Free)?);
                if skipped { self.probes = saved; }
            }
            if let Some(trace) = &mut self.trace {
                trace.record(first..self.words.pos, &out[offset..]);
            }
        }
        Ok(out)
    }

    fn block(&mut self, scope: Scope, code: &mut String) -> Result<()> {
        let unit = self.declarations.typing.graph.atom("unit");
        self.block_with_prefix(scope, code, "", unit)
    }

    fn block_with_prefix(&mut self, scope: Scope, code: &mut String, prefix: &str,
                         tail_type: super::inference::Id) -> Result<()> {
        self.write_block(scope, code, prefix, tail_type, false)
    }

    #[cfg(rv_scanner)]
    fn write_block(&mut self, mut scope: Scope, code: &mut String, prefix: &str,
                   tail_type: super::inference::Id, function: bool) -> Result<()> {
        use syntax::rv_BlockStep::*;
        scope.tail_type = tail_type;
        let opening = self.words.pos;
        let words = syntax::shared_tokens(self.words.all.clone());
        code.push_str("{\n");
        code.push_str(prefix);
        let result = syntax::rv_statement_block(words, opening as u64, function, |step, at| {
            self.words.pos = at as usize;
            match step {
                v_Open => self.flow.push(FlowOp::v_Block),
                v_Statement(block) => self.statement(&mut scope, code, block as usize)
                    .map_err(|error| (self.words.pos as u64, error))?,
                v_Close => self.flow.block(self.words.pos, tail_type),
            }
            Ok(self.words.pos as u64)
        });
        let end = result.map_err(|(at, error)| {
            self.words.pos = at as usize;
            error
        })?;
        self.finish_block(&scope, code, opening);
        self.words.pos = end as usize;
        code.push_str("}\n");
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    fn write_block(&mut self, mut scope: Scope, code: &mut String, prefix: &str,
                   tail_type: super::inference::Id, function: bool) -> Result<()> {
        // An arm supplies the value of its branch. An explicit return
        // still targets the enclosing function or closure.
        scope.tail_type = tail_type;
        let opening = self.words.pos;
        self.expect("{")?;
        code.push_str("{\n");
        code.push_str(prefix);
        if self.at("@elided") {
            self.discard()?;
        } else {
            self.flow.push(FlowOp::v_Block);
            let block = if function { 0 } else { self.words.pos };
            while !self.at("}") {
                self.statement(&mut scope, code, block)?;
            }
            self.flow.block(self.words.pos, tail_type);
        }
        self.finish_block(&scope, code, opening);
        self.expect("}")?;
        code.push_str("}\n");
        Ok(())
    }

    // Each invocation owns its children. In particular, a spawn in a
    // callback must neither borrow the caller's task list nor cause a
    // return or ? to bypass the join at the end of this invocation.
    fn callable_body(&mut self, scope: Scope, result: Option<&str>) -> Result<String> {
        let caller = std::mem::take(&mut self.spawned);
        let body = self.body_with_prefix(scope, result, "")?;
        self.spawned = caller;
        Ok(body)
    }

    fn body_with_prefix(&mut self, mut scope: Scope, result: Option<&str>, prefix: &str) -> Result<String> {
        let outer = !scope.in_callback;
        scope.callback_body = self.words.pos;
        let mut body = String::new();
        let output = scope.return_type;
        self.write_block(scope, &mut body, prefix, output, true)?;
        #[cfg(rv_scanner)]
        {
            let shared = if outer && !self.shared_callbacks.is_empty() {
                std::mem::take(&mut self.shared_callbacks).into_iter().collect()
            } else {
                Vec::new()
            };
            Ok(syntax::rv_task_body(
                body, std::mem::take(&mut self.spawned), || result.map(str::to_owned),
                super::scanner::RvList::new(shared),
            ))
        }
        #[cfg(not(rv_scanner))]
        {
            if std::mem::take(&mut self.spawned) {
                let ty = result.map_or_else(String::new, |ty| format!(": {ty}"));
                body = format!("{{ let mut tasks = Vec::new(); let result{ty} = async {body}.await; join_tasks(tasks).await; result }}\n");
            }
            if outer && !self.shared_callbacks.is_empty() {
                // Allocate once per parameter, outside loops and closures.
                // Keep the original lifetime. An Arc here is not permission
                // to store the callback in an escaping value.
                let mut setup = String::new();
                for name in std::mem::take(&mut self.shared_callbacks) {
                    setup.push_str(&format!("let p_{name} = std::sync::Arc::new(p_{name}); "));
                }
                body = format!("{{ {setup}{body} }}\n");
            }
            Ok(body)
        }
    }

    // A labelled block changes only the destination of ?. It adds no
    // callback, future, task list or return boundary.
    fn try_block(&mut self, scope: &Scope, first: usize, kind: &str) -> Result<String> {
        let target = self.words.pos;
        let (payload, output) = self.declarations.typing.graph.try_block(first, kind);
        syntax::rv_attempt_expression(target as u64, kind.to_owned(), |mut code| {
            let mut inner = scope.clone();
            inner.try_target = Some((target, output));
            self.flow.push(FlowOp::v_Attempt);
            self.block_with_prefix(inner, &mut code, "", payload)?;
            self.flow.close();
            self.declarations.typing.graph.remember(first, self.words.pos, output);
            Ok(code)
        })
    }

    // Rust requires an explicit loop target when a break or continue
    // crosses a labelled block. Label only units using local propagation.
    fn enter_loop(&self, scope: &mut Scope, kind: LoopKind) {
        scope.loop_kind = kind;
        scope.iteration_start = self.words.pos;
        scope.loop_value = 0;
        scope.loop_target = self.words.try_blocks.then_some(self.words.pos as u64);
    }

    fn for_loop(&mut self, scope: &Scope, code: &mut String,
                collect: Option<(Collection, super::inference::Id)>) -> Result<()> {
        let mut prefix = String::new();
        let mut inner = scope.clone();
        #[cfg(rv_scanner)]
        let (first, second) = {
            let words = syntax::shared_tokens(self.words.all.clone());
            let bindings = syntax::rv_iteration_bindings(words, self.words.pos as u64, |at, filter, second| {
                self.words.pos = at as usize;
                if !second { self.enter_loop(&mut inner, LoopKind::Iteration); }
                let slot = if second { "loop_second" } else { "loop_first" };
                self.loop_pattern(&mut inner, filter, slot, &mut prefix)
                    .map(|item| (self.words.pos as u64, item))
                    .map_err(|error| (self.words.pos as u64, error))
            });
            let (first, second, next) = bindings.map_err(|(at, error)| {
                self.words.pos = at as usize;
                error
            })?;
            self.words.pos = next as usize;
            (first, second)
        };
        #[cfg(not(rv_scanner))]
        let (first, second) = {
            self.expect("for")?;
            let filter = self.at("let");
            if filter {
                self.discard()?;
            }
            self.enter_loop(&mut inner, LoopKind::Iteration);
            let first = self.loop_pattern(&mut inner, filter, "loop_first", &mut prefix)?;
            let second = if self.at(",") {
                self.discard()?;
                Some(self.loop_pattern(&mut inner, filter, "loop_second", &mut prefix)?)
            } else {
                None
            };
            self.expect("in")?;
            (first, second)
        };
        let start = self.words.pos;
        let mut direct = false;
        let mut collection = self.expression_in(scope, 0, ExpressionSite::LoopSource(&mut direct))?;
        let source = self.expression_type(scope, start);
        let range = self.at_range();
        let source = if range { source } else {
            self.iteration_source(scope, start, &mut collection, source).map_err(|message| {
                self.words.pos = start + 1;
                message
            })?
        };
        let (item, value) = if range { (source, 0) } else {
            self.declarations.typing.graph.iteration(start, source, second.is_some())
        };
        let first = first.bind(self, &mut inner, item);
        let second = second.map(|pattern| pattern.bind(self, &mut inner, value));
        let lazy = syntax::rv_iteration_mode(
            range, second.is_some(), || self.standard.contains("iter"),
            || matches!(self.declarations.typing.graph.parts(source), Some(("iter.Iter", _))),
        )?;
        let bounds = if range {
            let inclusive = self.take()? == "..=";
            let at = self.words.pos;
            let end = self.expression(scope, 0)?;
            let end_type = self.expression_type(scope, at);
            self.declarations.typing.graph.range((start, source), (at, end_type));
            Some((end, inclusive))
        } else {
            None
        };
        let (header, close) = syntax::rv_iteration_header(
            inner.loop_target, first, second, collection, bounds, direct, lazy, self.synchronous,
        );
        code.push_str(&header);
        // Statements and comprehensions share bindings, lazy iteration and
        // guards. Use a block instead of a callback so ?, return, break and
        // continue keep their ordinary meaning inside the collected value.
        self.flow.push(FlowOp::v_Iterate);
        let guard = if self.at("if") {
            self.discard()?;
            let (guard, success) = self.condition(&inner)?;
            if let Some(scope) = success { inner = scope; }
            Some(guard)
        } else {
            None
        };
        let (open, setup, end) = syntax::rv_iteration_block(prefix, guard, collect.map(|(kind, _)| kind), close);
        code.push_str(&open);
        let tail = collect.map(|(_, element)| element).unwrap_or_else(|| self.declarations.typing.graph.atom("unit"));
        self.block_with_prefix(inner, code, &setup, tail)?;
        code.push_str(&end);
        self.flow.close();
        Ok(())
    }

    fn probe(&mut self, code: &mut String) {
        if let Some((base, positions)) = &mut self.probes {
            code.push_str(&format!("__rustv_hit({}); ", *base + positions.len()));
            positions.push(Probe { pos: self.words.pos, branch: None });
        }
    }

    fn arm_probe(&mut self, pos: usize, kind: &'static str, arm: usize) -> String {
        let Some((base, positions)) = &mut self.probes else { return String::new() };
        let id = *base + positions.len();
        positions.push(Probe { pos, branch: Some((kind, arm)) });
        format!("__rustv_hit({id}); ")
    }

    fn statement(&mut self, scope: &mut Scope, code: &mut String, block: usize) -> Result<()> {
        self.probe(code);
        let first = self.words.pos;
        let offset = code.len();
        // A callback can run again with the same captured bindings. In a
        // nested block only a declaration inside that block may transfer.
        #[cfg(rv_scanner)]
        if !scope.in_callback {
            let (limit, end, transfer) = syntax::rv_statement_transfer(
                syntax::shared_tokens(self.words.all.clone()), first as u64, block as u64,
                scope.transfer.map(|i| i as u64),
                |name| !scope.bindings.contains_key(&name)
                    && self.standard.contains(self.aliases.get(&name).map_or(name.as_str(), String::as_str)),
                |name| scope.bindings.contains_key(&name),
                |name| scope.bindings.lookup(&name).and_then(|local| {
                    matches!(local.p_binding, Some(Binding::v_Immutable | Binding::v_Mutable))
                        .then_some(local.p_declared)
                }),
            );
            scope.return_block = limit as usize;
            scope.return_end = end as usize;
            scope.transfer = transfer.map(|i| i as usize);
        }
        #[cfg(not(rv_scanner))]
        if !scope.in_callback {
            let explicit = self.at("return");
            let start = first + usize::from(explicit);
            let input = self.words.all.get(start..).unwrap_or_default();
            scope.return_block = if explicit { 0 } else { block };
            scope.return_end = syntax::return_end(self.words.all.clone(), start, explicit, |name| {
                !scope.bindings.contains_key(name)
                    && self.standard.contains(self.aliases.get(name).map_or(name, String::as_str))
            });
            if matches!(input, [word, ..] if word == "match" || word == "let") {
                scope.transfer = syntax::final_match(self.words.all.clone(), start).filter(|&pos| {
                    scope.bindings.lookup(&self.words.all[pos]).is_some_and(|local| {
                        local.declared >= scope.return_block
                            && matches!(local.binding, Some(Binding::v_Immutable | Binding::v_Mutable))
                    })
                });
            }
            if !explicit && scope.return_end == 0 && scope.transfer.is_none() {
                let write = matches!(input, [name, open, ..] if open == "(" && Mutation::named(name).is_some());
                let binding = self.at("let") && input.get(1).is_some_and(|name| {
                    let i = if name == "mut" { 4 } else { 3 };
                    input.get(i + 1).is_some_and(|word| word == ";")
                        && input.get(i).is_some_and(|word| scope.bindings.contains_key(word))
                });
                if binding || write {
                    scope.transfer = syntax::final_input(self.words.all.clone(), first, block);
                }
            }
        }
        self.statement_inner(scope, code)?;
        scope.transfer = None;
        scope.return_end = 0;
        scope.return_block = 0;
        if let Some(trace) = &mut self.trace {
            trace.record(first..self.words.pos, &code[offset..]);
        }
        Ok(())
    }

    fn loop_expression(&mut self, scope: &Scope) -> Result<String> {
        let mut body = scope.clone();
        self.enter_loop(&mut body, LoopKind::Value);
        let mut code = syntax::rv_loop_label(body.loop_target);
        let first = self.words.pos - 1;
        let output = self.declarations.typing.graph.branch(first);
        body.loop_value = output;
        code.push_str("loop ");
        self.flow.push(FlowOp::v_Repeat);
        self.block(body, &mut code)?;
        self.flow.close();
        self.declarations.typing.graph.remember(first, self.words.pos, output);
        Ok(code)
    }

    // The final flag says whether an else block completed the chain.
    #[cfg(rv_scanner)]
    fn conditional(&mut self, scope: &Scope, require_else: bool) -> Result<(String, bool)> {
        use syntax::{rv_ConditionalPart as Part, rv_ConditionalRead as Read};
        let first = self.words.pos - 1;
        let output = self.declarations.typing.graph.branch(first);
        self.flow.push(FlowOp::v_Choice);
        let (code, complete) = syntax::rv_conditional_chain(require_else, |step| {
            let mut body = String::new();
            let (guard, skipped, more) = match step {
                Read::v_Arm(allow_counter) => {
                    let pos = self.words.pos - 1;
                    let yes = self.arm_probe(pos, "if", 0);
                    let no = self.arm_probe(pos, "if", 1);
                    self.flow.push(FlowOp::v_Guard);
                    let (guard, success) = self.condition(scope)?;
                    self.flow.close();
                    let counter = allow_counter && success.is_none() && self.counter_arm(scope);
                    let mut arm = success.unwrap_or_else(|| scope.clone());
                    let visible = if counter {
                        arm.counter_guard = Some(guard.into_boxed_str());
                        None
                    } else {
                        Some(guard)
                    };
                    self.block_with_prefix(arm, &mut body, &yes, output)?;
                    (visible, no, self.at("else"))
                }
                Read::v_Else(prefix) => {
                    self.expect("else")?;
                    let another = self.at("if");
                    if another {
                        self.discard()?;
                    } else {
                        self.block_with_prefix(scope.clone(), &mut body, &prefix, output)?;
                    }
                    (None, String::new(), another)
                }
            };
            Ok(Part { p_guard: guard, p_body: body, p_skipped: skipped, p_more: more })
        })?;
        if !complete {
            self.flow.push(FlowOp::v_Block);
            self.flow.close();
        }
        self.flow.close();
        let graph = &mut self.declarations.typing.graph;
        let result = if complete { output } else {
            let unit = graph.atom("unit");
            graph.expect(first, unit, output);
            unit
        };
        graph.remember(first, self.words.pos, result);
        Ok((code, complete))
    }

    #[cfg(not(rv_scanner))]
    fn conditional(&mut self, scope: &Scope, require_else: bool) -> Result<(String, bool)> {
        let first = self.words.pos - 1;
        let output = self.declarations.typing.graph.branch(first);
        let mut code = String::new();
        self.flow.push(FlowOp::v_Choice);
        let mut nested = 0;
        loop {
            let pos = self.words.pos - 1;
            let yes = self.arm_probe(pos, "if", 0);
            let no = self.arm_probe(pos, "if", 1);
            self.flow.push(FlowOp::v_Guard);
            let (guard, success) = self.condition(scope)?;
            self.flow.close();
            let counter = !require_else && code.is_empty() && success.is_none()
                && self.counter_arm(scope);
            let mut arm = success.unwrap_or_else(|| scope.clone());
            if counter {
                arm.counter_guard = Some(guard.into_boxed_str());
            } else {
                code.push_str(&format!("if {guard} "));
            }
            self.block_with_prefix(arm, &mut code, &yes, output)?;
            if !require_else && !self.at("else") {
                if !no.is_empty() {
                    code.push_str(&format!("else {{ {no} }}"));
                    for _ in 0..nested { code.push('}'); }
                }
                // The unselected path always has a unit result.
                self.flow.push(FlowOp::v_Block);
                self.flow.close();
                self.flow.close();
                let graph = &mut self.declarations.typing.graph;
                let unit = graph.atom("unit");
                graph.expect(first, unit, output);
                graph.remember(first, self.words.pos, unit);
                return Ok((code, false));
            }
            self.expect("else")?;
            code.push_str("else ");
            if !self.at("if") {
                self.block_with_prefix(scope.clone(), &mut code, &no, output)?;
                break;
            }
            if !no.is_empty() {
                code.push_str("{ ");
                code.push_str(&no);
                nested += 1;
            }
            self.discard()?;
        }
        for _ in 0..nested { code.push('}'); }
        self.flow.close();
        self.declarations.typing.graph.remember(first, self.words.pos, output);
        Ok((code, true))
    }

    // Plain local writes have no field lookup, delayed index or temporary
    // borrow. Keep the resolved operands as positions through emission.
    #[cfg(rv_scanner)]
    fn local_store(&mut self, scope: &Scope, code: &mut String) -> bool {
        let first = self.words.pos;
        let words = &self.words.all;
        let (end, store) = syntax::rv_local_assignment(
            syntax::shared_tokens(words.clone()), first as u64, self.trace.is_some(),
            scope.counter_guard.is_some(), self.probes.is_some(), scope.bindings.table(),
            |pos, to, from| {
                let at = pos as usize;
                scope.access(&words[at], at, true);
                scope.record(&words[at + 2], at + 2);
                let graph = &mut self.declarations.typing.graph;
                let (_, snapshot) = syntax::rv_constrain_operation(
                    syntax::rv_Opcode::v_Store, true, graph.is_copy_scalar(from),
                    pos + 1, (pos, to), (pos + 2, from), |action| graph.operand_action(action),
                );
                snapshot
            },
        );
        if end == first as u64 { return false; }
        code.push_str(&store);
        self.words.pos = end as usize;
        true
    }

    #[cfg(not(rv_scanner))]
    fn local_store(&mut self, scope: &Scope, code: &mut String) -> bool {
        let [dst, op, src, end, ..] = self.words.as_slice() else { return false };
        if op != "=" || end != ";" || self.trace.is_some() || scope.counter_guard.is_some() {
            return false;
        }
        let Some(to) = scope.bindings.lookup(dst) else { return false };
        let Some(from) = scope.bindings.lookup(src) else { return false };
        if !matches!(to.binding, Some(Binding::v_Mutable))
            || !matches!(from.binding, Some(Binding::v_Mutable | Binding::v_Immutable)) {
            return false;
        }
        let first = self.words.pos;
        let Ok(instruction) = Instruction::binary((first, to.ty.unwrap_or(0)), op, first + 1, (first + 2, from.ty.unwrap_or(0)))
            else { return false };
        scope.access(dst, first, true);
        scope.record(src, first + 2);
        let store = self.declarations.typing.graph.check_operation(instruction);
        code.push_str("p_");
        code.push_str(dst);
        code.push_str(if store.snapshot { " = Clone::clone(&p_" } else { " = p_" });
        code.push_str(src);
        code.push_str(if store.snapshot { ");\n" } else { ";\n" });
        self.words.pos += 4;
        true
    }

    #[cfg(rv_scanner)]
    fn local_binding(&mut self, scope: &mut Scope, code: &mut String, local: String, writable: bool) -> Result<()> {
        use syntax::rv_BindingStep::*;
        let token = self.words.pos - 1;
        let mut binding = if writable { Binding::v_Mutable } else { Binding::v_Immutable };
        let words = syntax::shared_tokens(self.words.all.clone());
        let output = syntax::rv_local_binding(words, self.words.pos as u64, local.clone(), writable, |step, at| {
            self.words.pos = at as usize;
            let (value, ty) = match step {
                v_Annotation => {
                    let ty = self.read_type(true).map_err(|e| (self.words.pos as u64, e))?;
                    (ty, self.declarations.annotation(&self.words.all[at as usize..self.words.pos]))
                }
                v_Initializer(infer) => {
                    let site = if infer {
                        ExpressionSite::MutableInitializer { name: token, binding: &mut binding }
                    } else {
                        ExpressionSite::Value
                    };
                    let value = self.expression_in(scope, 0, site).map_err(|e| (self.words.pos as u64, e))?;
                    let found = self.expression_type(scope, at as usize);
                    (value, found)
                }
            };
            Ok(syntax::rv_LocalRead { p_end: self.words.pos as u64, p_code: value, p_ty: ty })
        }).map_err(|(at, error)| {
            self.words.pos = at as usize;
            error
        })?;
        self.words.pos = output.p_end as usize;
        let start = output.p_first as usize;
        self.declarations.typing.graph.expect(start, output.p_expected, output.p_found);
        if output.p_track {
            self.declarations.typing.graph.binding(token, self.words.pos, output.p_ty);
        }
        if self.declarations.methods.enabled() {
            let owner = syntax::rv_binding_owner(output.p_annotation, || {
                self.declarations.methods.receiver(&self.words.all[start..self.words.pos], &scope.receivers)
            });
            if let Some(owner) = owner { scope.receivers.insert(local.clone(), owner); }
        }
        code.push_str(&output.p_code);
        if scope.bindings.define_at(local, binding, output.p_ty, token).is_some() {
            return Err(format!("duplicate binding {}", self.words.all[token]));
        }
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    fn local_binding(&mut self, scope: &mut Scope, code: &mut String, local: String, writable: bool) -> Result<()> {
        let mut binding = if writable { Binding::v_Mutable } else { Binding::v_Immutable };
        let token = self.words.pos - 1;
        let mut expected = 0;
        let annotation = if self.at(":") {
            self.discard()?;
            let start = self.words.pos;
            let ty = self.read_type(true)?;
            expected = self.declarations.annotation(&self.words.all[start..self.words.pos]);
            format!(": {ty}")
        } else {
            String::new()
        };
        self.expect("=")?;
        let start = self.words.pos;
        let site = if writable && annotation.is_empty() {
            ExpressionSite::MutableInitializer { name: token, binding: &mut binding }
        } else {
            ExpressionSite::Value
        };
        let value = self.expression_in(scope, 0, site)?;
        let found = self.expression_type(scope, start);
        self.declarations.typing.graph.expect(start, expected, found);
        let ty = if expected == 0 { found } else { expected };
        if annotation.is_empty() && local != "_" {
            self.declarations.typing.graph.binding(token, self.words.pos, ty);
        }
        if self.declarations.methods.enabled() {
            let owner = annotation.strip_prefix(": ").filter(|ty| *ty != "_")
                .map(|ty| super::methods::receiver_name(ty).to_owned())
                .or_else(|| self.declarations.methods.receiver(&self.words.all[start..self.words.pos], &scope.receivers));
            if let Some(owner) = owner { scope.receivers.insert(local.clone(), owner); }
        }
        {
            use std::fmt::Write;
            let mutable = if writable { "mut " } else { "" };
            writeln!(code, "let {mutable}p_{local}{annotation} = {value};").unwrap();
        }
        if scope.bindings.define_at(local, binding, ty, token).is_some() {
            return Err(format!("duplicate binding {}", self.words.all[token]));
        }
        Ok(())
    }

    fn statement_inner(&mut self, scope: &mut Scope, code: &mut String) -> Result<()> {
        use syntax::rv_Statement::*;
        if self.local_store(scope, code) { return Ok(()); }
        let first = self.words.pos;
        let (form, next) = syntax::statement(
            self.words.all.clone(), first, scope.loop_kind != LoopKind::Outside,
        );
        self.words.pos = next;
        match form {
            v_Failure(message) => return Err(message),
            v_For => return self.for_loop(scope, code, None),
            v_Defer => return self.defer(scope, code, first),
            v_Return(_) | v_BreakValue | v_Exit(_) => {
                use syntax::rv_ExitInput::*;
                let (flow, target) = syntax::rv_exit_target(
                    form, scope.return_type, scope.loop_value, scope.loop_kind == LoopKind::Value,
                );
                self.flow.push(flow);
                let (kind, input) = target?;
                let start = self.words.pos;
                let (body, value) = if let v_Value(ty) = input {
                    let expression = self.expression(scope, 0)?;
                    (self.transfer_value(scope, kind, start, ty, expression), true)
                } else {
                    if let v_Unit(ty) = input {
                        let unit = self.declarations.typing.graph.atom("unit");
                        self.declarations.typing.graph.expect(first, ty, unit);
                    }
                    let mut actions = String::new();
                    self.exit_actions(scope, kind, &mut actions);
                    (actions, false)
                };
                #[cfg(rv_scanner)]
                let words = syntax::shared_tokens(self.words.all.clone());
                #[cfg(not(rv_scanner))]
                let words = self.words.all.clone();
                code.push_str(&syntax::rv_exit_statement(
                    kind, value, words, start as u64, self.words.pos as u64, scope.loop_target,
                    || scope.output_hint.as_deref().map(str::to_owned), body,
                ));
                if !value { return Ok(()); }
            }
            v_While => {
                let (guard, success) = self.condition(scope)?;
                let mut body = success.unwrap_or_else(|| scope.clone());
                self.enter_loop(&mut body, LoopKind::Iteration);
                let (header, guarded) = syntax::rv_while_header(body.loop_target, guard);
                code.push_str(&header);
                self.flow.push(if guarded { FlowOp::v_Iterate } else { FlowOp::v_Repeat });
                self.block(body, code)?;
                self.flow.close();
                return Ok(());
            }
            v_Bind { p_name: local, p_mutable: writable, p_pattern: pattern } => {
                #[cfg(rv_scanner)]
                if syntax::rv_binding_dispatch(
                    local.clone(), writable, pattern, self.declarations.lengths.contains(&local),
                    || self.declarations.constants.contains_key(&local) || self.starts_library_type(&local),
                )? {
                    return self.let_pattern(local, writable, scope, code);
                }
                #[cfg(not(rv_scanner))]
                {
                    if local == "defer" { return Err("defer is a reserved keyword".into()); }
                    if self.declarations.lengths.contains(&local) { self.check_binding(&local)?; }
                    if pattern || self.declarations.constants.contains_key(&local) || self.starts_library_type(&local) {
                        if writable && local != "(" { return Err("let-else bindings are immutable".into()); }
                        return self.let_pattern(local, writable, scope, code);
                    }
                }
                self.local_binding(scope, code, local, writable)?;
            }
            v_Assignment => {
                let first = self.words.pos;
                let Place { indices, place, element, ty } = self.place_path(scope, true)?;
                let position = self.words.pos;
                #[cfg(rv_scanner)]
                let (op, start) = {
                    let header = syntax::rv_store_head(
                        syntax::shared_tokens(self.words.all.clone()), first as u64, position as u64,
                        scope.in_callback, scope.try_target.is_some(),
                        || self.declarations.typing.graph.is_copy_scalar(ty), scope.transfer.map(|i| i as u64),
                    )?;
                    scope.transfer = header.p_transfer.map(|i| i as usize);
                    self.words.pos = header.p_value as usize;
                    (header.p_spelling, self.words.pos)
                };
                #[cfg(not(rv_scanner))]
                let (op, start) = {
                    let op = if let Some((op, width)) = bit_assignment(self.words.as_slice()) {
                        self.words.pos += width;
                        op.to_owned()
                    } else { self.take()? };
                    let start = self.words.pos;
                    // A local try block can observe the old binding after a
                    // failed call. A callback can borrow it across invocations.
                    if op == "=" && position == first + 1 && !scope.in_callback && scope.try_target.is_none()
                        && !self.declarations.typing.graph.is_copy_scalar(ty)
                    {
                        scope.transfer = syntax::rebind_argument(self.words.all.clone(), first);
                    }
                    (op, start)
                };
                let value = self.expression(scope, 0)?;
                let right = self.expression_type(scope, start);
                let graph = &mut self.declarations.typing.graph;
                #[cfg(rv_scanner)]
                let (opcode, _) = syntax::rv_store_check(
                    op.clone(), position as u64, (first as u64, ty), (start as u64, right),
                    graph.is_copy_scalar(right), |action| graph.operand_action(action),
                )?;
                #[cfg(not(rv_scanner))]
                let opcode = {
                    let instruction = Instruction::binary((first, ty), &op, position, (start, right))?;
                    graph.check_operation(instruction).instruction.op
                };
                code.push_str(&syntax::rv_assignment_code(
                    opcode, op, indices, place, element, value,
                    scope.counter_guard.take().map(String::from), |rhs| self.located(position, rhs),
                )?);
            }
            v_Spawn => {
                let words = self.words.all.clone();
                #[cfg(rv_scanner)]
                let words = syntax::shared_tokens(words);
                let parsed = syntax::rv_spawn_head(
                    words, first as u64, self.check_feature("spawn").err(),
                    self.playground.is_some(), self.synchronous,
                    |name| function_values::callable_source(scope, &name),
                );
                let (next, target, owned) = parsed.map_err(|(at, message)| {
                    self.words.pos = at as usize;
                    message
                })?;
                self.words.pos = next as usize;
                let pos = self.words.pos - 1;
                let (target, child) = if owned {
                    scope.record(&target, pos);
                    let target = scope.place(&target);
                    let name = &self.words.all[pos];
                    let ty = scope.bindings.ty(name).copied().unwrap_or_default();
                    let signature = self.declarations.typing.callable(pos, ty);
                    let args = self.read_arguments(&target, scope, pos, signature, ArgumentContext::Spawn)?;
                    self.declarations.typing.graph.call(pos, ty, args.values.len());
                    let values = args.values;
                    #[cfg(rv_scanner)]
                    let values = syntax::RvList::new(values);
                    (target, syntax::rv_SpawnChild::v_Stored(values))
                } else {
                    let target = self.qualified(target)?;
                    let signature = self.declarations.typing.instantiate(&target, Some(self.words.pos - 1), &[]);
                    let call = self.read_arguments(&target, scope, pos, signature, ArgumentContext::Spawn)?.render(&target);
                    (target, syntax::rv_SpawnChild::v_Named(call))
                };
                let statement = syntax::rv_spawn_finish(target, child, |name, call| {
                    let call = self.test_call(pos, &name, call);
                    self.located(first, call)
                })?;
                self.spawned = true;
                self.has_spawn = true;
                code.push_str(&statement);
            }
            v_Branch(_) | v_Loop | v_Evaluate => {
                let evaluated = matches!(form, v_Evaluate);
                let (value, end) = if !evaluated {
                    let (branch, can_index) = match form {
                        v_Branch(true) => self.conditional(scope, false)?,
                        v_Branch(false) => (self.match_body(scope)?, true),
                        v_Loop => (self.loop_expression(scope)?, true),
                        _ => unreachable!(),
                    };
                    if syntax::branch_boundary(self.words.all.clone(), self.words.pos, can_index) {
                        (branch, syntax::rv_StatementEnd::v_Standalone)
                    } else {
                        let end = self.words.pos;
                        let value = self.finish_expression(scope, first, 0, branch)?;
                        let pos = self.words.pos;
                        (value, syntax::statement_end(self.words.all.clone(), first, pos, pos == end, false))
                    }
                } else {
                    let value = self.expression(scope, 0)?;
                    (value, syntax::statement_end(self.words.all.clone(), first, self.words.pos, false, true))
                };
                let lint = self.declarations.typing.graph.discarded.is_some();
                let (body, effect) = syntax::rv_finish_statement(end, value, scope.tail_type, lint, |unit| {
                    if unit { self.declarations.typing.graph.atom("unit") }
                    else { self.expression_type(scope, first) }
                });
                match effect {
                    syntax::rv_StatementEffect::v_Expect(ty, tail) => {
                        if tail { self.flow.push(FlowOp::v_Tail); }
                        self.expect_expression(scope, first, ty);
                        code.push_str(&body);
                        return Ok(());
                    }
                    syntax::rv_StatementEffect::v_Discard(warn, hint) => {
                        if let Some(ty) = warn {
                            self.declarations.typing.graph.discarded.as_mut().unwrap().push((first, ty));
                        }
                        if let Some(ty) = hint { self.flow.discard(self.words.pos, ty); }
                        code.push_str(&body);
                    }
                }
            }
        }
        self.expect(";")?;
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    fn callback_type(&mut self, writable: bool) -> Result<(String, Binding)> {
        self.expect("fn")?;
        self.expect("(")?;
        let mut params = Vec::new();
        while !self.at(")") {
            params.push(self.ty()?);
            if !self.at(",") { break; }
            self.discard()?;
        }
        self.expect(")")?;
        self.expect("-")?;
        self.expect(">")?;
        let output = self.ty()?;
        let arity = params.len();
        let callable = if self.synchronous { "Fn" } else { "std::ops::AsyncFn" };
        let suffix = if writable { "Mut" } else { "" };
        let ty = if writable && !self.synchronous {
            format!("impl RvAction<{},{}>", tuple_code(params), output)
        } else {
            format!("impl {callable}{suffix}({}) -> {output}", params.join(","))
        };
        Ok((ty, Binding::v_Callback(arity as u64, writable)))
    }

    #[cfg(rv_scanner)]
    fn parameter(&mut self, values: &mut Parameters, param: String, ty: String, binding: Binding) -> Result<()> {
        self.check_binding(&param)?;
        let expected = values.interface.inputs.get(values.params.len()).copied().unwrap_or(0);
        if self.at("=") {
            self.discard()?;
            let value = syntax::rv_parameter_default(
                param.clone(), values.exported, matches!(binding, Binding::v_Callback(..)),
                self.at(")") || self.at(","), || {
                    let start = self.words.pos;
                    let value = self.expression(&values.scope, 0)?;
                    self.expect_expression(&values.scope, start, expected);
                    // Keep the expression parser's diagnostic cursor for a malformed default.
                    if !self.at(",") && !self.at(")") { self.expect(")")?; }
                    Ok(value)
                },
            )?;
            values.defaults.push((values.params.len(), value));
        }
        let duplicate = values.scope.bindings.define(param.clone(), binding, expected).is_some();
        let writable = matches!(binding, Binding::v_Mutable | Binding::v_Callback(_, true));
        let receiver = self.declarations.methods.enabled().then(|| syntax::rv_receiver_name(ty.clone()));
        let output = syntax::rv_parameter_output(param, ty, writable, values.exported, duplicate)?;
        if let Some(external) = output.p_external {
            values.external.push(external);
        }
        if let Some(receiver) = receiver {
            values.scope.receivers.insert(output.p_name.clone(), receiver);
        }
        values.params.push(output.p_code);
        values.names.push(output.p_name);
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    fn parameter(&mut self, values: &mut Parameters, param: String, ty: String, binding: Binding) -> Result<()> {
        self.check_binding(&param)?;
        let expected = values.interface.inputs.get(values.params.len()).copied().unwrap_or(0);
        if self.at("=") {
            self.discard()?;
            if values.exported {
                return Err("exported native functions cannot have parameter defaults".into());
            }
            if matches!(binding, Binding::v_Callback(..)) {
                return Err("callback parameters cannot have default values".into());
            }
            if self.at(")") || self.at(",") {
                return Err(format!("expected a default value for {param}"));
            }
            // Parse in the declaring file with exactly the earlier parameters.
            let start = self.words.pos;
            let value = self.expression(&values.scope, 0)?;
            self.expect_expression(&values.scope, start, expected);
            // The syntax pass skips a default without evaluating it. For a
            // malformed expression keep the real parser's earlier cursor.
            if !self.at(",") && !self.at(")") { self.expect(")")?; }
            values.defaults.push((values.params.len(), value));
        }
        if values.scope.bindings.define(param.clone(), binding, expected).is_some() {
            return Err(format!("duplicate parameter {param}"));
        }
        if values.exported {
            values.external.push((format!("p_{param}"), ty.clone()));
        }
        let prefix = if matches!(binding, Binding::v_Mutable | Binding::v_Callback(_, true)) { "mut " } else { "" };
        if self.declarations.methods.enabled() {
            values.scope.receivers.insert(param.clone(), super::methods::receiver_name(&ty).to_owned());
        }
        values.params.push(format!("{prefix}p_{param}: {ty}"));
        values.names.push(param);
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    fn signature(&mut self, values: &mut Parameters, _borrowed: bool) -> Result<String> {
        while !self.at(")") {
            let writable = self.at("mut");
            if writable { self.take()?; }
            let (ty, binding) = if self.at("fn") {
                if values.exported {
                    self.discard()?;
                    return Err("exported native functions cannot take callback parameters".into());
                }
                self.callback_type(writable)?
            } else if writable {
                (self.ty()?, Binding::v_Mutable)
            } else {
                (self.ty()?, Binding::v_Immutable)
            };
            let param = self.name()?;
            self.parameter(values, param, ty, binding)?;
            if !self.at(",") { break; }
            self.discard()?;
        }
        self.expect(")")?;
        if self.at("-") {
            self.discard()?;
            self.expect(">")?;
            self.ty()
        } else {
            Ok("()".into())
        }
    }

    #[cfg(rv_scanner)]
    fn parameter_references(&mut self, end: usize) -> Result<()> {
        // The scanner gives us the position just after the parameter name.
        // Only a leading mut modifies the binding. A mut inside a callback
        // or generic type must go through ordinary type resolution.
        if self.at(",") { self.discard()?; }
        if self.at("mut") { self.discard()?; }
        self.reference_types(self.words.pos..end - 1)?;
        self.words.pos = end;
        Ok(())
    }

    #[cfg(rv_scanner)]
    fn signature(&mut self, values: &mut Parameters, borrowed: bool) -> Result<String> {
        let start = self.words.pos;
        let share = !values.exported && !borrowed && !values.scope.callback_refs;
        if share && self.headers.signature.as_ref().is_some_and(|h| h.matches(&self.words)) {
            // Parameter text and layout have no type IDs. Bind fresh slots
            // and record references at this declaration's own positions.
            let cached = self.headers.signature.take().unwrap();
            let layout = &cached.value;
            let next = start + (cached.next - cached.start);
            for (i, (offset, binding, receiver)) in layout.parameters.iter().enumerate() {
                self.parameter_references(start + offset)?;
                let name = &layout.text.names[i];
                self.check_binding(name)?;
                let expected = values.interface.inputs.get(i).copied().unwrap_or(0);
                if values.scope.bindings.define(name.clone(), *binding, expected).is_some() {
                    return Err(syntax::rv_duplicate_parameter(name.clone()));
                }
                if let Some(ty) = receiver {
                    values.scope.receivers.insert(name.clone(), ty.clone());
                }
            }
            self.reference_types(self.words.pos..next)?;
            self.words.pos = next;
            values.shared = Some(layout.text.clone());
            let result = layout.output.clone();
            self.headers.signature = Some(cached);
            return Ok(result);
        }
        let (params, next, result) = super::scanner::parse_signature(
            self.words.all.clone(), start, self.type_imports(), self.synchronous, values.exported,
        );
        let cache = share && result.is_ok() && self.words.all.get(next).is_some_and(|s| s == "{");
        let mut parameters = Vec::new();
        for param in params {
            self.parameter_references(param.p_next as usize)?;
            let binding = if param.p_callback {
                Binding::v_Callback(param.p_arity, param.p_writable)
            } else if param.p_writable {
                Binding::v_Mutable
            } else {
                Binding::v_Immutable
            };
            self.parameter(values, param.p_name, param.p_code, binding)?;
            if cache && values.defaults.is_empty() {
                let receiver = values.scope.receivers.get(values.names.last().unwrap()).cloned();
                parameters.push((self.words.pos - start, binding, receiver));
            }
        }
        if let Ok(output) = &result {
            self.reference_types(self.words.pos..next)?;
            if cache && values.defaults.is_empty() {
                let text = std::rc::Rc::new(ParameterText {
                    rendered: values.params.join(","),
                    names: std::mem::take(&mut values.names),
                });
                values.shared = Some(text.clone());
                let value = PreparedSignature { parameters, output: output.clone(), text };
                self.headers.signature = Some(ParsedHeader { start, next, value });
            }
        }
        self.type_result(next, result)
    }

    #[cfg(rv_scanner)]
    fn reserved_type(name: &str) -> bool {
        super::scanner::reserved_type(name)
    }

    #[cfg(not(rv_scanner))]
    fn reserved_type(name: &str) -> bool {
        Self::reserved_name(name) || matches!(name, "Self" | "int" | "i64" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32" | "bool"
            | "f32" | "f64" | "bytes" | "text" | "path" | "image" | "model" | "Space"
            | "Mount" | "option" | "result" | "box" | "array" | "list" | "set" | "map" | "map_key_view"
            | "map_value_view")
    }

    // Record fields, enum payloads and impl targets must prove their
    // bounds before a constructor or method signature is instantiated.
    fn type_header(&mut self, owner: Option<&str>) -> Result<TypeParameters> {
        let start = self.words.pos;
        let parameters = self.type_parameters(owner)?;
        if !parameters.names.is_empty() && self.declarations.contracts.arity.is_empty() {
            self.declarations.typing.bind_type_header(&self.words.all[start..self.words.pos]);
        }
        Ok(parameters)
    }

    // The seed parser and trait declarations use the same import checks.
    // Keep generic parameter diagnostics aligned with compiler/types.rv.
    #[cfg(rv_scanner)]
    fn check_bound_imports(&self, bounds: &str) -> Result<()> {
        let issue = syntax::rv_bound_import_issue(
            bounds.to_owned(), self.standard.contains("json"), self.standard.contains("csv"),
        );
        if issue.is_empty() { Ok(()) } else { Err(issue) }
    }

    #[cfg(not(rv_scanner))]
    fn check_bound_imports(&self, bounds: &str) -> Result<()> {
        if bounds.contains("::json::Record") && !self.standard.contains("json") {
            return Err("the json bound requires use std json;".into());
        }
        if bounds.contains("::csv::Record") && !self.standard.contains("csv") {
            return Err("the csv bound requires use std csv;".into());
        }
        Ok(())
    }

    // An unqualified type T is already rendered as rv_T by both type
    // parsers. Its declaration gives it scope in fields, function signatures
    // and bodies, including local annotations and callback types.
    fn type_parameters(&mut self, owner: Option<&str>) -> Result<TypeParameters> {
        let start = self.words.pos;
        let mut parameters = self.parse_parameters(owner).map_err(|mut error| {
            if error.starts_with("unknown bound ") {
                self.declarations.contracts.bound_hint(
                    &mut error, &self.words.all, self.words.pos.saturating_sub(1),
                    self.freestanding, self.standard.contains("json"), self.standard.contains("csv"),
                );
            }
            error
        })?;
        #[cfg(rv_scanner)]
        {
            let header = &self.words.all[start..self.words.pos];
            let scope = syntax::rv_parameter_scope(
                syntax::RvList::new(parameters.names.clone()),
                syntax::RvList::new(parameters.bounds.clone()), header.len() as u64,
                self.declarations.contracts.parents.conflict(header)
                    .map(|(slot, at)| (slot as u64, at as u64)),
                !self.declarations.contracts.arity.is_empty(),
                |name| self.declarations.is_parameter(&name), |i| header[i as usize] == "<",
            ).map_err(|(pos, error)| {
                self.words.pos = start + pos as usize;
                error
            })?;
            self.declarations.install_parameters(owner, scope.p_names.into_vec());
            self.declarations.lengths.extend(scope.p_lengths.into_vec());
            if scope.p_bind_header { self.declarations.typing.bind_type_header(header); }
            if scope.p_applied { self.applied_bounds(start, &mut parameters.bounds)?; }
        }
        #[cfg(not(rv_scanner))]
        {
            if let Some((slot, at)) = self.declarations.contracts.parents.conflict(&self.words.all[start..self.words.pos]) {
                let name = parameters.names[slot].strip_prefix("rv_").unwrap_or(&parameters.names[slot]);
                self.words.pos = start + at + 1;
                return Err(format!("float cannot be combined with integer, ord or hash for {name}"));
            }
            for parameter in &parameters.names {
                let name = parameter.strip_prefix("rv_").unwrap_or(parameter);
                if self.declarations.is_parameter(name) {
                    return Err(format!("type parameter {name} hides an enclosing type parameter"));
                }
            }
            self.declarations.bind_parameters(owner, &parameters.names);
            self.declarations.lengths.extend(parameters.lengths());
            if !self.declarations.contracts.arity.is_empty() && !parameters.names.is_empty() {
                self.declarations.typing.bind_type_header(&self.words.all[start..self.words.pos]);
            }
            if !self.declarations.contracts.arity.is_empty() || self.words.all[start..self.words.pos].iter().skip(1).any(|w| w == "<") {
                self.applied_bounds(start, &mut parameters.bounds)?;
            }
        }
        self.declarations.contracts.bind(&parameters.names, &parameters.bounds);
        Ok(parameters)
    }

    #[cfg(rv_scanner)]
    fn parse_parameters(&mut self, owner: Option<&str>) -> Result<TypeParameters> {
        if !self.at("<") { return Ok(TypeParameters::default()); }
        self.discard()?;
        let start = self.words.pos;
        if let Some(header) = self.headers.generics.as_ref().filter(|h| owner.is_none() && h.matches(&self.words)) {
            self.words.pos += header.next - header.start;
            return Ok(header.value.clone());
        }
        let parsed = syntax::rv_parse_type_parameters(
            syntax::RvList::from_shared(self.words.all.clone()), start as u64,
            owner.unwrap_or_default().to_owned(), self.freestanding,
            self.standard.contains("json"), self.standard.contains("csv"),
            syntax::RvList::new(self.declarations.contracts.members.keys().cloned().collect()),
        );
        let next = parsed.p_next as usize;
        self.words.pos = next;
        if !parsed.p_error.is_empty() { return Err(parsed.p_error); }
        let params = TypeParameters {
            names: parsed.p_names.into_vec(), bounds: parsed.p_bounds.into_vec(),
        };
        if owner.is_none() && self.at("(") {
            self.headers.generics = Some(ParsedHeader { start, next, value: params.clone() });
        }
        Ok(params)
    }

    #[cfg(not(rv_scanner))]
    fn parse_parameters(&mut self, owner: Option<&str>) -> Result<TypeParameters> {
        let mut parameters = TypeParameters::default();
        if !self.at("<") { return Ok(parameters); }
        self.expect("<")?;
        if self.at(">") { return Err("expected a type parameter".into()); }
        let mut seen = HashSet::new();
        while !self.at(">") {
            let length = self.at("const");
            if length { self.discard()?; }
            let name = self.name()?;
            if owner == Some(&name) {
                return Err(format!("type parameter {name} hides the enclosing type"));
            }
            if Self::reserved_type(&name) {
                return Err(format!("reserved type parameter {name}"));
            }
            if !seen.insert(name.clone()) {
                return Err(format!("duplicate type parameter {name}"));
            }
            let bound = if self.at(":") {
                self.discard()?;
                self.type_bounds(&name)?
            } else { String::new() };
            self.check_bound_imports(&bound)?;
            parameters.names.push(format!("rv_{name}"));
            parameters.bounds.push(if length { format!("const rv_{name}: usize") }
                else { format!("rv_{name}: Clone{bound}") });
            if !self.at(",") { break; }
            self.discard()?;
        }
        self.expect(">")?;
        Ok(parameters)
    }

    #[cfg(not(rv_scanner))]
    fn type_bounds(&mut self, name: &str) -> Result<String> {
        let mut seen = HashSet::new();
        let mut code = String::new();
        loop {
            let bound = self.name()?;
            if !seen.insert(bound.clone()) {
                return Err(format!("duplicate bound {bound} for {name}"));
            }
            if seen.contains("float") && (seen.contains("integer") || seen.contains("ord") || seen.contains("hash")) {
                return Err(format!("float cannot be combined with integer, ord or hash for {name}"));
            }
            let custom;
            code.push_str(match bound.as_str() {
                "eq" => " + PartialEq",
                "ord" => " + Ord",
                "hash" => " + RvHash",
                "add" => " + RvAdd",
                "number" => " + RvNumber",
                "integer" => " + RvInteger",
                "float" => " + RvFloat",
                "signed" => " + RvSigned",
                "show" if self.freestanding => return Err("show requires the text runtime".into()),
                "show" => " + RvTextPart",
                "csv" => " + rustv_modules::csv::Record",
                "json" => " + rustv_modules::json::Record",
                "send" => " + Send + Sync + 'static",
                _ if self.declarations.contracts.members.contains_key(&bound) => {
                    custom = format!(" + rv_{bound}");
                    &custom
                }
                _ => return Err(format!("unknown bound {bound} for {name}")),
            });
            self.words.pos = super::generics::after(&self.words.all, self.words.pos);
            if !self.at("+") { return Ok(code); }
            self.discard()?;
        }
    }

    fn function(&mut self, abi: Option<&mut Interface>, borrowed: bool, kind: FunctionKind<'_>) -> Result<String> {
        self.deferred_calls.clear();
        let owner = kind.owner();
        self.expect("fn")?;
        let declaration = self.words.pos;
        let name = self.name()?;
        if self.runtime_sites.is_some() {
            let label = owner.map_or_else(|| name.clone(), |ty| format!("{ty}.{name}"));
            self.runtime_function = super::modules::display(label);
        }
        let host = matches!(kind, FunctionKind::Host);
        if let Some(owner) = owner {
            self.declarations.methods.define(owner, &name)?;
        }
        syntax::rv_function_rules(name.clone(), owner.is_some(), host, self.at("<"), abi.is_some())?;
        if host {
            self.host_exports.push(format!("rv_{name}"));
        } else if owner.is_none() {
            self.exports.push(format!("rv_{name}"));
        }
        let mut parameters = if self.at("<") {
            self.type_parameters(None)?.bounds
        } else {
            Vec::new()
        };
        let target = owner.map_or_else(|| format!("rv_{name}"), |owner| super::methods::key(owner, &name));
        let interface = self.declarations.typing.interface(&target, None);
        let mut values = Parameters { interface, exported: abi.is_some(), ..Default::default() };
        values.scope.callback_refs = !self.synchronous && self.declarations.callback_body(&target);
        if owner.is_none() { self.declarations.type_parameters(&name, parameters.len()); }
        self.expect("(")?;
        if let Some(owner) = owner {
            values.scope.receivers.insert("Self".into(), owner.into());
            values.scope.bindings.infer("Self", values.interface.receiver);
        }
        #[cfg(rv_scanner)]
        let (prefix, receiver) = if let Some(owner) = owner {
            let (next, permission, prefix) = syntax::rv_function_receiver(
                syntax::shared_tokens(self.words.all.clone()), self.words.pos as u64,
                !matches!(kind, FunctionKind::Method(_)),
            ).map_err(|(at, issue)| { self.words.pos = at as usize; issue })?;
            self.words.pos = next as usize;
            if let Some(writable) = permission {
                let binding = if writable { Binding::v_Mutable } else { Binding::v_Immutable };
                values.scope.bindings.define("self".into(), binding, values.interface.receiver);
                values.scope.receivers.insert("self".into(), owner.into());
                (prefix, "self,")
            } else {
                (prefix, "")
            }
        } else {
            (String::new(), "")
        };
        #[cfg(not(rv_scanner))]
        let mut prefix = String::new();
        #[cfg(not(rv_scanner))]
        let mut receiver = "";
        #[cfg(not(rv_scanner))]
        let takes_self = super::signatures::receiver_width(self.words.as_slice()) != 0;
        #[cfg(not(rv_scanner))]
        if let Some(owner) = owner.filter(|_| takes_self || !matches!(kind, FunctionKind::Method(_))) {
            let writable = self.at("mut");
            if writable { self.take()?; }
            if self.take()? != "self" {
                return Err("a method needs self as its first parameter".into());
            }
            let binding = if writable { Binding::v_Mutable } else { Binding::v_Immutable };
            values.scope.bindings.define("self".into(), binding, values.interface.receiver);
            values.scope.receivers.insert("self".into(), owner.into());
            prefix.push_str(if writable { "let mut p_self = self;\n" } else { "let p_self = self;\n" });
            receiver = "self,";
            if !self.at(")") { self.expect(",")?; }
        }
        let mut result = self.signature(&mut values, borrowed)?;
        values.scope.return_type = values.interface.output;
        if syntax::rv_function_hint(self.synchronous, result.clone()) {
            // This includes aliases and nested function types. Other
            // outputs need no extra coercions at explicit returns.
            values.scope.output_hint = Some(std::rc::Rc::from(result.as_str()));
        }
        let Parameters { mut params, names, shared, defaults, external: external_params, scope, .. } = values;
        let names = shared.as_ref().map_or(&names, |text| &text.names);
        if let Some(abi) = abi {
            abi.export(&name, external_params, &result)?;
        }
        if owner.is_none() { self.declarations.function(&name, names.len())?; }
        if borrowed {
            if let Some(lifetime) = Interface::slice_borrows(&mut params, &mut result) {
                parameters.insert(0, lifetime.into());
            }
        }
        #[cfg(not(rv_scanner))]
        let generics = if parameters.is_empty() { String::new() } else { format!("<{}>", parameters.join(",")) };
        syntax::rv_function_main(name.clone(), owner.is_some(), names.len() as u64, result.clone())?;
        let member = matches!(kind, FunctionKind::Required(_) | FunctionKind::Implementation(_));
        let signature = syntax::rv_function_signature(host, member, self.synchronous, !defaults.is_empty())?;
        let signature = signature.as_str();
        #[cfg(rv_scanner)]
        let (entry, generics, types) = syntax::rv_function_entry(
            name.clone(), syntax::RvList::new(parameters), receiver.into(),
            shared.as_ref().map_or_else(|| params.join(","), |text| text.rendered.clone()),
        );
        #[cfg(rv_scanner)]
        let forwarding_types = || types;
        #[cfg(not(rv_scanner))]
        let entry = match &shared {
            Some(text) => format!("rv_{name}{generics}({receiver}{})", text.rendered),
            None => format!("rv_{name}{generics}({receiver}{})", params.join(",")),
        };
        #[cfg(not(rv_scanner))]
        let forwarding_types = || {
            let types = parameters.iter().filter_map(|param| param.split_once(':').map(|t| t.0.strip_prefix("const ").unwrap_or(t.0))).collect::<Vec<_>>();
            if types.is_empty() { String::new() } else { format!("::<{}>", types.join(",")) }
        };
        if host {
            self.expect(";")?;
            // A real wrapper checks the host signature when compiling, even
            // for declarations without a caller. Keep it private to the crate.
            let local = super::modules::display(name);
            let short = local.rsplit('.').next().unwrap();
            #[cfg(rv_scanner)]
            let args = syntax::rv_host_inputs(names.len() as u64, self.synchronous, |i| {
                let name = &names[i as usize];
                let action = match scope.bindings.get(name) {
                    Some(Binding::v_Callback(arity, true)) => Some(*arity),
                    _ => None,
                };
                (name.clone(), action)
            });
            #[cfg(not(rv_scanner))]
            let args = names.iter().map(|name| {
                if let Some(Binding::v_Callback(arity, true)) = scope.bindings.get(name) {
                    if !self.synchronous {
                        return function_values::native_callback(name, *arity as usize);
                    }
                }
                format!("p_{name}")
            }).collect::<Vec<_>>().join(",");
            let types = forwarding_types();
            return Ok(syntax::rv_host_declaration(
                signature.into(), entry, result, short.into(), types, args, self.synchronous,
            ));
        }
        if let FunctionKind::Required(owner) = kind {
            if !self.synchronous && self.declarations.contracts.parents.guarantees(owner).any(|b| b == "send") {
                let body = if self.at("{") {
                    let body = self.body_with_prefix(scope, Some(&result), &prefix)?;
                    Some(self.framed(declaration, &result, body, false))
                } else {
                    self.expect(";")?;
                    None
                };
                return Ok(function_values::send_definition(signature, &entry, &result, body.as_deref()));
            }
            if !self.at("{") {
                self.expect(";")?;
                return Ok(format!("{signature} {entry} -> {result};\n"));
            }
        }
        if defaults.is_empty() {
            let body = self.body_with_prefix(scope, Some(&result), &prefix)?;
            let scalar = self.declarations.scalar_call(&target);
            let body = self.framed(declaration, &result, body, scalar);
            #[cfg(rv_scanner)]
            if scalar {
                let (label, code) = syntax::rv_scalar_definition(
                    signature.into(), entry, result, target, forwarding_types(),
                    syntax::RvList::new(names.to_vec()), body,
                );
                self.exports.push(label);
                return Ok(code);
            }
            #[cfg(not(rv_scanner))]
            if scalar {
                self.exports.push(format!("__scalar_{target}"));
                let wrapper = super::calls::scalar_wrapper(
                    signature, &entry, &result, &target, &forwarding_types(), names,
                );
                return Ok(format!(
                    "#[inline] #[doc(hidden)] pub fn __scalar_{entry} -> {result} {body}\n{wrapper}"
                ));
            }
            return self.callback_definition(
                &target, signature, &entry, &result, body, &forwarding_types(), &params,
            );
        }
        // Keep the full arity entry point for function references, callbacks
        // and synchronous hosts. Omission has its own entry point so even
        // option<T> parameters distinguish a missing value from explicit none().
        let types = forwarding_types();
        #[cfg(rv_scanner)]
        let (required, params, prefix, forward, helper) = {
            let plan = syntax::rv_default_relay(
                name, owner.is_some(), receiver.into(), self.synchronous,
                !self.synchronous && self.declarations.callback_body(&target),
                generics, types.clone(), prefix, syntax::RvList::new(params),
                syntax::RvList::new(names.to_vec()),
                syntax::RvList::new(defaults.into_iter().map(|(i, value)| (i as u64, value)).collect()),
            )?;
            if owner.is_none() { self.exports.push(plan.p_helper); }
            (plan.p_required.into_vec(), plan.p_inputs.into_vec(), plan.p_prefix, plan.p_call, plan.p_entry)
        };
        #[cfg(not(rv_scanner))]
        let (required, params, prefix, forward, helper) = {
            let helper = format!("__defaults_rv_{name}");
            let call_site = if owner.is_some() {
                if receiver.is_empty() { "Self::" } else { "self." }
            } else {
                self.exports.push(helper.clone());
                ""
            };
            // The full-arity relay only forwards to the helper. Keep mutable
            // value bindings in the helper that executes the actual body.
            let required = params.iter().map(|p| p.strip_prefix("mut ").unwrap_or(p).to_owned())
                .collect::<Vec<_>>();
            let mut args = names.iter().map(|n| format!("p_{n}")).collect::<Vec<_>>();
            for (i, value) in defaults {
                let (binding, ty) = params[i].split_once(": ").unwrap();
                prefix.push_str(&format!(
                    "let {binding}: {ty} = match __arg_{i} {{ Some(v) => v, None => {value} }};\n"
                ));
                params[i] = format!("__arg_{i}: Option<{ty}>");
                args[i] = format!("Some({})", args[i]);
            }
            let wait = if self.synchronous { "" } else { ".await" };
            let relay = if !self.synchronous && self.declarations.callback_body(&target) { "__relay_" } else { "" };
            let forward = format!("{{ {call_site}{relay}{helper}{types}({}){wait} }}", args.join(","));
            let helper = format!("{helper}{generics}({receiver}{})", params.join(","));
            (required, params, prefix, forward, helper)
        };
        // A default expression may have started a task in this scope.
        let body = self.body_with_prefix(scope, Some(&result), &prefix)?;
        let body = self.framed(declaration, &result, body, false);
        let full = self.callback_definition(&target, signature, &entry, &result, forward, &types, &required)?;
        let omitted = self.callback_definition(&target, signature, &helper, &result, body, &types, &params)?;
        Ok(format!("{full}\n{omitted}"))
    }
}
