# SPDX-License-Identifier: GPL-3.0-only
"""Bound diagnostics across stages. No backend or SDK lookup can rescue a missed check."""
from pathlib import Path
import json
import os
import subprocess
from tempfile import TemporaryDirectory

from module_examples import STAGES

env = dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0")


def rejected(sources, *problems, sync=True):
    reports = set()
    destination = sources[0].with_suffix(".rs")
    snapshot = json.dumps([[str(p), p.read_text()] for p in sources])
    commands = [["check", *sources], ["emit-module", *sources, "-o", destination],
                ["lsp", "--check-snapshot"]]
    if sync:
        commands.append(["emit-sync", *sources, "-o", destination])
    for stage in STAGES:
        for args in commands:
            destination.write_text("previous")
            run = subprocess.run([stage, *args], env=env, capture_output=True, text=True,
                                 timeout=25, input=snapshot)
            assert run.returncode and not run.stdout, (stage, args, run)
            assert "panicked" not in run.stderr and "__rv_local" not in run.stderr, run.stderr
            assert destination.read_text() == "previous"
            for problem in problems:
                assert problem in run.stderr, (stage, args, problem, run.stderr)
            reports.add(run.stderr)
    assert len(reports) == 1, reports


with TemporaryDirectory(prefix="RustV obligations ") as folder:
    root = Path(folder)
    main = root / "main.rv"
    library = root / "types.rv"
    library.write_text("""module catalog;
pub trait Scored { fn score(self) -> int; }
pub struct Order(int price);
impl Order { pub fn score(self) -> int { self.price } }
pub struct Bundle<T: Scored>(T value);
pub enum Choice<T: Scored> { Nothing, Just(T) }
pub type Alias = Order;
pub fn total<T: Scored>(T value) -> int { value.score() }
""")
    main.write_text("""use local catalog as c;
fn main() {
    let n = c.total(c.Order(2));
    let b = c.Bundle(c.Order(3));
    let e = c.Choice::Just(c.Order(4));
    let empty: c.Choice<c.Alias> = c.Choice::Nothing;
    let frozen = c.total::<c.Alias>(c.Order(5));
}
""")
    rejected([main, library], "main.rv:3:23: error[E0277]", "catalog.Order: catalog.Scored",
             "main.rv:4:", "main.rv:5:", "main.rv:6:", "main.rv:7:", "types.rv:8:")
    main.write_text("""struct Plain(int n);
fn ordered<T: ord>(T value) {}
fn equal<T: eq>(T value) {}
fn numeric<T: number>(T value) {}
fn label<T: show>(T value) {}
fn sum<T: add>(T value) {}
fn main() {
    ordered([(4, 1.2)]);
    equal(some(Plain(42)));
    numeric(false);
    label([true]);
    sum(Plain(4));
}
""")
    rejected([main], "expected a totally ordered type, found `f32`",
             "the `eq` bound requires a comparable type, found `Plain`",
             "the `number` bound requires an integer or float", "interpolation requires text",
             "the `add` bound requires text or numbers")
    main.write_text("""trait Count { fn size(self) -> int; }
trait Label { fn label(self) -> text; }
struct Boxed<T>(T item);
struct Missing(int value);
impl<U: Label> Count for Boxed<U> { fn size(self) -> int { 1 } }
fn size<T: Count>(T item) -> int { item.size() }
fn main() { let wrong = size(Boxed(Missing(8))); }
""")
    rejected([main], "Missing: Label", "error[E0277]")
    main.write_text("""fn main() {
    show(Order(3));
    show(Wrapper(Order(4)));
    order([(4, "tea")]);
    check(some(Order(0)));
}
fn show<T: Scored>(T value) -> int { value.score() }
fn order<T: ord>(T value) {}
fn check<T: eq>(T value) {}
""")
    library.write_text("""trait Scored { fn score(self) -> int; }
eq struct Order(int price);
struct Wrapper<T: Scored>(T item);
impl<T: Scored> Scored for Wrapper<T> { fn score(self) -> int { self.item.score() } }
impl Scored for Order { fn score(self) -> int { self.price } }
""")
    for stage in STAGES:
        subprocess.run([stage, "emit-module", main, library, "-o", root / "accepted.rs"],
                       env=env, check=True, timeout=30)
        subprocess.run([stage, "check", main, library], check=True, timeout=60)
    library.write_text("""use std json;
json sparse struct Label<T>(T value, option<text> note);
""")
    main.write_text("""use std json;
fn store<T: json>(T data) -> result<text> { json.encode_record(data) }
fn main() -> result<unit> {
    print(store(Label(12, none()))?);
    ok(())
}
""")
    for stage in STAGES:
        for files in ([main, library], [library, main]):
            subprocess.run([stage, "check", "--fast", *files], env=env, check=True, timeout=30)
        subprocess.run([stage, "check", main, library], check=True, timeout=60)
    main.write_text("""use std json;
struct Unencoded(int id);
fn main() { let value = json.encode_record(Label(Unencoded(2), none())); }
""")
    rejected([main, library], "expected a JSON-compatible type, found `Unencoded`", sync=False)
print("Generic requirements agree on records, variants, aliases, containers and cross-file calls")
