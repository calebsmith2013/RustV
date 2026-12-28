// SPDX-License-Identifier: GPL-3.0-only
//! Lend all token vectors to RustV together so forward references can
//! cross file boundaries. Convert only the final constants to host values.
use super::super::scanner::{
    rv_Constant as Constant, rv_ConstantResult, rv_fold_constants, rv_length_number,
    rv_length_plan, rv_scalar_constant, RvList, RvMap,
};
use super::{BTreeMap, Checked, Edits, Result, Source, Value, Values, Width};

fn decode(value: Constant) -> Value {
    match value {
        Constant::v_Integer(name, bits) => {
            let width = Width::named(&name).expect("checked integer type");
            Value::Integer(width.wrap(i128::from(bits)), width)
        }
        Constant::v_Single(x) => Value::Float(x),
        Constant::v_Double(x) => Value::Double(x),
        Constant::v_Flag(b) => Value::Bool(b),
        Constant::v_Quoted(s) => Value::Text(s.into()),
    }
}

fn encode(value: &Value) -> Constant {
    match value {
        Value::Integer(n, width) => {
            let mask = u64::MAX >> (64 - width.bits);
            Constant::v_Integer(width.name.to_owned(), *n as u64 & mask)
        }
        Value::Float(x) => Constant::v_Single(*x),
        Value::Double(x) => Constant::v_Double(*x),
        Value::Bool(b) => Constant::v_Flag(*b),
        Value::Text(s) => Constant::v_Quoted(s.to_string()),
    }
}

fn with_files<T>(sources: &mut [Source], read: impl FnOnce(RvList<RvList<String>>) -> T) -> T {
    let files = RvList::from_vec(
        sources
            .iter_mut()
            .map(|src| RvList::from_vec(std::mem::take(&mut src.words)))
            .collect(),
    );
    let result = read(files.clone());
    for (source, tokens) in sources.iter_mut().zip(files.into_vec()) {
        source.words = tokens.into_vec();
    }
    result
}

pub(super) fn resolve(sources: &mut [Source]) -> Checked<(Values, Edits)> {
    let result = with_files(sources, rv_fold_constants);
    let entries = match result {
        rv_ConstantResult::v_Values(entries) => entries.into_vec(),
        rv_ConstantResult::v_Failed(file, at, issue) => {
            return Err((file as usize, at as usize, issue))
        }
    };
    let mut values = Values::new();
    if entries.is_empty() {
        return Ok((values, Vec::new()));
    }
    let mut edits = vec![BTreeMap::new(); sources.len()];
    for item in entries {
        let def = item.p_source;
        let value = decode(item.p_value);
        edits[def.p_file as usize].insert(
            def.p_start as usize,
            (def.p_expr as usize, def.p_end as usize, value.literal()),
        );
        values.insert(item.p_name, value);
    }
    Ok((values, edits))
}

fn evaluate(words: &[String], values: &Values) -> Result<Constant> {
    let known = words
        .iter()
        .filter_map(|name| values.get(name).map(|value| (name.clone(), encode(value))))
        .collect::<BTreeMap<_, _>>();
    rv_scalar_constant(RvList::from_vec(words.to_vec()), RvMap::from(known))
}

pub(in super::super) fn scalar(words: &[String], values: &Values) -> Result<Value> {
    evaluate(words, values).map(decode)
}

pub(in super::super) fn array_length(words: &[String], values: &Values) -> Result<usize> {
    rv_length_number(evaluate(words, values)).map(|n| n as usize)
}

// Move untouched tokens once. Replacements retain the first source
// position of the expression. A nested edit consumed by an outer range
// has already been applied as part of that expression.
pub(in super::super) fn fold_arrays(sources: &mut [Source]) -> Checked<Values> {
    let values = super::fold(sources)?;
    let plan = with_files(sources, |files| {
        rv_length_plan(files, |name| values.get(&name).map(encode))
    }).map_err(|(file, at, issue)| (file as usize, at as usize, issue))?;
    for (source, edits) in sources.iter_mut().zip(plan.into_vec()) {
        let edits = edits.into_vec();
        if edits.is_empty() { continue; }
        let Source { mut words, starts } = std::mem::take(source);
        source.words.reserve(words.len());
        source.starts.reserve(starts.len());
        let mut cursor = 0;
        for (start, stop, replacement) in edits {
            let start = start as usize;
            if start < cursor { continue; }
            source.words.extend(words[cursor..start].iter_mut().map(std::mem::take));
            source.starts.extend_from_slice(&starts[cursor..start]);
            source.words.push(replacement);
            source.starts.push(starts[start]);
            cursor = stop as usize;
        }
        source.words.extend(words.into_iter().skip(cursor));
        source.starts.extend_from_slice(&starts[cursor..]);
    }
    Ok(values)
}
