// SPDX-License-Identifier: GPL-3.0-only
use super::{syntax, Parser, Place, Result, Scope};

impl Parser {
    // The current scope resolves the binding and the literal's width.
    pub(super) fn counter_arm(&self, scope: &Scope) -> bool {
        syntax::counter_update(
            self.words.all.clone(), self.words.pos, self.probes.is_some() || self.playground.is_some(),
            |name, literal| {
                let Some(&ty) = scope.bindings.ty(&name) else { return false };
                let Some((kind @ ("int" | "i64"), _)) = self.declarations.typing.graph.parts(ty)
                    else { return false };
                super::integer_value(&literal, false).is_ok_and(|(_, width)| width.name == kind)
            },
        )
    }
}

pub(super) struct Mutation(pub(super) syntax::rv_MutationCall);

impl Mutation {
    #[cfg(not(rv_scanner))]
    pub(super) fn named(name: &str) -> Option<Self> {
        syntax::rv_mutation_call(name.to_owned()).map(Self)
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
        let local = parser.words.pos == start + 1 && scope.local_list(&parser.words.all[start]);
        let code = syntax::rv_mutation_expression(self.0, indices, place, local, |append| {
            parser.expect(",")?;
            let at = parser.words.pos;
            let value = parser.expression(scope, 0)?;
            if let Some(ty) = expected.next() {
                parser.expect_expression(scope, at, ty);
            }
            if !append { return Ok((value, None, false)); }
            let end = parser.words.pos;
            let words = &parser.words.all;
            let (view, indexed) = syntax::append_input(words.clone(), start, at, end, || {
                let reads = super::reads::Reads { scope, graph: &parser.declarations.typing.graph };
                reads.text_piece(&words[at..end])
            });
            if let (Some(trace), Some(read)) = (&mut parser.trace, &view) {
                trace.record(at..end, read);
            }
            Ok((value, view, indexed))
        })?;
        parser.end_arguments()?;
        parser.declarations.typing.graph.remember(first, parser.words.pos, signature.output);
        Ok(code)
    }
}
