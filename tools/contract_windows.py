# SPDX-License-Identifier: GPL-3.0-only
"""Measure public application tests against an independent Win64 library build."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

import contract_coverage as coverage
import contract_winldap

ROOT = Path(__file__).resolve().parents[1]
# Register individual modules independently of Make. The directory also
# holds the WinHTTP client and can contain still-unassigned native sources.
PUBLIC = (
    "accessibility", "affiliation", "appearance", "breaks", "calendar", "canonical", "changes", "clock", "collation",
    "configuration", "console", "desktop", "dialogs", "distinguished", "documents", "domain", "domain_profiles",
    "dpi", "encoding", "energy", "env_file", "env_schema", "env_session", "environment", "files", "filetime",
    "folders", "guid",
    "icalendar", "identity", "idn", "ini", "input", "intervals", "languages", "layout", "lists", "locale", "locations",
    "meetings", "memory", "monitors", "overlays", "package", "paper", "path_list", "paths", "policy", "power",
    "power_events", "process", "profile", "recurrence", "regional", "regions", "resources", "scenarios", "schedule",
    "settings", "storage", "system", "tables", "text_index", "timers", "timezone", "typography", "unicode",
    "version", "volume", "workplace", "zone_ids",
)
PRIVATE = (
    "domain_profile_changes", "domain_profile_file", "effective", "environment_edits", "environment_layer",
    "ini_bindings", "ini_edits",
    "language_priority", "merge", "optional", "overlay_graph", "registry", "template",
)
SOURCES = frozenset(f"stdlib/windows/{name}.rv" for name in ("lib", *PUBLIC, *PRIVATE))
CHECKS = ("checks", "env", "domains", "settings", "desktop", "international", "calendar", "data")
TARGET = "x86_64-pc-windows-gnu"
# Only deterministic checks belong here. Hardware, desktop, installed
# language data and optional Windows versions can affect other paths.
REQUIRED = frozenset("stdlib/windows/" + key for key in (
    "affiliation.rv/Report.compare", "calendar.rv/Date.in_zone", "canonical.rv/Name.from_extended",
    "clock.rv/Deadline.remaining_at", "clock.rv/Reading.from_ticks", "clock.rv/Reading.since",
    "configuration.rv/Context.preview", "desktop.rv/Notification.decode", "distinguished.rv/Name.changes_since",
    "documents.rv/IniEnvironment.refresh_typed", "documents.rv/Snapshot.capture", "documents.rv/Snapshot.refresh_free_busy",
    "domain.rv/DomainReference.compare", "domain_profile_changes.rv/Catalog.changes_since",
    "domain_profile_file.rv/Settings.refresh_typed", "domain_profiles.rv/Catalog.compare",
    "encoding.rv/Document.decode", "energy.rv/Plan.changes_since", "energy.rv/Plan.simulate",
    "env_file.rv/File.diagnose", "env_file.rv/File.render",
    "env_schema.rv/Schema.evaluate", "env_session.rv/Reload.accept_typed", "env_session.rv/Session.confirm",
    "environment.rv/Block.merge", "environment.rv/Persistent.impact", "environment_edits.rv/Block.apply_edits",
    "environment_layer.rv/Layer.compose", "icalendar.rv/FreeBusy.parse", "identity.rv/DirectoryIdentity.changes_since",
    "idn.rv/Name.parse", "ini_edits.rv/Review.resolve", "language_priority.rv/LanguagePriority.ranked",
    "meetings.rv/Request.suggest", "monitors.rv/Snapshot.restore", "overlay_graph.rv/Trace.diagnose",
    "paper.rv/Grid.plan", "policy.rv/Review.simulate", "power.rv/Snapshot.changes_since",
    "power.rv/Snapshot.simulate", "power_events.rv/Event.packet",
    "recurrence.rv/Series.intervals", "scenarios.rv/Schema.export_edits", "settings.rv/Inspection.simulate",
    "tables.rv/Review.resolve", "text_index.rv/Index.position", "timezone.rv/Zone.fixed",
    "version.rv/Info.parse", "workplace.rv/Device.from_readings",
))


def inputs(root):
    for name in ("mk/windows.mk", "tools/contract_windows.py", "tools/contract_winldap.py",
                 "tools/contract_coverage.py"):
        yield root / name
    for name in CHECKS:
        yield root / "tests/windows" / (name + ".rv")
    yield root / "tests/windows/resources.rc"


def catalog(root=ROOT):
    """A shared source gets no credit from a different kit."""
    digest = hashlib.sha256()
    for path in sorted([*(root / name for name in SOURCES), *inputs(root)]):
        digest.update(path.relative_to(root).as_posix().encode() + b"\0")
        digest.update(hashlib.sha256(path.read_bytes()).digest())
    bodies = sorted(f"{file}/{name}" for file in SOURCES for name in coverage.definitions(root / file))
    public = re.findall(r"^pub mod (\w+);", (root / "stdlib/windows/lib.rv").read_text(encoding="utf-8"), re.M)
    if (len(SOURCES) != 1 + len(PUBLIC) + len(PRIVATE)
            or public != list(PUBLIC) or not REQUIRED.issubset(bodies)
            or len(set(bodies)) != len(bodies)
            or {key.rsplit("/", 1)[0] for key in bodies} != SOURCES):
        raise ValueError("inconsistent native Windows source inventory")
    return dict(source_id=digest.hexdigest(), modules=list(PUBLIC), bodies=bodies,
                shared_with_winldap=sorted(SOURCES & contract_winldap.SOURCES))


def validate(proof, plan):
    if (not isinstance(proof, dict) or proof.get("source_id") != plan["source_id"]
            or proof.get("target") != TARGET):
        raise ValueError("native Windows report has different inputs or target")
    hits = proof.get("hits")
    if (not isinstance(hits, list) or not all(isinstance(item, str) for item in hits)
            or hits != sorted(set(hits)) or not REQUIRED <= set(hits) <= set(plan["bodies"])):
        raise ValueError("invalid or incomplete native Windows measurements")
    return proof


def summary(plan):
    proof = plan.get("proof")
    count = len(plan["bodies"])
    if proof:
        return f'{len(proof["hits"])}/{count} functions reached'
    return f"{count} unmeasured functions, check separately with make check-windows-coverage"


def measure(backend, linker, windres, runner):
    plan = catalog()
    markers = {key: str(i) for i, key in enumerate(plan["bodies"])}
    flags = [backend, "--edition=2024", "-D", "warnings", "-Coverflow-checks=yes",
             "--target=" + TARGET, "-Clinker=" + linker]

    def probe(key):
        # File creation and synchronization can both disturb the calling
        # thread's last Win32 error, including inside the error reader itself.
        return (
            ' { static FIRST: ::std::sync::Once = ::std::sync::Once::new();'
            ' let saved = unsafe { crate::GetLastError() };'
            f' FIRST.call_once(|| {{ ::std::fs::File::create("hits/{markers[key]}")'
            '.expect("native Windows coverage marker"); });'
            ' unsafe { crate::SetLastError(saved); } }\n'
        )

    def translate(path):
        return subprocess.check_output([ROOT / "build/rustv-native", path], cwd=ROOT, encoding="utf-8")

    with tempfile.TemporaryDirectory(dir=ROOT / "build", prefix=".win64-tests-") as tmp:
        work = Path(tmp)
        hits = work / "hits"
        hits.mkdir()
        for file in sorted(SOURCES):
            source = ROOT / file
            symbols = {name: file + "/" + name for name in coverage.definitions(source)}
            code = coverage.instrument_native(translate(source), symbols, probe)
            (work / (source.stem + ".rs")).write_text(code, encoding="utf-8")
        checks = work / "tests"
        checks.mkdir()
        for name in CHECKS:
            code = translate(ROOT / "tests/windows" / (name + ".rv"))
            (checks / (name + ".rs")).write_text(code, encoding="utf-8")
        library = work / "librustv_windows.rlib"
        tests = work / "checks.exe"
        resources = work / "resources.o"
        subprocess.run([windres, "-O", "coff", ROOT / "tests/windows/resources.rc", resources], check=True)
        subprocess.run([*flags, "--crate-name=rustv_windows", "--crate-type=rlib",
                        work / "lib.rs", "-o", library], check=True)
        subprocess.run([*flags, "--extern", f"rustv_windows={library}", "--test",
                        f"-Clink-arg={resources}", checks / "checks.rs", "-o", tests], check=True)
        subprocess.run([*([runner] if runner else []), tests], check=True, cwd=work, timeout=240)
        measured = sorted(key for key, marker in markers.items() if (hits / marker).is_file())
    return validate(dict(source_id=plan["source_id"], target=TARGET, hits=measured), catalog())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--backend", default="rustc")
    parser.add_argument("--linker", default="x86_64-w64-mingw32-gcc")
    parser.add_argument("--windres", default="x86_64-w64-mingw32-windres")
    parser.add_argument("--runner", default="wine")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    proof = measure(args.backend, args.linker, args.windres, args.runner)
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile("w", dir=args.report.parent, delete=False) as output:
            json.dump(proof, output, sort_keys=True)
            output.write("\n")
        Path(output.name).replace(args.report)
    print("Native Windows", summary(dict(catalog(), proof=proof)))
