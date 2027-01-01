// SPDX-License-Identifier: GPL-3.0-only
//! Project tuples and constructors into columns, keeping the row identity
//! across all their fields. A variant's payload is unconstrained on rows
//! testing other variants. Only the selected payload appears in a witness.
#[cfg(not(rv_scanner))]
use super::super::super::coverage::{pattern_gap, Axis, Decision};
use super::{Arm, Case, Declarations, Fields, Result};
#[cfg(not(rv_scanner))]
use super::Width;
#[cfg(rv_scanner)]
use super::syntax;
#[cfg(not(rv_scanner))]
use std::collections::BTreeSet;

pub(crate) struct Product {
    rows: Vec<Case>,
    fallback: Option<String>,
}

#[cfg(rv_scanner)]
fn correlated(case: &Case) -> bool {
    syntax::rv_coverage_correlated(case.clone())
}

#[cfg(not(rv_scanner))]
fn correlated(case: &Case) -> bool {
    match case.shape() {
        Case::Named(..) => true,
        Case::Positional(_, items) | Case::Tuple(items) => {
            items.len() > 1 || items.iter().any(correlated)
        }
        _ => false,
    }
}

pub(super) fn queue(
    declarations: &mut Declarations,
    pos: usize,
    arms: &[Arm],
    fallback: Option<String>,
) -> Result<()> {
    let rows = arms
        .iter()
        .filter(|arm| arm.guard.is_none())
        .flat_map(|arm| &arm.choices);
    if rows.clone().take(513).count() <= 512 && rows.clone().any(correlated) {
        declarations.product(
            pos,
            Product {
                rows: rows.cloned().collect(),
                fallback,
            },
        );
        return Ok(());
    }
    fallback.map_or(Ok(()), Err)
}

#[cfg(rv_scanner)]
impl Product {
    pub(crate) fn check(self, declarations: &Declarations) -> Result<()> {
        use syntax::{rv_ProductFields as Shape, rv_ProductTag, RvList};
        let rows = RvList::new(self.rows);
        let answer = syntax::rv_product_check(rows, 100_000, |owner| {
            let tags = declarations.pattern_tags(&owner)?;
            Some(RvList::new(tags.into_iter().map(|(name, fields)| {
                let shape = match fields {
                    Fields::Unit => Shape::v_Unit,
                    Fields::Positional(n) => Shape::v_Items(n as u64),
                    Fields::Named(keys) => Shape::v_Named(RvList::new(keys.into_iter().collect())),
                };
                rv_ProductTag { p_name: name, p_fields: shape }
            }).collect()))
        });
        answer.unwrap_or_else(|| self.fallback.map_or(Ok(()), Err))
    }
}

// Independent seed projection for building the first RustV compiler.
#[cfg(not(rv_scanner))]
impl Product {
    pub(crate) fn check(self, declarations: &Declarations) -> Result<()> {
        let mut matrix = Matrix {
            axes: vec![],
            declarations,
            cells: 65_536,
        };
        let rows = self.rows.iter().map(Some).collect::<Vec<_>>();
        if let Some(sample) = matrix.project(&rows) {
            match pattern_gap(matrix.axes, rows.len(), 100_000) {
                Decision::Covered => return Ok(()),
                Decision::Missing(path) => {
                    let missing = sample.show(&path);
                    return Err(format!("error[E0004]: pattern `{missing}` not covered. Add an unconditional arm for this case or a final _ arm"));
                }
                Decision::Unknown => (),
            }
        }
        self.fallback.map_or(Ok(()), Err)
    }
}

#[cfg(not(rv_scanner))]
enum Sample {
    Literal(String),
    Choice(usize, Vec<Sample>),
    Group(String, Vec<Sample>, &'static str),
}

#[cfg(not(rv_scanner))]
impl Sample {
    fn show(&self, path: &[u64]) -> String {
        match self {
            Self::Literal(text) => text.clone(),
            Self::Choice(axis, cases) => {
                cases[path.get(*axis).copied().unwrap_or(0) as usize].show(path)
            }
            Self::Group(open, items, close) => {
                let body = items
                    .iter()
                    .map(|item| item.show(path))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{open}{body}{close}")
            }
        }
    }
}

#[cfg(not(rv_scanner))]
struct Matrix<'a> {
    axes: Vec<Axis>,
    declarations: &'a Declarations,
    cells: usize,
}

