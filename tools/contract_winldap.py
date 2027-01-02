# SPDX-License-Identifier: GPL-3.0-only
"""Measure the separate directory kit with its offline session and Win64 tests."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

import contract_coverage as coverage

ROOT = Path(__file__).resolve().parents[1]
WINDOWS = "stdlib/windows/"
PREFIX = WINDOWS + "directory/"
CALENDAR = "core/time/civil_calendar.rv"
SYNC = ("rules", "policy_rules", "card_rules")
NATIVE = ("checks", "checks_contacts", "checks_exchange", "example", "lib", "policy", "winldap",
          "base", "card", "card_details", "card_file", "card_import", "card_review", "columns", "contact_batch",
          "details", "draft", "labels", "list_changes", "location", "names", "organization", "proposals", "review",
          "selection", "sheet")
SHARED = ("distinguished", "effective", "filetime", "language_priority", "merge", "tables", "text_index")
MODULES = {name: PREFIX + name + ".rv" for name in (*SYNC, *NATIVE)}
MODULES.update({name: WINDOWS + name + ".rv" for name in SHARED})
SOURCES = frozenset(MODULES.values())


# Offline checks exercise the full policy and contact logic through a
# scripted session. Keep the native transport and Userenv calls visible
# as unmeasured. New bodies need a test or an explicit platform decision.
NATIVE_SESSION = {PREFIX + "winldap.rv/" + name for name in (
    "Array.drop", "Attribute.drop", "Attributes.drop", "Ber.copy", "Cookie.drop",
    "Message.drop", "ReplyControls.drop", "RequestControl.drop", "Session.returned_fields",
    "Session.end_of_values",
    "Session.configure", "Session.connect", "Session.continuation", "Session.drop",
    "Session.entry", "Session.modify", "Session.modify_thumbnail", "Session.submit", "Session.paging", "Session.query", "strings",
)} | {PREFIX + "policy.rv/" + name for name in ("List.drop", "ids", "record")} | {
    WINDOWS + "effective.rv/read",
}
WIN64 = {PREFIX + name for name in (
    "example.rv/main", "lib.rv/Directory.open", "winldap.rv/modify_error", "winldap.rv/wide",
    "winldap.rv/multivalued",
)}


def selected(plan, target):
    if target not in ("host", "win64"):
        raise ValueError("unknown WinLDAP target")
    omitted = NATIVE_SESSION if target == "win64" else NATIVE_SESSION | WIN64
    return [key for key in plan["bodies"] if key not in omitted]


def validate(proof, plan):
    if not isinstance(proof, dict) or proof.get("source_id") != plan["source_id"]:
        raise ValueError("WinLDAP report has different inputs")
    targets = proof.get("targets")
    if not isinstance(targets, dict) or "host" not in targets:
        raise ValueError("missing host directory coverage")
    for target, hits in targets.items():
        if hits != selected(plan, target):
            raise ValueError(f"incomplete or unknown WinLDAP function coverage for {target}")
    return proof


def summary(plan):
    proof = plan.get("proof")
    if not proof:
        return "check separately with make check-winldap-coverage"
    return ", ".join(f"{name} {len(hits)}/{len(plan['bodies'])} functions reached"
                     for name, hits in sorted(proof["targets"].items()))


def inputs(root):
    # The calendar is still owned and measured by the ordinary SDK.
    yield root / CALENDAR
    for name in ("mk/winldap.mk", "mk/check/contracts.mk", "tools/contract_winldap.py", "tools/contract_coverage.py"):
        yield root / name


def catalog(root=ROOT):
    digest = hashlib.sha256()
    for path in sorted([*(root / name for name in SOURCES), *inputs(root)]):
        digest.update(path.relative_to(root).as_posix().encode() + b"\0")
        digest.update(hashlib.sha256(path.read_bytes()).digest())
    bodies = sorted(f"{file}/{name}" for file in SOURCES for name in coverage.definitions(root / file))
    if (len(set(bodies)) != len(bodies) or {key.rsplit("/", 1)[0] for key in bodies} != SOURCES
            or not (NATIVE_SESSION | WIN64).issubset(bodies)):
        raise ValueError("inconsistent WinLDAP source inventory")
    return dict(source_id=digest.hexdigest(), bodies=bodies)


def instrument(work, markers):
    # Each executable runs in its own working directory. Relative paths
    # also work when the target is executed under Wine.
    def probe(key):
        return (
            ' { static FIRST: ::std::sync::Once = ::std::sync::Once::new();'
            f' FIRST.call_once(|| {{ ::std::fs::File::create("hits/{markers[key]}")'
            '.expect("WinLDAP coverage marker"); }); }' + "\n"
        )

    for name in ("rules", *NATIVE, *SHARED):
        stems = SYNC if name == "rules" else (name,)
        paths = [ROOT / MODULES[stem] for stem in stems]
        symbols = {}
        for path in paths:
            for symbol in coverage.definitions(path):
                if symbol in symbols:
                    raise ValueError(f"ambiguous WinLDAP function {symbol}")
                symbols[symbol] = path.relative_to(ROOT).as_posix() + "/" + symbol
        target = work / (name + ".rs")
        if name == "rules":
            subprocess.run([ROOT / "build/rustv0", "emit-sync", "--export-runtime",
                            *paths, ROOT / CALENDAR, "-o", target], cwd=ROOT, check=True)
            code = coverage.instrument(target.read_text(encoding="utf-8"), symbols, probe)
        else:
            raw = subprocess.check_output([ROOT / "build/rustv-native", *paths], cwd=ROOT, encoding="utf-8")
            code = coverage.instrument_native(raw, symbols, probe)
        target.write_text(code, encoding="utf-8")


def measure(backend, linker, runner, windows):
    plan = catalog()
    markers = {key: str(i) for i, key in enumerate(plan["bodies"])}
    proof = dict(source_id=plan["source_id"], targets={})
    flags = [backend, "--edition=2024", "-D", "warnings", "-Coverflow-checks=yes"]
    with tempfile.TemporaryDirectory(dir=ROOT / "build", prefix=".winldap-tests-") as tmp:
        work = Path(tmp)
        instrument(work, markers)
        for target in (["host", "win64"] if windows else ["host"]):
            folder = work / target
            hits = folder / "hits"
            hits.mkdir(parents=True)
            compiler = flags.copy()
            command = []
            if target == "win64":
                compiler += ["--target=x86_64-pc-windows-gnu", "-Clinker=" + linker]
                command = [runner] if runner else []
            tests = folder / "checks.exe"
            subprocess.run([*compiler, "--test", work / "lib.rs", "-o", tests], check=True)
            subprocess.run([*command, tests], check=True, cwd=folder, timeout=240)
            if target == "win64":
                lib = folder / "librustv_winldap.rlib"
                example = folder / "example.exe"
                subprocess.run([*compiler, "--crate-name=rustv_winldap", "--crate-type=rlib",
                                work / "lib.rs", "-o", lib], check=True)
                subprocess.run([*compiler, "--extern", f"rustv_winldap={lib}",
                                work / "example.rs", "-o", example], check=True)
                # Invalid before the transport factory runs. No controller
                # or valid credentials are used by this check.
                result = subprocess.run([*command, example, "", "DC=example"], cwd=folder,
                                        capture_output=True, timeout=120)
                if result.returncode == 0 or b"Cannot open directory: Invalid" not in result.stderr:
                    raise ValueError(f"WinLDAP example did not reject invalid input: {result!r}")
            proof["targets"][target] = sorted(key for key, marker in markers.items() if (hits / marker).is_file())
            if missing := set(selected(plan, target)) - set(proof["targets"][target]):
                raise ValueError("WinLDAP functions not reached: " + ", ".join(sorted(missing)))
    return validate(proof, catalog())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--backend", default="rustc")
    parser.add_argument("--linker", default="x86_64-w64-mingw32-gcc")
    parser.add_argument("--runner", default="wine")
    parser.add_argument("--win64", action="store_true")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    proof = measure(args.backend, args.linker, args.runner, args.win64)
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile("w", dir=args.report.parent, delete=False) as output:
            json.dump(proof, output, sort_keys=True)
            output.write("\n")
        Path(output.name).replace(args.report)
    plan = catalog()
    for target, hits in proof["targets"].items():
        print(f"WinLDAP {target}: {len(hits)}/{len(plan['bodies'])} functions reached")
        print("Unmeasured", *(key.removeprefix(WINDOWS) for key in plan["bodies"] if key not in hits))
