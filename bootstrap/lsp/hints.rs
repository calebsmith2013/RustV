// SPDX-License-Identifier: GPL-3.0-only
//! Type hints are opt-in and share the standalone type reporter. Cache one
//! exact project snapshot so that an edit to a second file invalidates hints
//! even when the client did not bump the current document's version.
use super::{
    check,
    index::{Document, Index},
    json::{self, Value},
    protocol::{self, quote, Position},
    Result,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Hints {
    snapshot: String,
    types: BTreeMap<PathBuf, BTreeMap<usize, (usize, String)>>,
}

impl Hints {
    fn refresh(&mut self, index: &Index) -> Result<()> {
        let snapshot = check::encode(index)?;
        if self.snapshot == snapshot {
            return Ok(());
        }
        // Do not publish a previous type after an incomplete edit or a
        // crashed checker. A new snapshot gets a new isolated worker.
        self.types.clear();
        self.snapshot.clear();
        let result = check::run_snapshot(&snapshot, true)?;
        if !result.status.success() {
            self.snapshot = snapshot;
            return Ok(());
        }
        let report = json::parse(&result.stdout)?;
        for row in report.field("bindings")?.list()? {
            let path = PathBuf::from(row.field("path")?.text()?);
            let start = row.field("start")?.uint()?;
            let end = row.field("end")?.uint()?;
            let name = row.field("name")?.text()?;
            let ty = row.field("type")?.text()?;
            if index.files.get(&path).and_then(|d| d.text.get(start..end)) == Some(name) {
                self.types
                    .entry(path)
                    .or_default()
                    .insert(start, (end, ty.into()));
            }
        }
        self.snapshot = snapshot;
        Ok(())
    }

    pub fn lookup(&mut self, index: &Index, doc: &Document, token: usize) -> Option<&str> {
        let start = doc.starts.get(token)?;
        self.refresh(index).ok()?;
        let path = protocol::path(&doc.uri).ok()?;
        Some(&self.types.get(&path)?.get(start)?.1)
    }

    pub fn inlay(&mut self, index: &Index, doc: &Document, params: &Value) -> Result<String> {
        let range = params.field("range")?;
        let offset = |key| -> Result<usize> {
            Ok(doc
                .lines
                .offset(&doc.text, Position::read(range.field(key)?)?))
        };
        let start = offset("start")?;
        let end = offset("end")?;
        if start >= end {
            return Ok("[]".into());
        }
        self.refresh(index)?;
        let path = protocol::path(&doc.uri)?;
        let mut hints = vec![];
        if let Some(types) = self.types.get(&path) {
            for (at, ty) in types.values() {
                if (start..end).contains(at) {
                    let position = doc.lines.at(&doc.text, *at).json();
                    let label = quote(&format!(": {ty}"));
                    hints.push(format!(
                        r#"{{"position":{position},"label":{label},"kind":1}}"#
                    ));
                }
            }
        }
        Ok(format!("[{}]", hints.join(",")))
    }
}