#[cfg(not(rv_scanner))]
type Row<'a> = Option<&'a Case>;

#[cfg(not(rv_scanner))]
fn tag(case: &Case) -> Option<&str> {
    match case {
        Case::Unit(name) | Case::Named(name, ..) | Case::Positional(name, _) => Some(name),
        _ => None,
    }
}

#[cfg(not(rv_scanner))]
impl Matrix<'_> {
    fn axis(
        &mut self,
        size: usize,
        rows: &[Row<'_>],
        mut interval: impl FnMut(&Case) -> Option<(usize, usize)>,
    ) -> Option<usize> {
        let index = self.axes.len();
        if size == 0 || index >= 48 {
            return None;
        }
        let mut axis = Axis {
            size: size as u64,
            low: vec![],
            high: vec![],
        };
        for row in rows {
            let (lo, hi) = match row {
                Some(case) => interval(case)?,
                None => (0, size),
            };
            if lo >= hi || hi > size {
                return None;
            }
            axis.low.push(lo as u64);
            axis.high.push(hi as u64);
        }
        self.axes.push(axis);
        Some(index)
    }

    fn project(&mut self, input: &[Row<'_>]) -> Option<Sample> {
        self.cells = self.cells.checked_sub(input.len())?;
        let rows: Vec<_> = input
            .iter()
            .map(|row| row.map(Case::shape).filter(|c| !c.irrefutable()))
            .collect();
        let Some(first) = rows.iter().flatten().next() else {
            return Some(Sample::Literal("_".into()));
        };
        let family = first.family();
        if rows.iter().flatten().skip(1).any(|row| row.family() != family) {
            return None;
        }
        match first {
            Case::Bool(_) => {
                let index = self.axis(2, &rows, |case| {
                    let n = usize::from(matches!(case, Case::Bool(true)));
                    Some((n, n + 1))
                })?;
                Some(Sample::Choice(
                    index,
                    vec![
                        Sample::Literal("false".into()),
                        Sample::Literal("true".into()),
                    ],
                ))
            }
            Case::Tuple(fields) => {
                if rows
                    .iter()
                    .flatten()
                    .any(|row| !matches!(row, Case::Tuple(f) if f.len() == fields.len()))
                {
                    return None;
                }
                let items = self.positional(&rows, fields.len())?;
                Some(Sample::Group(
                    "(".into(),
                    items,
                    if fields.len() == 1 { ",)" } else { ")" },
                ))
            }
            Case::Integer { width, .. } => self.ranges(&rows, *width, false),
            Case::List(_) => self.ranges(&rows, Width::WORD, true),
            Case::Text(_) => {
                // Exact text literals cannot cover every string. It suffices
                // to test a fresh string. Every row covering it is a wildcard
                // here and therefore covers all the literal values too.
                let values: BTreeSet<_> = rows
                    .iter()
                    .flatten()
                    .filter_map(|c| {
                        if let Case::Text(s) = c {
                            Some(s.as_str())
                        } else {
                            None
                        }
                    })
                    .collect();
                let fresh = (0..=values.len())
                    .map(|n| format!("\"{}\"", "!".repeat(n)))
                    .find(|s| !values.contains(s.as_str()))?;
                let index = self.axis(2, &rows, |_| Some((1, 2)))?;
                Some(Sample::Choice(
                    index,
                    vec![Sample::Literal(fresh), Sample::Literal("_".into())],
                ))
            }
            _ => self.constructors(&rows, first),
        }
    }

    fn positional(&mut self, rows: &[Row<'_>], size: usize) -> Option<Vec<Sample>> {
        let mut fields = Vec::new();
        for i in 0..size {
            let column: Vec<_> = rows
                .iter()
                .map(|row| match row {
                    Some(Case::Tuple(items) | Case::Positional(_, items)) => items.get(i),
                    _ => None,
                })
                .collect();
            fields.push(self.project(&column)?);
        }
        Some(fields)
    }

    fn constructors(&mut self, rows: &[Row<'_>], first: &Case) -> Option<Sample> {
        let tags = match first.family().as_deref()? {
            "option" => vec![
                ("Option::None".into(), Fields::Unit),
                ("Option::Some".into(), Fields::Positional(1)),
            ],
            "result" => vec![
                ("Result::Ok".into(), Fields::Positional(1)),
                ("Result::Err".into(), Fields::Positional(1)),
            ],
            _ => {
                let source = tag(first)?.strip_prefix("rv_")?;
                self.declarations
                    .pattern_tags(source.split("::v_").next()?)?
            }
        };
        let index = self.axis(tags.len(), rows, |case| {
            let name = tag(case)?;
            let n = tags.iter().position(|(t, _)| t == name)?;
            Some((n, n + 1))
        })?;
        let mut choices = Vec::new();
        for (name, fields) in tags {
            self.cells = self.cells.checked_sub(rows.len())?;
            let sub: Vec<_> = rows
                .iter()
                .map(|row| row.filter(|case| tag(case) == Some(&name)))
                .collect();
            let label = match name.as_str() {
                "Option::None" => "none()".into(),
                "Option::Some" => "some".into(),
                "Result::Ok" => "ok".into(),
                "Result::Err" => "err".into(),
                _ => name.strip_prefix("rv_")?.replace("::v_", "::"),
            };
            choices.push(match fields {
                Fields::Unit => Sample::Literal(label),
                Fields::Positional(arity) => {
                    if sub
                        .iter()
                        .flatten()
                        .any(|row| !matches!(row, Case::Positional(_, f) if f.len() == arity))
                    {
                        return None;
                    }
                    Sample::Group(format!("{label}("), self.positional(&sub, arity)?, ")")
                }
                Fields::Named(fields) => {
                    let mut items = Vec::new();
                    for field in fields {
                        let column: Vec<_> = sub
                            .iter()
                            .map(|row| match row {
                                Some(Case::Named(_, entries, _)) => entries.get(&field),
                                _ => None,
                            })
                            .collect();
                        items.push(Sample::Group(
                            format!("{field}: "),
                            vec![self.project(&column)?],
                            "",
                        ));
                    }
                    Sample::Group(format!("{label}::{{"), items, "}")
                }
            });
        }
        Some(Sample::Choice(index, choices))
    }

    fn ranges(&mut self, rows: &[Row<'_>], width: Width, list: bool) -> Option<Sample> {
        let (lo, hi) = width.bounds();
        let bounds = |case: &Case| match case {
            Case::Integer { start, end, .. } => Some((*start, *end)),
            Case::List(items) => items.lengths(),
            _ => None,
        };
        let mut cuts = BTreeSet::from([lo, hi + 1]);
        for case in rows.iter().flatten() {
            let (start, end) = bounds(case)?;
            cuts.extend([start, end + 1]);
        }
        let mut points: Vec<_> = cuts.into_iter().collect();
        let index = self.axis(points.len() - 1, rows, |case| {
            let (start, end) = bounds(case)?;
            Some((
                points.binary_search(&start).ok()?,
                points.binary_search(&(end + 1)).ok()?,
            ))
        })?;
        points.pop();
        let mut items = Vec::new();
        for n in points {
            items.push(Sample::Literal(if list {
                if n > 128 {
                    return None;
                }
                format!("[{}]", vec!["_"; n as usize].join(", "))
            } else if width != Width::WORD {
                format!("{n}{}", width.name)
            } else {
                n.to_string()
            }));
        }
        Some(Sample::Choice(index, items))
    }
}
