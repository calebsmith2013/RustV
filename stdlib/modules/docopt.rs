// SPDX-License-Identifier: GPL-3.0-only
//! Parse usage strings without reading global argv, printing, or exiting.
use crate::cli::Diagnostic;
use ::docopt::{ArgvMap, Docopt, Value};
use rustv_std::RvList;
use std::sync::Arc;

pub type Matches = Arc<ArgvMap>;

pub async fn rv_parse(
    usage: String,
    args: RvList<String>,
    options_first: bool,
    version: Option<String>,
) -> Result<Matches, Diagnostic> {
    // Docopt skips argv[0]. RustV argument lists already exclude it.
    let argv = std::iter::once(String::new()).chain(args.elements());
    Docopt::new(usage)
        .and_then(|spec| {
            spec.argv(argv)
                .options_first(options_first)
                .version(version)
                .parse()
        })
        .map(Arc::new)
        .map_err(|error| Diagnostic {
            p_status: u64::from(error.fatal()),
            p_stderr: error.fatal(),
            p_message: format!("{error}\n"),
        })
}

pub async fn rv_flag(args: Matches, key: String) -> bool {
    args.get_bool(&key)
}

pub async fn rv_count(args: Matches, key: String) -> u64 {
    args.get_count(&key)
}

pub async fn rv_value(args: Matches, key: String) -> Option<String> {
    match args.find(&key) {
        Some(Value::Plain(value)) => value.clone(),
        _ => None,
    }
}

pub async fn rv_values(args: Matches, key: String) -> RvList<String> {
    RvList::new(args.get_vec(&key).into_iter().map(str::to_owned).collect())
}

pub async fn rv_number(args: Matches, key: String) -> Result<Option<u64>, String> {
    rv_value(args, key.clone())
        .await
        .map(|s| {
            s.parse()
                .map_err(|_| format!("Could not deserialize '{s}' to u64 for '{key}'."))
        })
        .transpose()
}
