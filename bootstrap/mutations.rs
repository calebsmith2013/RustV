use super::{Parser, Place, Result, Scope};

impl Parser {
    // For a single, local integer counter the false arm can add or subtract
    // zero. This gives the backend a choice of a select or a branch, while
    // keeping the ordinary checked update and evaluating the guard once.
    // Never visit a computed destination or change coverage hit counts.
    pub(super) fn counter_arm(&self, scope: &Scope) -> bool {
        let [open, name, op, literal, semi, close, tail @ ..] = self.words.as_slice() else {
            return false;
        };
        if open != "{" || semi != ";" || close != "}" || !matches!(op.as_str(), "+=" | "-=")
            || tail.first().is_some_and(|word| word == "else") || self.probes.is_some()
            || self.playground.is_some()
        {
            return false;
        }
        let Some(&ty) = scope.bindings.ty(name) else { return false };
        let Some((kind @ ("int" | "i64"), _)) = self.declarations.typing.graph.parts(ty)
            else { return false };
        super::integer_value(literal, false).is_ok_and(|(_, width)| width.name == kind)
    }
}

pub(super) enum Mutation {
    NoArgs(&'static str),
    OneArg(&'static str),
    TwoArgs(&'static str),
    AppendText,
}

impl Mutation {
    pub(super) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "push" => Self::OneArg("RvList::append"),
            "put" => Self::TwoArgs("RvMap::insert"),
            "map_set" => Self::TwoArgs("RvMap::set"),
            "map_clear" => Self::NoArgs("RvMap::clear"),
            "map_take" => Self::OneArg("RvMap::take_key"),
            "set_insert" => Self::OneArg("RvSet::insert"),
            "set_remove" => Self::OneArg("RvSet::remove"),
            "set_clear" => Self::NoArgs("RvSet::clear"),
            "byte_replace" => Self::TwoArgs("try_replace_byte"),
            "list_replace" => Self::TwoArgs("RvList::replace_at"),
            "list_pop" => Self::NoArgs("RvList::pop"),
            "list_extend" => Self::OneArg("RvList::extend_list"),
            "list_truncate" => Self::OneArg("RvList::truncate"),
            "list_swap" => Self::TwoArgs("RvList::swap"),
            "list_reverse" => Self::NoArgs("RvList::reverse"),
            "list_dedup" => Self::NoArgs("RvList::dedup"),
            "list_sort_unstable" => Self::NoArgs("RvList::sort_unstable"),
            "list_sort" => Self::NoArgs("RvList::sort"),
            "list_insert" => Self::TwoArgs("RvList::insert_at"),
            "list_remove" => Self::OneArg("RvList::remove_at"),
            "list_swap_remove" => Self::OneArg("RvList::swap_remove"),
            "list_split_off" => Self::OneArg("RvList::split_off"),
            "text_append" => Self::AppendText,
            "text_push_codepoint" => Self::OneArg("try_push_codepoint"),
            "text_clear" => Self::NoArgs("String::clear"),
            _ => return None,
        })
    }

    pub(super) fn parse(self, parser: &mut Parser, scope: &Scope) -> Result<String> {
        let first = parser.words.pos - 1;
        let target = format!("rv_{}", parser.words.all[first]);
        let signature = parser.declarations.typing.interface(&target, Some(first));
        let mut expected = signature.inputs.into_iter();
        parser.expect("(")?;
        let start = parser.words.pos;
        let Place {
            indices, place, ty, ..
        } = parser.place_path(scope, false)?;
        if let Some(receiver) = expected.next() {
            parser.declarations.typing.graph.expect(start, receiver, ty);
        }
        // An argument may read or update the same place. Evaluate arguments in
        // source order before borrowing the destination for the final update.
        let first_argument = parser.words.pos + 1;
        let local = parser.words.pos == start + 1 && scope.local_list(&parser.words.all[start]);
        let mut argument = || {
            parser.expect(",")?;
            let at = parser.words.pos;
            let value = parser.expression(scope, 0)?;
            if let Some(ty) = expected.next() {
                parser.expect_expression(scope, at, ty);
            }
            Ok::<_, String>(value)
        };
        let code = match self {
            Self::NoArgs(method) => format!("{method}(&mut {place})"),
            Self::OneArg(method) => {
                let method = if local && method == "RvList::append" { "Vec::push" } else { method };
                let arg = argument()?;
                format!("{{let arg = {arg}; {method}(&mut {place},arg)}}")
            }
            Self::TwoArgs(method) => {
                let first = argument()?;
                let second = argument()?;
                format!("{{let args = ({first},{second}); {method}(&mut {place},args.0,args.1)}}")
            }
            Self::AppendText => {
                let text = argument()?;
                // A literal or a separate binding cannot change while the
                // destination is borrowed. Same-root reads and general
                // expressions still need an independent snapshot.
                let words = &parser.words.all[first_argument..parser.words.pos];
                let suffix = match words {
                    [word] if word.starts_with('"') => Some(word.clone()),
                    // An index must also be independent of the destination.
                    // Access through a shared list snapshot is safe when
                    // its root is distinct, even if the buffers alias.
                    [_, ..] if !words.contains(&parser.words.all[start]) => {
                        let reads = super::reads::Reads { scope, graph: &parser.declarations.typing.graph };
                        reads.text_piece(words)
                    }
                    _ => None,
                };
                if let Some(read) = suffix {
                    if let Some(trace) = &mut parser.trace {
                        trace.record(first_argument..parser.words.pos, &read);
                    }
                    if words.iter().any(|word| word == "[") {
                        // Preserve which index fails first.
                        format!("{{let suffix = {read}; String::push_str(&mut {place},suffix)}}")
                    } else {
                        format!("String::push_str(&mut {place},{read})")
                    }
                } else {
                    format!("{{let text = {text}; String::push_str(&mut {place},&text)}}")
                }
            }
        };
        parser.end_arguments()?;
        parser
            .declarations
            .typing
            .graph
            .remember(first, parser.words.pos, signature.output);
        Ok(if indices.is_empty() {
            code
        } else {
            format!("{{{indices}{code}}}")
        })
    }
}
