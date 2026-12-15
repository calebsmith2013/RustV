# SPDX-License-Identifier: GPL-3.0-only
"""Finite value types including indirect generic arguments and mutual references."""
from itertools import product
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


def check(code, error=None, *, directory=False):
    source.write_text(code, encoding="utf-8")
    answers = []
    for stage in STAGES:
        result = subprocess.run(
            [stage, "check", "--lib", "--fast", "--json", work if directory else source],
            env=dict(os.environ, PATH=""), timeout=30, text=True, capture_output=True)
        assert result.returncode == int(error is not None), (code[:512], result)
        data = json.loads(result.stdout)
        assert data["ok"] == (error is None), (code[:512], data)
        if error:
            issue, = data["diagnostics"]
            assert error in issue["message"] and issue["help"], (code[:512], data)
            entry = issue["location"]
            name = code[entry["start"]:entry["end"]]
            assert name and name in issue["message"], data
        answers.append(data)
    assert all(row == answers[0] for row in answers), (code[:512], answers)


def storage_finite(choices):
    # Every declaration has just one field. Chase its size dependencies
    # for at most three hops. Any longer chain has a repeated node.
    for index in range(len(choices)):
        for _ in choices:
            index = choices[index]
            if index >= len(choices):
                break
        else:
            return False
    return True


with TemporaryDirectory(prefix="RustV recursive ") as folder:
    work = Path(folder)
    source = work / "lib.rv"
    program(work, ROOT / "tests/recursive_values.rv", "20 end\n")
    for code in [
        "enum Tree { End, More(list<Tree>) }",
        "struct Tree<T>(T key, map<text,Tree<T>> children);",
        "struct Node(fn(int) -> Node factory);",
        "struct Tree<T>(list<Branch<T>> kids); enum Branch<U> { More(Tree<U>), End(U) }",
        "type Rows<T> = list<T>; struct Tree(Rows<Tree> branch);",
        "struct Many<T>(list<T> a); struct One<T>(T x); struct Bag(One<Many<Bag>> a);",
        "struct Pair<A,B>(B x, list<A> y); struct Key(Pair<Key, int> child);",
        "struct Outer<T>(T v, list<Outer<T>> kids); struct Wrap<T>(Outer<T> rows);",
        "struct T(int n); struct Link<T>(T next);",
    ]:
        check(code)
    for code, error in [
        ("struct Ring(Ring self_ref);", "Ring -> Ring"),
        ("enum Tree { Leaf, Pair(Tree, Tree) }", "Tree -> Tree"),
        ("struct A(B b); enum B { End, Has(C) } type C = option<A>;", "A -> B -> C -> A"),
        ("struct A((int, result<A>) pair);", "A -> A"),
        ("type Value<T> = option<T>; struct X(Value<X> next);", "X -> X"),
        ("struct Wrap<T>(T x); struct Ring(Wrap<Wrap<Ring>> hidden);", "Ring -> Ring"),
        ("struct Pair<A,B>(B x, list<A> y); struct X(Pair<int,X> p);", "X -> X"),
        ("struct Pair<A,B>(B x, list<A> y); struct X(Pair<X,Pair<X,X>> p);", "X -> X"),
        ("struct A<T>(option<A<T>> next);", "A -> A"),
        ("struct Missing<T>(int n);", "unused type parameter T"),
        ("enum Empty<A,B> { End, Item(A) }", "unused type parameter B"),
        ("struct Tree<T>(list<Tree<T>> items);", "unused type parameter T"),
        ("struct A<T>(list<B<T>> kids); enum B<U> { End, Has(A<U>) }", "unused type parameter T"),
    ]:
        check(code, error)
    # A 1,024-slot chain exercises both directions of the worklist.
    chain = "".join(f"struct Link{i}<T>(Link{i+1}<T> value);\n" for i in range(1023))
    ring = "struct Ring(Link0<Ring> root);"
    check(chain + "struct Link1023<T>(list<T> values);" + ring)
    check(chain + "struct Link1023<T>(T value);" + ring, "Ring -> Ring")

    names = ["A", "B", "C"]
    types = [*names, "int", *(f"list<{t}>" for t in names)]
    for choices in product(range(len(types)), repeat=len(names)):
        code = "".join(f"struct {name}({types[index]} field);\n" for name, index in zip(names, choices))
        check(code, None if storage_finite(choices) else "recursive value has no finite size")

    (work / "data.rv").write_text(
        "module data; pub struct Pair<A, B>(A value, list<B> rows);\n")
    check("use local data as d; struct Chain(d.Pair<int, Chain> item);", directory=True)
    check("use local data as d; struct Chain(d.Pair<Chain, int> item);", "Chain -> Chain", directory=True)

print("343 layouts, generic chains, aliases, modules and recursive values passed")
