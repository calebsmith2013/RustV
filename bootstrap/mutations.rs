use super::{Parser, Place, Result, Scope};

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
                    [root, ..] if *root != parser.words.all[start] => scope
                        .simple_place(words)
                        .map(|source| format!("String::as_str(&{source})")),
                    _ => None,
                };
                if let Some(read) = suffix {
                    if let Some(trace) = &mut parser.trace {
                        trace.record(first_argument..parser.words.pos, &read);
                    }
                    format!("String::push_str(&mut {place},{read})")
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
