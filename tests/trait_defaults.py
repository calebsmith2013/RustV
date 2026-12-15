# SPDX-License-Identifier: GPL-3.0-only
"""Trait bodies, dispatch and default method visibility across files."""
from pathlib import Path
from tempfile import TemporaryDirectory
import subprocess
import os

from module_examples import ROOT, STAGES, program, run

with TemporaryDirectory(prefix="RustV defaults ") as folder:
    work = Path(folder)
    source = ROOT / "tests/trait_defaults.rv"
    program(work, source, "£6 £pass 10\n")
    lib = work / "coupon"
    lib.mkdir()
    (lib / "rule.rv").write_text("""module rule;
pub trait Discount {
    fn cost(self) -> int;
    fn net(self, int less) -> int { self.cost() - less }
}
""")
    (lib / "ticket.rv").write_text("""module shop;
use local rule as r;
pub struct Ticket(int price);
trait Internal { fn hide(self) -> int { 0 } }
impl Internal for Ticket {}
impl r.Discount for Ticket { fn cost(self) -> int { self.price } }
""")
    main = lib / "main.rv"
    for stage in STAGES:
        main.write_text("""use local shop;
fn main() { print(int_text(shop.Ticket(9).net(less: 3))); }
""")
        subprocess.run([stage, "check", "--fast", lib], env=dict(os.environ, PATH=""), check=True)
        assert run(work, lib, stage) == "6\n"
        main.write_text("use local shop; fn main() { shop.Ticket(1).hide(); }")
        err = subprocess.run([stage, "check", "--fast", lib], text=True, capture_output=True)
        assert err.returncode and "private" in err.stderr, err
        for fragment, message in [
            ("trait T { fn a(self); fn b(self) {} } impl T for V {}", "missing method a"),
            ("trait T { fn a(self) -> int { false } }", "expected `int`, found `bool`"),
            ("trait T { fn a(self) -> int { self.missing() } }", "unknown method missing"),
            ("trait T { fn a(self) -> int { 3 } } impl T for V { fn a(self) -> text { \"a\" } }", "return type"),
            ("trait T { fn a(self) -> int { 3 } } impl T for V {} fn other() { let b: text = V().a(); }", "expected `text`, found `int`"),
            ("trait A { fn a(self) {} } trait B { fn a(self) {} } impl A for V {} impl B for V {} fn other() { V().a(); }", "ambiguous method"),
        ]:
            src = work / "invalid.rv"
            src.write_text("struct V(); " + fragment + "\nfn main() {}")
            for mode in ("check", "emit-module", "emit-sync"):
                command = [stage, mode, src]
                if mode != "check":
                    command.extend(["-o", work / "module.rs"])
                err = subprocess.run(command, env=dict(os.environ, PATH=""), text=True, capture_output=True, timeout=25)
                assert err.returncode and message in err.stderr, (fragment, message, err)
print("Trait method inheritance, overrides, generic calls and module visibility passed")
