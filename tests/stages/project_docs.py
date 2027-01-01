# SPDX-License-Identifier: GPL-3.0-only
"""Project references come from checked headers, without executing the project."""
from html.parser import HTMLParser
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

from module_examples import STAGES


class Page(HTMLParser):
    def __init__(self, html):
        super().__init__()
        self.targets, self.links = [], []
        self.active = []
        self.feed(html)
        self.close()
        assert len(set(self.targets)) == len(self.targets)
        assert set(self.links) <= set(self.targets), set(self.links) - set(self.targets)
        assert self.active == ["script"], self.active

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag in {"script", "img", "frame", "iframe", "object", "link"}:
            self.active.append(tag)
        assert not any(key.startswith("on") or key == "src" for key in attrs), attrs
        if "id" in attrs:
            self.targets.append(attrs["id"])
        if "href" in attrs:
            assert attrs["href"].startswith("#"), attrs
            self.links.append(attrs["href"][1:])


def exercise(driver, temp):
    base = temp / "orders & sales"
    base.mkdir()
    src = base / "src"
    src.mkdir()
    dep = temp / "shared"
    dep.mkdir()
    (dep / "lib.rv").write_text("fn from_dependency() -> int { 1 }")
    manifest = base / "RustV.toml"
    manifest.write_text('[package]\nname = "market"\n[dependencies]\nshared = "../shared"\n')
    lib = src / "lib.rv"
    lib.write_text("""// Return one order.
use local orders;
fn single() -> orders.Order { orders.Order(from_dependency()) }
fn main() {}
""")
    order = src / "order.rv"
    original = """// Orders for the week.
module orders;

// A record with <img src=x onerror=alert(1)> and </script> & HTML.
// Read `Order.total` before shipping.
pub copy struct Order(int price);

pub trait Priced {
    // Include an extra charge.
    fn total(self, int extra) -> int;
}

impl Priced for Order {
    fn total(self, int extra) -> int { self.price + extra }
}

impl Order {
    fn helper(self) -> int { self.price }

    // Adjust the price.
    pub fn scaled(self, int factor = 2) -> Order { Order(self.price * factor) }
}

// The shipment status.
pub enum Status<T> {
    // Waiting for the carrier.
    Waiting,
    Ready(T),
    Held { text reason },
}

pub type Shipment = Status<Order>;
pub const FIRST = 1;
struct Internal(int secret);
fn secret_fn() -> int { 42 }
"""
    order.write_text(original, encoding="utf-8")
    (src / "order_test.rv").write_text("fn test_only() -> bool { true }")
    (src / "extra.rv").write_text("""module orders;
pub fn first<T>(T x) -> T { x }
/// Preserve the spaces inside the default value.
pub fn title(text name = "raw  text") -> text { name }
""")
    # Separate files can contain empty impls and private declarations
    # that share a public parent through a local module alias.
    (src / "labels.rv").write_text("""// Shipping labels.
module labels;
pub trait Ready { fn ready(self) -> bool { true } }
""")
    rules = src / "rules.rv"
    rules.write_text("""module orders;
use local labels as tags;
pub trait Packed: tags.Ready {}
trait Hidden: tags.Ready {}
impl tags.Ready for Order {}
impl Packed for Order {}
impl Hidden for Order {}
impl tags.Ready for Internal {}
impl<T: ord> tags.Ready for Status<T> {}
""")
    out = base / ".rustv/doc/index.html"

    def run(*args, fail=None, cwd=base):
        result = subprocess.run([driver, "doc", *args], cwd=cwd, capture_output=True, encoding="utf-8", timeout=40)
        if fail:
            assert result.returncode and fail in result.stderr, (args, result)
        else:
            assert result.returncode == 0, (args, result.stderr)
        return result.stdout

    run("--check", fail="missing")
    assert not out.parent.exists()
    for args in [("--check", "--stdout"), ("--check", "--json"), ("-o",), ("--other",),
                 ("-o", "a", "--output", "b"), ("--stdout", "--output", "doc.html"),
                 ("--unexpected", "--help")]:
        run(*args, fail="usage:")
    assert "usage: rustv doc" in run("--private", "--help", "--unexpected")
    assert not (base / "doc.html").exists()
    data = json.loads(run("--json", cwd=src))
    assert data["project"] == "market" and data["format"] == "rustv-doc-v1"
    assert not out.parent.exists()
    assert data["modules"] == {"labels": "Shipping labels.", "orders": "Orders for the week."}
    entries = {s["qualified"]: s for s in data["items"]}
    assert {"single", "orders.Order", "orders.Order.price", "orders.Order.total", "orders.Priced.total",
            "orders.Order.scaled", "orders.Status", "orders.Status::Ready", "orders.Status::Held",
            "orders.Shipment", "orders.FIRST", "orders.first"} <= entries.keys(), entries.keys()
    assert entries["orders.title"]["params"] == ['text name = "raw  text"']
    assert "Preserve the spaces" in entries["orders.title"]["docs"]
    assert entries["orders.Order.scaled"]["params"] == ["int factor = 2"]
    assert entries["orders.Order.total"]["trait"] == "orders.Priced"
    assert entries["orders.Priced"]["implemented_by"] == ["orders.Order"]
    assert entries["orders.Order"]["implements"] == ["labels.Ready", "orders.Packed", "orders.Priced"]
    assert entries["labels.Ready"]["implemented_by"] == ["orders.Order", "orders.Status"]
    assert entries["labels.Ready"]["required_by"] == ["orders.Packed"]
    assert entries["orders.Packed"]["supertraits"] == ["labels.Ready"]
    assert entries["orders.Packed"]["implemented_by"] == ["orders.Order"]
    assert entries["orders.Status"]["implements"] == ["labels.Ready"]
    assert "orders.Hidden" not in str(data) and "orders.Internal" not in str(data)
    internal = {s["qualified"]: s for s in json.loads(run("--private", "--json"))["items"]}
    assert internal["labels.Ready"]["implemented_by"] == ["orders.Internal", "orders.Order", "orders.Status"]
    assert internal["labels.Ready"]["required_by"] == ["orders.Hidden", "orders.Packed"]
    assert "orders.Hidden" in internal["orders.Order"]["implements"]
    assert entries["orders.Order"]["line"] == 6 and entries["orders.Order"]["file"] == "src/order.rv"
    assert entries["orders.Status::Waiting"]["docs"] == "Waiting for the carrier."
    assert entries["orders.Status::Held"]["signature"] == "Held { text reason }"
    assert "helper" in run("--private", "--json") and "secret_fn" in run("--private", "--json")
    run(manifest)
    html = out.read_text(encoding="utf-8")
    page = Page(html)
    assert all(e["id"] in page.targets for e in entries.values())
    assert "orders.Order" in page.links and "orders.Order.total" in page.links, page.links
    ready = html.split('<article id="labels.Ready">', 1)[1].split("</article>", 1)[0]
    assert 'Implemented by <code><a href="#orders.Order">orders.Order</a>, ' in ready
    assert 'Required by <code><a href="#orders.Packed">' in ready
    packed = html.split('<article id="orders.Packed">', 1)[1].split("</article>", 1)[0]
    assert '<a href="#labels.Ready">tags.Ready</a>' in packed
    assert "orders.Hidden" not in html
    assert "&lt;img" in html and "&lt;/script&gt;" in html and "&amp; HTML" in html
    for fragment in ["secret_fn", "Internal", "from_dependency", "test_only", "fn main", str(temp)]:
        assert fragment not in html, fragment
    assert "Orders for the week." in html
    assert run("--stdout") == html
    run("--check")
    dest = temp / "ref.json"
    run("--json", "-o", dest)
    assert json.loads(dest.read_bytes()) == data
    run("--check", "--json", "-o", dest)
    # Removing a private impl leaves the public page current. Removing
    # a public empty impl changes both formats, even with no method edits.
    text = rules.read_text()
    rules.write_text(text.replace("impl Hidden for Order {}", ""))
    run("--check")
    run("--check", "--json", "-o", dest)
    rules.write_text(text.replace("impl Packed for Order {}", ""))
    run("--check", fail="out of date")
    run("--check", "--json", "-o", dest, fail="out of date")
    assert out.read_text() == html and json.loads(dest.read_bytes()) == data
    rules.write_text(text)
    # The output does not depend on absolute source locations.
    copy = temp / "other"
    shutil.copytree(base, copy, ignore=shutil.ignore_patterns(".rustv"))
    assert run("--stdout", copy) == html
    order.write_text(original.replace("Adjust the price.", "Change the price."))
    run("--check", fail="out of date")
    assert out.read_text() == html
    run()
    run("--check")
    assert "Change the price." in out.read_text()
    run("-o", order, fail="aliases source")
    run("-o", manifest, fail="aliases source")
    dest.write_text("keep")
    run("--json", "-o", dest, fail="not a RustV")
    assert dest.read_text() == "keep"
    link = temp / "link.html"
    try:
        link.symlink_to(out)
    except OSError:
        pass
    else:
        run("-o", link, fail="not a RustV")
    clean = out.read_bytes()
    order.write_text(original + "pub fn missing( {")
    run(fail="expected")
    assert out.read_bytes() == clean
    standalone = temp / "tags.rv"
    standalone.write_text("fn value(int n) -> int { n + 1 }")
    assert json.loads(run("--json", standalone))["items"][0]["qualified"] == "value"
    return html


with tempfile.TemporaryDirectory(prefix="RustV project API ") as tmp:
    pages = []
    for i, driver in enumerate(STAGES):
        temp = Path(tmp) / str(i)
        temp.mkdir()
        pages.append(exercise(driver, temp))
    assert len(set(pages)) == 1
print("Public and private project reference, local links, HTML escaping, JSON and stale output checks passed")
