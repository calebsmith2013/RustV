# SPDX-License-Identifier: GPL-3.0-only
"""Read numeric IP literals in an embedded module using only the Rust standard library."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import STAGES, SUFFIX


SOURCE = """
use std url as address;

fn lookup(text raw, fn(text) -> option<address.Ip> parse) -> option<address.Ip> {
    return parse(raw);
}

fn canonical(text raw) -> option<text> {
    let ip = lookup(raw, address.ip)?;
    return some(ip.text);
}

fn version(text raw) -> option<int> {
    let ip = address.ip(raw)?;
    return some(ip.version);
}

fn octets(text raw) -> option<bytes> {
    let ip = address.ip(raw)?;
    return some(ip.octets);
}
"""

HOST = r"""
fn verify(raw: &str) {
    let expected = raw.parse::<std::net::IpAddr>().ok();
    let bytes: Option<Vec<u8>> = expected.map(|ip| match ip {
        std::net::IpAddr::V4(v) => v.octets().to_vec(),
        std::net::IpAddr::V6(v) => v.octets().to_vec(),
    });
    assert_eq!(rustv::rv_canonical(raw.into()), expected.map(|v| v.to_string()), "{raw:?}");
    assert_eq!(rustv::rv_version(raw.into()), expected.map(|v| if v.is_ipv4() { 4 } else { 6 }), "{raw:?}");
    assert_eq!(rustv::rv_octets(raw.into()).as_deref(), bytes.as_deref(), "{raw:?}");
}

fn main() {
    for first in 0..=255 {
        verify(&format!("{first}.0.2.17"));
        verify(&format!("{first:02X}00:0:0:0:0:0:0:1"));
    }
    for raw in ["", "::", "::1", "0.0.0.0", "255.255.255.255", "2001:0DB8::10:1",
                "::ffff:192.0.2.1", "192.0.2.01", " 192.0.2.1", "example.invalid",
                "192.0.2.1:80", "[2001:db8::1]", "fe80::1%dev0", "2001::db8::1", "雪"] {
        verify(raw);
    }
}
"""


def rejects(stage, source, output, item, expression):
    source.write_text("use std url as address;\n" + expression + "\n", encoding="utf-8")
    result = subprocess.run([stage, "emit-sync", source, "-o", output],
                            capture_output=True, text=True, timeout=30)
    assert result.returncode == 1, (stage, result)
    assert f"url.{item} is unavailable in synchronous modules" in result.stderr, result
    assert "only url.ip and url.Ip" in result.stderr, result
    return result.stderr


def main():
    with TemporaryDirectory(prefix="RustV numeric address ") as tmp:
        work = Path(tmp)
        source = work / "address.rv"
        output = work / "address.rs"
        previous = None
        for stage in STAGES:
            source.write_text(SOURCE, encoding="utf-8")
            subprocess.run([stage, "emit-sync", source, "-o", output], check=True, timeout=30)
            generated = output.read_text(encoding="utf-8")
            assert "pub mod url {" in generated and "pub fn rv_ip(" in generated
            assert "::url::Url" not in generated
            assert previous is None or generated == previous
            previous = generated
        output.write_text(previous + HOST, encoding="utf-8")
        executable = work / ("host" + SUFFIX)
        subprocess.run(["rustc", "--edition=2021", output, "-o", executable], check=True, timeout=90)
        subprocess.run([executable], check=True, timeout=30)

        for item in ["parse", "resolve", "host", "text", "scoped", "segment", "decode_segment"]:
            body = f"fn bad() {{ address.{item}(); }}"
            assert len({rejects(s, source, output, item, body) for s in STAGES}) == 1
        for item, body in [
            ("Value", "fn bad(list<address.Value> items) {}"),
            ("Value", "type Location = address.Value;"),
            ("Value", "fn bad() { let items = list<address.Value>(); }"),
            ("parse", "fn bad() { let read = address.parse; }"),
        ]:
            assert len({rejects(s, source, output, item, body) for s in STAGES}) == 1
    print("Checked synchronous numeric addresses and unsupported URL calls on all selected stages")


if __name__ == "__main__":
    main()
