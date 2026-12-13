use super::{Parser, Result, Scope};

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
        parser.expect("(")?;
        let (indices, place) = parser.place(scope)?;
        // An argument may read or update the same place. Evaluate arguments in
        // source order before borrowing the destination for the final update.
        let mut argument = || {
            parser.expect(",")?;
            parser.expression(scope, 0)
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
                format!("{{let text = {text}; String::push_str(&mut {place},&text)}}")
            }
        };
        parser.end_arguments()?;
        Ok(if indices.is_empty() { code } else { format!("{{{indices}{code}}}") })
    }
}
