# SPDX-License-Identifier: GPL-3.0-only
"""Run the local RustV dashboard in a private workspace with a real suite."""
from concurrent.futures import ThreadPoolExecutor
from html import unescape
from http.client import HTTPConnection
import json
from pathlib import Path
from queue import Queue
import re
import shutil
import subprocess
import sys
import tempfile
from threading import Thread
import time

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build/contracts"
LAB = BUILD / "test-lab"
LIMIT = str((1 << 64) - 1)


def verify_comparison(work):
    def suite(area, results):
        return dict(name=area + ".example", passed=False, source="sample.rv", calls=[],
                    cases=list(results), results={name: dict(passed=status, detail="")
                                                 for name, status in results.items() if status is not None})

    unusual = "test_<new>'&\"_" + "x" * 100
    current = dict(stage=2, trials=3, seed="42", seconds=1, missing=[], source_id="a" * 64,
                   stdlib=1, compiler=1, suites=[
                       suite("stdlib", {"same": True, "changed": True, unusual: False,
                                        "timeout": None, "extra": True}),
                       suite("compiler", {"changed": False, "shared": True})])
    # Reorder the suites and cases. Identically named cases in other
    # suites and incomplete results must never count as a fix.
    earlier = dict(current, stage=0, from_draw="0", source_id="b" * 64, suites=[
        suite("compiler", {"changed": False}),
        suite("stdlib", {unusual: True, "changed": False, "same": True, "timeout": False, "shared": False})])
    earlier["suites"][0]["results"]["changed"]["detail"] = "private baseline diagnostic"
    page = work / "build/contracts/index.html"
    saved = work / "build/contracts/last.json"
    source, baseline = work / "current.json", work / "earlier.json"

    def compare(prior, error=None):
        source.write_text(json.dumps(current), encoding="utf-8")
        baseline.write_text(json.dumps(prior), encoding="utf-8")
        if error:
            before = page.read_bytes(), saved.read_bytes()
        command = [LAB, "--export", source, "--baseline", baseline]
        run = subprocess.run(command, cwd=work, capture_output=True, timeout=45)
        if error:
            assert run.returncode and error in run.stderr, run
            assert before == (page.read_bytes(), saved.read_bytes())
            return
        assert not run.returncode, run.stderr
        assert json.loads(saved.read_text(encoding="utf-8"))["seed"] == current["seed"]
        return page.read_text(encoding="utf-8")

    html = compare(earlier)
    for expected in ("4 compared", "1 now failing", "1 now passing", "1 still failing",
                     "Current only · 2", "Baseline only · 2", "No current result · 1",
                     "RustV sources or tests differ.", "Compiler stage changed from 0 to 2.",
                     "Input settings differ.", "data-suite='stdlib.example' data-test-index='2'"):
        assert expected in html, expected
    assert "<new>" not in html and "private baseline diagnostic" not in html and "id='history'" not in html
    if "--browser" in sys.argv:
        (work / "comparison.html").write_text(html, encoding="utf-8")
    compare(dict(earlier, stage=3), b"Invalid run settings")
    assert "Input settings differ." not in compare(dict(current, seed="0042"))
    current.update(from_draw="01")
    assert "Input settings differ." not in compare(dict(current, from_draw="1"))
    current.update(from_draw=None, from_input="01")
    same = compare(dict(current, from_input="1", seed="10"))
    assert "Input settings differ." not in same and "3 consecutive inputs from 1" in same
    assert "Input settings differ." in compare(dict(current, from_input="0"))
    assert "Input settings differ." in compare(dict(current, from_input=None, from_draw="1"))
    current.update(replay=LIMIT, from_input=None)
    assert "Input settings differ." not in compare(dict(current, seed="10", trials=1))
    assert "Input settings differ." in compare(dict(current, replay=str(int(LIMIT) - 1)))
    html = compare(dict(current, suites=[suite("language", {"same": True})], source_id=None))
    assert "0 compared" in html and "Source comparison unavailable." in html
    assert "class='visit-case'" not in html

    # Compare successful property calls by suite and case. A reordering,
    # setup-only hit or legacy report lacking phase information is not a
    # change. An explicitly measured empty list can still lose coverage.
    def sampled(area, names):
        rows = suite(area, {name: True for name in names})
        rows.update(passed=True)
        for name, (count, calls) in names.items():
            result = rows["results"][name]
            result.update(inputs=count, hits=calls + ["setup_"+name])
            if name != "legacy":
                result.update(trial_hits=calls)
        return rows

    def trials(before):
        measured = sampled("stdlib", {
            "both": (3, ["bytes.len", "bytes.old<mark>'&" if before else "bytes.new"]),
            "lost": (2, ["core/bytes.rv/" + "long" * 40] if before else []),
            "added": (2, [] if before else ["bytes.at"]),
            "same": (1, ["one","two"] if before else ["two","one"]),
            "legacy": (2, ["unmeasured"] if before else ["legacy"]),
            "example": (0, []),
        })
        measured["name"] = "stdlib.bytes"
        measured["results"]["both"]["hits"].append("prep_before" if before else "prep_after")
        removed = sampled("compiler", {"orphan": (1, ["old"] if before else [])})
        # A failed test does not present a complete set of calls.
        failed = sampled("language", {"partial": (1, ["omit_me"] if before else [])})
        failed["passed"] = failed["results"]["partial"]["passed"] = False
        return [removed, failed, measured] if before else [measured, removed, failed]

    current.update(suites=trials(False), replay=None, from_draw="1", trials=3, seed=LIMIT, timeout=960)
    html = compare(dict(current, suites=trials(True)))
    changes = html.split("<details class='gaps comparison'>", 1)[1].split("</details>", 1)[0]
    assert "Trial coverage changed · 4/5" in changes and changes.count("class='case-diff'") == 4
    assert "bytes.old&lt;mark&gt;" in changes and "<mark>" not in html
    assert "missing trial measurements in one or both runs · 1" in changes
    assert "bytes.new" in changes and "bytes.at" in changes
    for ignored in ("prep_before", "prep_after", "bytes.len", "legacy", "omit_me", "setup_"):
        assert ignored not in changes, ignored
    if "--browser" in sys.argv:
        (work / "trial-changes.html").write_text(html, encoding="utf-8")
    # Duration belongs to the whole batch, even when one of its suites
    # fails. Archived suites remain visible without a partial rerun.
    assert "id='batch-times'" not in html
    old = current
    regex = sampled("stdlib", {"rule": (3, ["regex.compile"])})
    regex["name"] = "stdlib.regex"
    times = [dict(suites=["compiler.example"], milliseconds=0),
             dict(suites=["stdlib.bytes", "stdlib.regex"], milliseconds=61005),
             dict(suites=["language.example"], milliseconds=8)]
    current = dict(old, seconds=61.013, suites=[*old["suites"], regex], batch_times=times)
    timed = compare(old)
    assert "Batch times · 3 batches · Longest 1m 01.005s" in timed
    assert timed.index("1m 01.005s</strong>") < timed.index("0.008s</strong>") < timed.index("0.000s</strong>")
    assert "batch-failed'>1 failed" in timed and timed.count("class='batch-time'") == 3
    assert json.loads(saved.read_text(encoding="utf-8"))["batch_times"] == times
    if "--browser" in sys.argv:
        (work / "batch-times.html").write_text(timed, encoding="utf-8")
    for bad in [[], times[:-1], times + [times[0]], times + [dict(suites=[], milliseconds=0)],
                [dict(suites=["compiler.missing"], milliseconds=0), *times[1:]],
                [dict(times[0], milliseconds=1), *times[1:]]]:
        compare(dict(current, batch_times=bad), b"Invalid batch times.")
    current = old
    stable = compare(current)
    assert "Trial coverage changed · 0/5" in stable and "class='case-diff'" not in stable
    assert "id='select-changed'" not in stable

    # Equal hit counts can hide a switch between two paths. The current
    # gap was reached by a fixed example. The earlier one was never hit.
    path = "compiler/" + "generated" * 16 + ".rv"
    site = dict(line=10, block=3, column=13, arm=1, label="if false <mark>")
    other = dict(site, arm=0, label="if true")
    row = dict(name="compiler.choose", source=path, start=9, lines=3, hit=3, trial_lines=2,
               uncovered=[], example_lines=[12], branches=2, taken=2, trial_taken=1,
               unobserved=[], example_outcomes=[site])

    def coverage(item):
        return dict(functions=[item], missed=[], **{field: item[field] for field in
                    ("lines", "hit", "trial_lines", "branches", "taken", "trial_taken") if field in item})

    current["coverage"] = coverage(row)
    prior = dict(row, hit=2, taken=1, uncovered=[10], example_lines=[],
                 unobserved=[other], example_outcomes=[])
    earlier = dict(current, coverage=coverage(prior))
    compared = compare(earlier)
    assert "Trial locations changed · 1/1" in compared
    delta = compared.split("class='location-change'", 1)[1].split("</details>", 1)[0]
    lost, gained = delta.split("data-phase='current'", 1)
    assert "Baseline only" in lost and "Lines</b> 12" in lost and "10:13 if false &lt;mark&gt;" in lost
    assert "Current only" in gained and "Lines</b> 10" in gained and "10:13 if true" in gained
    assert "<mark>" not in compared
    if "--browser" in sys.argv:
        (work / "location-changes.html").write_text(compared, encoding="utf-8")
    assert "Trial locations changed · 0/1" in compare(current)
    assert "Trial locations changed" not in compare(dict(earlier, source_id="b"*64))
    assert "Trial locations changed" not in compare(dict(earlier, source_id=None))
    assert "Trial locations changed" not in compare(dict(earlier, coverage=coverage(dict(prior, start=8))))
    # A report with just trial lines must not imply unmeasured branch losses.
    legacy = dict(prior)
    del legacy["trial_taken"], legacy["example_outcomes"]
    partial = compare(dict(earlier, coverage=coverage(legacy)))
    delta = partial.split("class='location-change'", 1)[1].split("</details>", 1)[0]
    assert "Lines</b> 10" in delta and "Lines</b> 12" in delta and "Outcomes" not in delta
    # Changing the phase of a miss must not create a location change.
    setup = dict(row, hit=2, taken=1, uncovered=[12], example_lines=[],
                 unobserved=[site], example_outcomes=[])
    assert "Trial locations changed · 0/1" in compare(dict(earlier, coverage=coverage(setup)))


def verify_catalog_edits(work, original):
    def suite(name, cases, calls, properties):
        return dict(name=name, source="sample.rv", cases=cases, calls=calls, properties=properties)

    unsafe = 'test_<old>&"' + "x" * 125
    now = json.loads(original)
    now.update(source_id="c" * 64, suites=[
        suite("stdlib.bytes", ["new", "gains", "loses"], ["bytes.still", "bytes.new"], ["gains", "new"]),
        suite("stdlib.math", ["second", "first"], ["math.b", "math.a"], ["first"]),
        suite("stdlib.color", ["unselected"], [], []),
    ])
    then = [
        suite("stdlib.bytes", [unsafe, "gains", "loses"], ["bytes.old", "bytes.still"], ["loses"]),
        suite("stdlib.math", ["first", "second"], ["math.a", "math.b"], ["first"]),
        suite("stdlib.removed", ["archived"], [], []),
    ]
    for item in then:
        item.update(passed=True, results={case: dict(passed=True, detail="", inputs=int(case in item["properties"]))
                                          for case in item["cases"]})
    report = dict(now, source_id="d" * 64, seconds=1, trials=3, seed="42", stage=2, timeout=960, suites=then)
    source = work / "before-edits.json"
    source.write_text(json.dumps(report), encoding="utf-8")
    path = work / "catalog.json"
    path.write_text(json.dumps(now), encoding="utf-8")
    try:
        subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
        html = (work / "build/contracts/index.html").read_text(encoding="utf-8")
        changes = html.split("<details id='catalog-edits'>", 1)[1].split("</details>", 1)[0]
        assert changes.count("data-suite=") == 1 and "stdlib.bytes" in changes
        assert "stdlib.math" not in changes and "stdlib.removed" not in changes and "stdlib.color" not in changes
        assert "New suite" not in changes and "bytes.still" not in changes
        assert "test_&lt;old&gt;" in changes and "<old>" not in changes
        for label, name in (("Added tests", "new"), ("Added calls", "bytes.new"), ("Removed calls", "bytes.old"),
                            ("Now properties", "gains"), ("Now fixed examples", "loses")):
            assert f"<span>{label}</span><code>{name}</code></div>" in changes
        if "--browser" in sys.argv:
            (work / "catalog-edits.html").write_text(html, encoding="utf-8")
    finally:
        path.write_bytes(original)


def verify_review_command(work, original):
    """Keep unreviewed functions out of the synthetic verification run."""
    # Use just the reviewed names in a private, synthetic catalog. A real
    # run must supply its own matching source ID, cases and measurements.
    cases = {}
    compiler_names = set()
    math_names = set()
    for line in (ROOT / "tools/test_lab/checks.tsv").read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        _, suite, case, targets, _ = line.split("\t")
        names = targets.split()
        if any(name.startswith(("compiler.", "math.")) for name in names):
            cases.setdefault(suite, {})[case] = names
            compiler_names.update(name for name in names if name.startswith("compiler."))
            math_names.update(name for name in names if name.startswith("math."))
    assert len(compiler_names) > 1 and len(math_names) > 1
    # Keep one additional test outside the review manifest. A hit from a
    # listed test must not substitute for its own missing trial evidence.
    subject = next(s for s in cases if s.startswith("compiler."))
    target = next(iter(cases[subject].values()))[0]
    extra = "test_extra_compiler_call"
    assert extra not in cases[subject]
    cases[subject][extra] = [target]
    suites = []
    for suite, refs in cases.items():
        sites = {case: [dict(name=name, line=1) for name in names] for case, names in refs.items()}
        suites.append(dict(name=suite, source="demo.rv", cases=list(refs), properties=list(refs),
                           calls=sorted(set().union(*refs.values())), references=sites))
    # The scope is math, but a single check can also assert calls from
    # other modules. Test Lab validates the complete inventory first.
    library_names = {name for suite in suites for name in suite["calls"]
                     if not name.startswith(("compiler.", "kernel.", "lantern."))}
    catalog = dict(stage=2, trials=3, seed="42", source_id="c" * 64, compiler=len(compiler_names),
                   stdlib=len(library_names) + 1, missing=["math_other.limit"], suites=suites)
    frozen = work / "catalog.json"
    report = work / "review-fixture.json"
    page = work / "build/contracts/index.html"
    before = page.read_bytes() if page.exists() else None

    def progress(area, measured, success=True):
        command = [LAB, "--review-progress", area]
        if measured:
            command.append(report)
        result = subprocess.run(command, cwd=work, capture_output=True, text=True, timeout=45)
        assert (result.returncode == 0) == success, result
        assert (page.read_bytes() if page.exists() else None) == before
        return result.stdout + result.stderr

    def run(area, success, size=0):
        data = json.dumps(catalog).encode("utf-8")
        assert not size or size >= len(data)
        report.write_bytes(data.ljust(size, b" "))
        scopes = [area] if isinstance(area, str) else area
        result = subprocess.run([LAB, "--verify-checks", *scopes, report], cwd=work,
                                capture_output=True, text=True, timeout=45)
        assert (result.returncode == 0) == success, result
        assert (page.read_bytes() if page.exists() else None) == before
        return result.stdout + result.stderr

    try:
        catalog["boundary_inputs"] = []
        frozen.write_text(json.dumps(catalog), encoding="utf-8")
        # Derive the expected suites separately from the case rows above.
        # Include every cross-module review once, with no report or HTML output.
        for scopes, expected, error in (
            (["stdlib.math"], sorted(s["name"] for s in suites
                                     if any(name.startswith("math.") for name in s["calls"])), ""),
            (["compiler", "stdlib.math"], sorted(cases), ""),
            (["stdlib.math", "compiler"], sorted(cases), ""),
            (["stdlib.math", "stdlib.math"], [], "Duplicate area."),
            (["stdlib.math", "stdlib.math_missing"], [], "Unknown standard library module."),
            (["stdlib.math_other"], [], "No reviewed trial for math_other.limit"),
            ([], [], "Choose at least one area."),
        ):
            result = subprocess.run([LAB, "--suites-for", *scopes], cwd=work, capture_output=True,
                                    text=True, timeout=45)
            assert (result.returncode == 0) == (not error), result
            assert result.stdout.splitlines() == expected and error in result.stderr, result
            assert (page.read_bytes() if page.exists() else None) == before
        # This catalog has no kernel inventory. Preflight must name the
        # gap before reading a report, without replacing the saved page.
        result = subprocess.run([LAB, "--verify-catalog"], cwd=work, capture_output=True,
                                text=True, timeout=45)
        assert result.returncode and "Inconsistent kernel inventory." in result.stderr, result
        assert (page.read_bytes() if page.exists() else None) == before
        catalog["seconds"] = 0.1
        for suite in suites:
            suite["passed"] = True
            suite["results"] = {
                case: dict(passed=True, inputs=3, hits=names, trial_hits=names.copy(), detail="")
                for case, names in cases[suite["name"]].items()
            }
        def inputs(*flags, selected=suites, error=None):
            report.write_text(json.dumps(dict(catalog, suites=selected)), encoding="utf-8")
            result = subprocess.run([LAB, "--verify-inputs", *flags, report], cwd=work,
                                    capture_output=True, text=True, timeout=45)
            if error:
                assert result.returncode and error in result.stderr, result
            else:
                checked = sum(len(s["cases"]) for s in selected)
                reached = sum(len(sites) for s in selected for sites in s["references"].values())
                assert result.returncode == 0, result
                assert f"{checked} cases, {3 * checked} inputs, {reached} references reached" in result.stdout
            assert (page.read_bytes() if page.exists() else None) == before

        inputs()
        inputs("--focused", selected=suites[:1])
        inputs(selected=suites[:1], error="suite selection")
        inputs("--unknown", error="Usage")
        missing = subprocess.run([LAB, "--verify-inputs", "--focused"], cwd=work,
                                 capture_output=True, text=True, timeout=45)
        assert missing.returncode and "Usage" in missing.stderr, missing
        count = len(compiler_names)
        # An area review can be complete while an outcome ran only in
        # a fixed example. The focused compiler gate must name the gap.
        paths = [dict(name=name, source="compiler/demo.rv", start=i, lines=1, hit=1,
                      branches=2, taken=2, uncovered=[], unobserved=[], trial_lines=1,
                      trial_taken=2, example_lines=[], example_outcomes=[])
                 for i, name in enumerate(sorted(compiler_names), 1)]
        coverage = dict(lines=count, hit=count, branches=2 * count, taken=2 * count,
                        functions=paths, missed=[], trial_lines=count, trial_taken=2 * count)
        for gap in (False, True):
            if gap:
                paths[0].update(trial_taken=1, example_outcomes=[dict(line=1, block=0, arm=1)])
                coverage["trial_taken"] -= 1
            report.write_text(json.dumps(dict(catalog, coverage=coverage)), encoding="utf-8")
            result = subprocess.run([LAB, "--verify-compiler", report], cwd=work,
                                    capture_output=True, text=True, timeout=45)
            assert (result.returncode == 0) != gap, result
            if gap:
                assert paths[0]["name"] in result.stderr and "1 missed outcome" in result.stderr
            else:
                assert f"Compiler trials  {count}/{count} lines" in result.stdout
                selected = [s for s in suites if s["name"].startswith("compiler.")]
                calls = sum(len(sites) for s in selected for sites in s["references"].values())
                assert f"{calls} references reached during their trials" in result.stdout
                row = next(s for s in selected if s["name"] == subject)["results"][extra]
                row["trial_hits"] = []
                inputs("--focused", selected=selected, error=f"No trial hit for {target} in {subject}/{extra}")
                report.write_text(json.dumps(dict(catalog, coverage=coverage)), encoding="utf-8")
                denied = subprocess.run([LAB, "--verify-compiler", report], cwd=work,
                                        capture_output=True, text=True, timeout=45)
                assert denied.returncode and f"No trial hit for {target} in {subject}/{extra}" in denied.stderr, denied
                row["trial_hits"] = [target]
                report.write_text(json.dumps(dict(catalog, coverage=coverage)), encoding="utf-8")
            targets = [paths[0]["name"], paths[1]["name"]]
            measured = subprocess.run([LAB, "--verify-coverage", "compiler", *targets, report], cwd=work,
                                      capture_output=True, text=True, timeout=45)
            assert (measured.returncode == 0) != gap, measured
            if gap:
                assert targets[0] in measured.stderr and "1/2 outcomes" in measured.stderr
                assert targets[1] not in measured.stderr
            else:
                assert "2/2 functions" in measured.stdout and targets[1] in measured.stdout
            assert (page.read_bytes() if page.exists() else None) == before
        for args, message in [(["sdk", targets[0]], "Missing sdk coverage"),
                              (["compiler", targets[1], targets[1]], "distinct"),
                              (["compiler", "compiler.unknown"], "no measurement"),
                              (["unknown", targets[0]], "Choose compiler")]:
            result = subprocess.run([LAB, "--verify-coverage", *args, report], cwd=work,
                                    capture_output=True, text=True, timeout=45)
            assert result.returncode and message in result.stderr, result
            assert (page.read_bytes() if page.exists() else None) == before
        # JSON permits trailing whitespace. The same valid report must
        # pass at the exact byte limit and fail before decoding one byte over.
        limit = 32 * 1024 * 1024
        assert f"{count}/{count} functions" in run("compiler", True, limit)
        assert "file exceeds size limit" in run("compiler", False, limit + 1)
        assert "Choose compiler" in run("invalid", False)
        # A passing subset is useful for the area commands, but cannot
        # stand in for a complete run or two different compiler stages.
        for args, message in [([report], "Expected a full check"), ([report, report], "Supply one full report")]:
            result = subprocess.run([LAB, "--verify-full", *args], cwd=work,
                                    capture_output=True, text=True, timeout=45)
            assert result.returncode and message in result.stderr, result
            assert (page.read_bytes() if page.exists() else None) == before
        destination = work / "stage-review"
        previous = page.with_name("last.json")
        saved = previous.read_bytes() if previous.exists() else None
        for args, message in [([report] * 2, "Supply a full report"), ([report] * 3, "Expected a full check")]:
            result = subprocess.run([LAB, "--verify-stage-calls", *args], cwd=work,
                                    capture_output=True, text=True, timeout=45)
            assert result.returncode and message in result.stderr, result
            assert (page.read_bytes() if page.exists() else None) == before
            assert (previous.read_bytes() if previous.exists() else None) == saved
        for args, message in [([report] * 2, "Usage:"), ([report] * 3, "Expected a full check")]:
            result = subprocess.run([LAB, "--export-stages", destination, *args], cwd=work,
                                    capture_output=True, text=True, timeout=45)
            assert result.returncode and message in result.stderr, result
            assert not destination.exists()
            assert (page.read_bytes() if page.exists() else None) == before
            assert (previous.read_bytes() if previous.exists() else None) == saved
        # The opt-in comparison must check the selected trials and
        # preserve the ordinary export and most recent report.
        inputs = []
        for stage in (1, 2, 0):
            path = work / f"focus-{stage}.json"
            path.write_text(json.dumps(dict(catalog, stage=stage, suites=suites[:1])), encoding="utf-8")
            inputs.append(path)
        for args, message in [
            (["--verify-stage-calls", "--focused", *inputs[:2]], "Supply a focused report"),
            (["--export-stages", "--focused", destination, *inputs[:2]], "Usage:"),
            (["--export-stages", "--focused", destination, *inputs[:2], inputs[1]], "Duplicate stage 2"),
        ]:
            result = subprocess.run([LAB, *args], cwd=work, capture_output=True, text=True, timeout=45)
            assert result.returncode and message in result.stderr, result
            assert not destination.exists()
        for args in [["--verify-stage-calls", "--focused"], ["--export-stages", "--focused", destination]]:
            result = subprocess.run([LAB, *args, *inputs], cwd=work, capture_output=True, text=True, timeout=45)
            assert result.returncode == 0 and "in 1 suite with " in result.stdout, result
            assert (page.read_bytes() if page.exists() else None) == before
            assert (previous.read_bytes() if previous.exists() else None) == saved
        for name in ("stage-0.html", "stage-1.html", "index.html"):
            html = (destination / name).read_text(encoding="utf-8")
            assert "Focused comparison · 1 suite" in html
            assert "All three stages verified" not in html
            assert f"href='{name}' aria-current='page'" in html
        # Stage 1 reaches two suites' worth of extra helpers. The last
        # three pairs and their suite must be accessible beyond page one.
        destination = work / "difference-review"
        for path in inputs:
            stage = json.loads(path.read_text(encoding="utf-8"))["stage"]
            focused = json.loads(json.dumps(dict(catalog, stage=stage, suites=suites[:2])))
            if stage == 1:
                for suite, added in zip(focused["suites"], [
                    [f"helper.{i:02d}" for i in range(50)],
                    ["driver.start", "driver.stop", "driver.<end>'&"],
                ]):
                    result = suite["results"][suite["cases"][0]]
                    for field in ("hits", "trial_hits"):
                        result[field].extend(added)
            if stage in (1, 2):
                focused["timeout"] = 300 * stage
                suite = focused["suites"][0]
                result = suite["results"][suite["cases"][0]]
                if stage == 2:
                    for field in ("hits", "trial_hits"):
                        result[field].append("helper.00")
                # The two stages reached the same helper on different inputs.
                # Other differing helpers have no recorded input.
                result["first_inputs"] = [
                    (LIMIT if stage == 1 else "0") if key == "helper.00" else None
                    for key in result["trial_hits"]
                ]
            path.write_text(json.dumps(focused), encoding="utf-8")
        result = subprocess.run([LAB, "--verify-stage-calls", "--focused", *inputs], cwd=work,
                                capture_output=True, text=True, timeout=45)
        assert result.returncode and "And 41 more." in result.stderr, result
        assert "helper.11" in result.stderr and "helper.12" not in result.stderr
        result = subprocess.run([LAB, "--export-stages", "--focused", destination, *inputs], cwd=work,
                                capture_output=True, text=True, timeout=45)
        assert result.returncode == 0, result
        for name in ("stage-0.html", "stage-1.html", "index.html"):
            html = (destination / name).read_text(encoding="utf-8")
            assert "helper.49</code>" in html and "driver.stop</code>" in html
            assert "driver.&lt;end&gt;" in html and "driver.<end>" not in html
            assert "aria-label='Filter trial call differences'" in html
            assert html.count("class='stage-replay'") == 2
            assert f"data-stage='1' data-input='{LIMIT}'" in html
            assert "data-stage='2' data-input='0'" in html
        assert (page.read_bytes() if page.exists() else None) == before
        assert (previous.read_bytes() if previous.exists() else None) == saved
        math_result = run("stdlib.math", True).strip()
        assert f"{len(math_names)}/{len(math_names)} functions" in math_result
        compiler_result = run("compiler", True).strip()
        assert run(["stdlib.math", "compiler"], True).splitlines() == [math_result, compiler_result]
        assert "Duplicate area" in run(["compiler", "compiler"], False)
        assert "Unknown standard library module" in run(["compiler", "stdlib.mat"], False)
        total = len(math_names)
        summary = f"stdlib.math  {total} functions, {total} reviewed, {total} with input trials in every check"
        assert progress("stdlib.math", False).strip() == summary
        assert progress("stdlib.math", True).strip() == summary + f", {total} verified in this report"
        assert "Unknown standard library module" in progress("stdlib.mat", False, False)
        assert "Unknown standard library module" in run("stdlib.mat", False)
        # The diagnostic list is capped. Check the full library tally
        # even when the missing declaration lies beyond that list.
        missing = run("stdlib", False)
        assert f"{len(library_names)}/{len(library_names) + 1} functions" in missing, missing
        catalog["suites"] = [suite for suite in suites if suite["name"] != "stdlib.math_f32"]
        assert "stdlib.math_f32" in run("stdlib.math", False)
        mixed = run(["stdlib.math", "compiler"], False)
        assert "FAILED stdlib.math" in mixed and "stdlib.math_f32" in mixed and compiler_result in mixed
        catalog["suites"] = suites
        compiler = next(suite for suite in suites if suite["name"].startswith("compiler."))
        case = compiler["cases"][0]
        hits = compiler["results"][case]["trial_hits"]
        missed = next(name for name in hits if name.startswith("compiler."))
        hits.remove(missed)
        error = run("compiler", False)
        assert case in error and missed in error
        mixed = run(["stdlib.math", "compiler"], False)
        assert math_result in mixed and "FAILED compiler" in mixed and missed in mixed
        # No other hit, including another review of this name, can make
        # the missing case count toward completion.
        assert f", {count - 1} verified in this report" in progress("compiler", True)
        catalog["source_id"] = "a" * 64
        assert "current source" in run("compiler", False)
        assert "current source" in progress("compiler", True, False)
    finally:
        frozen.write_bytes(original)


def verify_safety_trials(work, original):
    """A hit in another case cannot complete a named safety check."""
    connect, execute = "postgres.connect", "postgres.execute"
    cases = {
        "test_postgres_authentication": ([connect], [connect]),
        "test_postgres_session": ([connect, execute], [connect]),
        "test_postgres_row_bounds": (["postgres.data_row", "postgres.columns"], []),
        "test_postgres_transactions": (["postgres.transaction", "postgres.query"], None),
        "test_another_case": ([execute], [execute]),
    }
    refs = {name: [dict(name=key, line=i) for key in names]
            for i, (name, (names, _)) in enumerate(cases.items(), 1)}
    calls = sorted({key for names, _ in cases.values() for key in names})
    suite = dict(name="stdlib.postgres", source="tests/contracts/stdlib/postgres.rv", cases=list(cases),
                 properties=list(cases), calls=calls, references=refs)
    catalog = dict(stage=2, trials=2, seed="42", source_id="b" * 64, compiler=0,
                   stdlib=len(calls), missing=[], boundary_inputs=["0"], suites=[suite])
    results = {}
    for name, (hits, trials) in cases.items():
        row = dict(passed=True, inputs=3, hits=hits, detail="")
        if trials is not None:
            row["trial_hits"] = trials
        results[name] = row
    shown = dict(catalog, seconds=1, suites=[dict(suite, passed=True, results=results)])
    source = work / "safety-trials.json"
    source.write_text(json.dumps(shown), encoding="utf-8")
    path = work / "catalog.json"
    path.write_text(json.dumps(catalog), encoding="utf-8")
    try:
        subprocess.run([LAB, "--export", source], cwd=work, check=True, capture_output=True, timeout=45)
        page = (work / "build/contracts/index.html").read_text(encoding="utf-8")
        data = json.loads(unescape(page.split("<div id='index-data' hidden>", 1)[1].split("</div>", 1)[0]))
        by_key = {entry["key"]: entry for entry in data["entries"]}
        assert by_key[connect]["topics"] == {
            "Security": dict(checks=2, generated=2, reached=2, verified=2)}
        assert by_key[execute]["topics"] == {
            "Security": dict(checks=1, generated=1, reached=0, verified=0)}
        assert by_key["postgres.columns"]["topics"] == {
            "Input": dict(checks=1, generated=1, reached=0, verified=0)}
        assert by_key["postgres.transaction"]["topics"] == {
            "Integrity": dict(checks=1, generated=1, reached=0, verified=0)}
        assert by_key[connect]["check_trials"] == 2 and by_key[connect]["measured_checks"] == 2
        assert by_key[execute]["execution"] == "trial" and by_key[execute]["safety"] == "passed"
        assert by_key[execute]["check_trials"] == 0 and by_key[execute]["measured_checks"] == 1
        assert by_key["postgres.transaction"]["measured_checks"] == 0
        assert by_key[connect]["area"] == "stdlib" and by_key[connect]["review"] == "verified"
        assert by_key[execute]["review"] == "generated"
        assert by_key["postgres.transaction"]["review"] == "generated"
        assert by_key["postgres.query"]["review"] == "generated"
        assert "suite-checks partial" in page and "missing trial hit for postgres.execute" in page
        # Preserve the original export. The same case-local gaps must
        # make the noninteractive command fail without writing a report.
        focused = subprocess.run([LAB, "--verify-suites", "stdlib.postgres", source],
                                 cwd=work, capture_output=True, text=True, timeout=45)
        assert focused.returncode and "missing trial hit for postgres.execute" in focused.stderr
        assert (work / "build/contracts/index.html").read_text(encoding="utf-8") == page
        if "--browser" in sys.argv:
            (work / "safety-trials.html").write_text(page, encoding="utf-8")
        # The report lacks phase data for transactions. Count only the
        # measured misses in the session and row tests.
        assert page.count("class='case-gap'") == 2
        assert "1 missed</b>" in page and "2 missed</b>" in page
        # Reach every suite entry but miss one in setup and one in an
        # empty case. Both links must keep their original case evidence.
        full = {name: dict(row, trial_hits=row["hits"]) for name, row in results.items()}
        full["test_postgres_session"] = results["test_postgres_session"]
        full["test_postgres_authentication"] = dict(passed=True, inputs=3, hits=[], trial_hits=[], detail="")
        run = dict(shown, suites=[dict(suite, passed=True, results=full)])
        source.write_text(json.dumps(run), encoding="utf-8")
        subprocess.run([LAB, "--export", source], cwd=work, check=True, capture_output=True, timeout=45)
        page = (work / "build/contracts/index.html").read_text(encoding="utf-8")
        assert page.count("class='case-gap'") == 2 and "class='call-gap'" not in page
        review = page.split("<details id='release-evidence'>", 1)[1].split("</details>", 1)[0]
        assert "Inputs per test" in review and "2 gaps" in review
        assert "No trial hit for postgres.connect" in review
        assert "No trial hit for postgres.execute" not in review
        assert "id='release-input-actions'" in review
        assert page.count("data-phase='missed'") == 2 and "0 reached" in page
        assert "id='case-review'" in page and "<li class='passed' data-fixed>" not in page
        if "--browser" in sys.argv:
            (work / "case-gaps.html").write_text(page, encoding="utf-8")
        # A property can fail before its first input or have no result.
        # Only a catalog with a property list can identify fixed examples.
        fixed = "test_postgres_transactions"
        missing = "test_postgres_authentication"
        early = "test_postgres_row_bounds"
        mixed = dict(suite, properties=[name for name in cases if name != fixed])
        partial = dict(results)
        del partial[missing]
        partial[early] = dict(passed=False, detail="setup failed")
        partial[fixed] = dict(passed=True, detail="")
        path.write_text(json.dumps(dict(catalog, suites=[mixed])), encoding="utf-8")
        run = dict(shown, suites=[dict(mixed, passed=False, results=partial)])
        source.write_text(json.dumps(run), encoding="utf-8")
        subprocess.run([LAB, "--export", source], cwd=work, check=True, capture_output=True, timeout=45)
        page = (work / "build/contracts/index.html").read_text(encoding="utf-8")
        data = json.loads(unescape(page.split("<div id='index-data' hidden>", 1)[1].split("</div>", 1)[0]))
        checks = {item["check"]: item for item in data["checks"]}
        assert checks[fixed]["plan"] == "fixed" and checks[fixed]["status"] == "passed"
        assert page.count("<li class='passed' data-fixed>") == 1
        assert "<li class='failed' data-fixed>" not in page and "<li data-fixed>" not in page
        assert checks[missing]["plan"] == "generated" and checks[missing]["status"] == "pending"
        assert checks[early]["plan"] == "generated" and checks[early]["status"] == "failed"
        assert not any(checks[key]["measured"] for key in (fixed, missing, early))
        if "--browser" in sys.argv:
            (work / "safety-plans.html").write_text(page, encoding="utf-8")
        # Keep the saved failure intact while reviewing today's catalog.
        output = work / "build/contracts"
        before = (output / "last.json").read_bytes()
        result = subprocess.run([LAB, "--export-catalog"], cwd=work, check=True,
                                capture_output=True, text=True, timeout=45)
        assert "build/contracts/catalog.html" in result.stdout
        unrun = (output / "catalog.html").read_text(encoding="utf-8")
        index = json.loads(unescape(unrun.split("<div id='index-data' hidden>", 1)[1].split("</div>", 1)[0]))
        assert index["source"] == "unrun" and "No recorded run" in unrun
        assert "id='release-evidence'" not in unrun
        assert {item["check"]: item["plan"] for item in index["checks"]} == {
            name: item["plan"] for name, item in checks.items()
        }
        assert all(item["status"] == "pending" and not item["measured"] for item in index["checks"])
        assert (output / "last.json").read_bytes() == before
        assert (output / "index.html").read_text(encoding="utf-8") == page
        if "--browser" in sys.argv:
            (work / "catalog.html").write_text(unrun, encoding="utf-8")
    finally:
        path.write_bytes(original)


def verify_file_edits(work, original):
    def suite(name, calls=()):
        path = f"tests/contracts/{name.replace('.', '/')}.rv"
        return dict(name=name, source=path, cases=["test_it"], calls=list(calls),
                    input_files=["tests/contracts/support.rv"])

    called = "compiler.read_token"
    current = [suite("compiler.direct", [called]), suite("compiler.indirect"),
               suite("stdlib.bytes"), suite("stdlib.untouched")]
    old = [dict(s) for s in current] + [suite("compiler.obsolete")]
    current[0]["input_files"] = [*current[0]["input_files"], "compiler/fresh.rv"]
    earlier = []
    for s in old:
        hits = [called] if s["name"].startswith("compiler.") else []
        row = dict(passed=True, hits=hits, inputs=7, trial_hits=hits, detail="")
        if hits:
            row["first_inputs"] = ["0" if s["name"] == "compiler.indirect" else LIMIT]
        earlier.append(dict(s, passed=True, results={"test_it": row}))
    unit = "compiler/reader.rv"
    changed_test = current[2]["source"]
    removed = old[-1]["source"]
    unusual = "core/" + "a" * 90 + "<new>&.rv"
    a, b = "a" * 64, "b" * 64
    before = {unit: a, changed_test: a, removed: a, "core/math.rv": a}
    after = {unit: b, changed_test: b, unusual: a, "core/math.rv": a, "compiler/fresh.rv": b}
    now = dict(suites=current, compiler=1, stdlib=1, missing=[], file_ids=after, source_id="c"*64,
               stage=2, seed="9", trials=7)
    fn = dict(name=called, source=unit, start=2, lines=1, hit=1, branches=0, taken=0,
              uncovered=[], unobserved=[])
    coverage = dict(lines=1, hit=1, branches=0, taken=0, missed=[], functions=[fn])
    saved = dict(now, source_id="d"*64, file_ids=before, suites=earlier, seconds=1,
                 timeout=950, coverage=coverage, from_draw="5")
    source = work / "changed-files.json"
    catalog = work / "catalog.json"
    output = work / "build/contracts/index.html"

    def export_report(report, valid=True):
        source.write_text(json.dumps(report), encoding="utf-8")
        result = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert (result.returncode == 0) == valid, result.stderr
        return output.read_text(encoding="utf-8")

    catalog.write_text(json.dumps(now), encoding="utf-8")
    try:
        # Same test and call lists. The two compiler tests share a hit,
        # but only one names the function in its source.
        html = export_report(saved)
        assert "<details id='catalog-edits'>" not in html
        rows = html.split("<details id='file-edits'>", 1)[1].split("</ul>", 1)[0]
        assert "5 files changed · 3 suggested suites" in rows
        assert rows.count("data-suite=") == 4 and rows.count("No suite identified") == 2
        assert "compiler.obsolete" not in rows and "core/math.rv" not in rows
        assert "&lt;new&gt;&amp;.rv" in rows and "<new>" not in rows
        for label in ("Added", "Edited", "Removed"):
            assert f"<span>{label}</span>" in rows
        if "--browser" in sys.argv:
            (work / "file-edits.html").write_text(html, encoding="utf-8")
        assert html.count("data-first-input='0'") == 1
        assert html.count(f"data-first-input='{LIMIT}'") == 2
        # Each hint belongs to one confirmed trial hit in a passing test.
        # A null slot means that the driver had no per-input information.
        def with_values(**changes):
            current_row = dict(earlier[0]["results"]["test_it"], **changes)
            revised = dict(earlier[0], results={"test_it": current_row})
            return dict(saved, suites=[revised, *earlier[1:]])

        for bad in ([], [None], ["1", "2"], ["-1"], [""], ["1'"], [str(1 << 64)]):
            assert export_report(with_values(first_inputs=bad), False) == html
        assert export_report(with_values(trial_hits=None), False) == html
        assert export_report(with_values(passed=False), False) == html
        assert export_report(dict(saved, from_draw=None, replay="2"), False) == html
        mixed = with_values(hits=[called, "compiler.more"], trial_hits=[called, "compiler.more"],
                            first_inputs=[LIMIT, None])
        combined = export_report(mixed)
        assert "compiler.more" in combined and combined.count("data-first-input=") == 3
        assert export_report(saved) == html
        # A report can contain every catalog input, including generated
        # tables, build recipes, archives, patches and certificate fixtures.
        inventory = json.loads(original)["file_ids"]
        assert "tests/contracts/stdlib/certs/peer.der" in inventory
        export_report(dict(saved, file_ids=inventory))
        for label in ("stdlib/modules/bindings.list", "stdlib/modules/command/bindings.list",
                      "native/system/linux.rv", "tools/native/lower.rv", "bootstrap/native_builder.rs"):
            moved = export_report(dict(saved, file_ids={**before, label: a}))
            assert label in moved and "6 files changed" in moved
        assert export_report(saved) == html
        for bad in ({}, {unit: "g"*64}, {unit: "a"*63}, {"core/../a.rv": a},
                    {"stdlib/modules/other/bindings.list": a}, {"stdlib/modules/command/extra.list": a},
                    {"native/elsewhere.rv": a}, {"native/system/../bad.rv": a},
                    {"native/system2/linux.rv": a}, {"native/system/linux.rs": a},
                    {"bootstrap/other.rs": a}, {"tools/native/lower.rs": a},
                    {"tools/unknown_build.rv": a}, {"tools/patches/other.patch": a},
                    {"stdlib/aws_lc_driver/extra.tar.xz": a}, {"stdlib/git_driver/other.txt": a},
                    {"tests/contracts/stdlib/certs/other.der": a}, {"tests/contracts/other/message.sig": a},
                    {"tools/native/nested/lower.rv": a},
                    {"/core/a.rv": a}, {"core/a\\b.rv": a}, {"core/a\nb.rv": a}):
            assert export_report(dict(saved, file_ids=bad), False) == html
        # An edited test and a new declaration can both be matched without prior measurements.
        unmeasured = export_report(dict(saved, coverage=None))
        assert "5 files changed · 2 suggested suites" in unmeasured
        legacy = export_report(dict(saved, file_ids=None))
        assert "Sources differ." in legacy and "<details id='file-edits'>" not in legacy
        support = dict(before, **{"tests/contracts/support.rv": a})
        assert "6 files changed · 4 suggested suites" in export_report(dict(saved, file_ids=support))
    finally:
        catalog.write_bytes(original)


def export(work):
    # Freeze the list across imports, then change it during the second
    # server run to exercise refresh and archived results.
    catalog = subprocess.check_output(
        [sys.executable, ROOT / "tools/contracts.py", "--list", "--json"], cwd=work, timeout=45)
    (work / "catalog.json").write_bytes(catalog)
    verify_comparison(work)
    verify_catalog_edits(work, catalog)
    verify_safety_trials(work, catalog)
    verify_review_command(work, catalog)
    verify_file_edits(work, catalog)
    fixture = json.loads(catalog)
    fixture["suites"] = [s for s in fixture["suites"] if s["name"] == "stdlib.bytes"]
    suite, = fixture["suites"]
    # This historical fixture paired trial hits at suite level.
    suite.pop("references")
    # Give this synthetic run one fixed example and some unrun properties.
    suite["properties"] = [suite["cases"][0], *suite["cases"][2:]]
    fixture["seconds"] = 0.01
    assert "bytes.concat" in suite["calls"]
    public = fixture["stdlib"] + fixture["sdk_exports"]
    fixture["library"] = dict(public=public, executed=public - 2,
                              helpers=2, observed=1, missing=["bytes.concat", "example.size"],
                              source_only=["core/example.rv/source_only"],
                              untouched=["core/example.rv/<b>hidden</b>"])
    fixture["kernel"] = dict(public=fixture["kernels"], executed=fixture["kernels"] - 1,
                             helpers=3, observed=2, missing=["kernel.example"],
                             untouched=["kernel._fixture"])
    fixture["lantern"] = dict(public=fixture["lantern_exports"], executed=fixture["lantern_exports"] - 1,
                              missing=["lantern.example"])
    fixture["sources"] = dict(total=20, executed=18, missing=["core/streams.rv/Output.write"],
                              unassigned=["core/<new>.rv/probe"], shared=["core/notes.rv/note_number"],
                              examples_only=["core/fixture.rv/<only>"])
    suite.update(passed=False, results={
        suite["cases"][0]: dict(passed=False, trial=LIMIT, inputs=86,
                                hits=["bytes.len", "core/example.rv/<tag>"],
                                detail="</pre><script>bad()</script> & '\""),
        suite["cases"][1]: dict(passed=True, trial=None, inputs=0, detail=""),
        suite["cases"][2]: dict(passed=True, trial=None, inputs=1, detail="")
    })
    source = work / "fixture.json"
    source.write_text(json.dumps(fixture), encoding="utf-8")
    subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
    page = work / "build/contracts/index.html"
    html = page.read_text(encoding="utf-8")
    # Compare the RustV draw preview to the runner's independent oracle.
    sys.path.insert(0, str(ROOT / "tools"))
    import contracts
    edges = contracts.trial_sequence(0, 0, None)
    assert fixture["boundary_inputs"] == list(edges)
    expected = contracts.trial_sequence(int(fixture["seed"]), fixture["trials"], None, 0)
    assert f"data-draws='{','.join(expected)}'" in html
    for bad in ([""], ["-1"], [str(1 << 64)], ["<em>"], ["0"] * 257):
        source.write_text(json.dumps({**fixture, "boundary_inputs": bad}), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"boundary input" in failed.stderr, failed
        assert page.read_text(encoding="utf-8") == html
    identity = fixture["source_id"]
    assert "<details id='catalog-edits'>" not in html
    assert f"title='{identity}'>{identity[:12]}</code>" in html and "Sources differ." not in html
    for invalid in ("", "a" * 63, "A" * 64, "f" * 65, "a" * 63 + "g"):
        source.write_text(json.dumps({**fixture, "source_id": invalid}), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"Invalid source identifier" in failed.stderr
        assert page.read_text(encoding="utf-8") == html
    for change in (dict(compiler=(1 << 64) - 1), dict(sdk_exports=(1 << 64) - 1),
                   dict(compiler=0, stdlib=0, sdk_exports=0, kernels=0,
                        lantern_exports=0, missing=["extra"])):
        source.write_text(json.dumps({**fixture, **change}), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"Invalid source inventory" in failed.stderr, (change, failed)
        assert page.read_text(encoding="utf-8") == html
    assert "<script>bad()" not in html and "&lt;script&gt;bad()&lt;/script&gt;" in html
    assert "core/example.rv/&lt;b&gt;hidden&lt;/b&gt;" in html
    assert "core/example.rv/source_only" in html
    assert "2 reached" in html and "core/example.rv/&lt;tag&gt;" in html
    assert "data-phase='recorded'" in html and "data-phase='direct'" in html
    assert "class='lookup' aria-haspopup='dialog'>core/example.rv/&lt;tag&gt;</button>" in html
    if "--browser" in sys.argv:
        (work / "legacy.html").write_text(html, encoding="utf-8")
    assert "18 of 20 RustV functions reached" in html and "1 without a probe" in html
    assert "core/&lt;new&gt;.rv/probe" in html and "core/notes.rv/note_number" in html
    assert "core/streams.rv/Output.write" in html and "Shared across targets" in html
    assert "87 property inputs" in html
    assert "data-kind='examples'" in html and "data-kind='properties'" in html
    assert "<small>Property</small>" in html and 'value="gaps">Trial gaps' in html
    assert "86 property inputs" in html and "1 property input" in html and "Fixed example" in html
    assert "Reached only by fixed examples" in html and "core/fixture.rv/&lt;only&gt;" in html
    assert "class='entries'" in html and "core/example.rv/<tag>" not in html
    entries = html.split("id='entry-coverage'>", 1)[1].split("</details>", 1)[0]
    assert "1 without a hit in selected suites · 3 outside the selection with no hit" in entries
    selected, outside = entries.split("<h3>No measured hit · outside the selection")
    assert ">bytes.concat</button>" in selected and ">example.size</button>" not in selected
    assert ">example.size</button>" in outside and ">bytes.concat</button>" not in outside
    assert ">kernel.example</button>" in outside and "kernel._fixture" in html
    assert "Kernel entries" in html and "data-area='kernel'" in html
    assert 'data-group="kernel"' in html
    assert "Lantern entries" in html and ">lantern.example</button>" in outside
    assert 'data-group="lantern"' in html and "data-area='lantern'" in html
    assert "data-timeout='180'" in html
    assert "data-trial='" + LIMIT + "'" in html and "data-state='failed'" in html
    assert "data-state='ready'" in html and "<style>" in html and "<script defer>" in html
    assert "src=" not in html and 'href="/lab.css"' not in html
    fixture["full_check"] = dict(passed=True, gaps=[])
    source.write_text(json.dumps(fixture), encoding="utf-8")
    failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
    assert failed.returncode and b"Inconsistent full check result" in failed.stderr
    assert page.read_text(encoding="utf-8") == html
    # Even if every case succeeds, the source counters must substantiate
    # a full pass. Keep the previous export on validation failure.
    original = suite["results"]
    suite.update(passed=True, results={case: dict(passed=True, inputs=1, trial=None, detail="")
                                        for case in suite["cases"]})
    source.write_text(json.dumps(fixture), encoding="utf-8")
    failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
    assert failed.returncode and b"Inconsistent full check result" in failed.stderr
    assert page.read_text(encoding="utf-8") == html
    suite.update(passed=False, results=original)
    fixture.pop("full_check")
    for draw in (dict(from_draw=""), dict(from_draw="-1"), dict(from_draw=str(1 << 64)),
                 dict(from_draw=LIMIT, trials=2), dict(from_draw="0", replay="1")):
        source.write_text(json.dumps({**fixture, **draw}), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"Invalid draw range" in failed.stderr
        assert page.read_text(encoding="utf-8") == html
    for limits in (dict(from_input="-1"), dict(from_input=""), dict(from_input=str(1 << 64)),
                   dict(from_input=LIMIT, trials=2), dict(from_input="0", replay="0"),
                   dict(from_input="0", from_draw="0")):
        source.write_text(json.dumps({**fixture, **limits}), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"Invalid consecutive input range" in failed.stderr
        assert page.read_text(encoding="utf-8") == html
    for seconds in (0, 3601):
        source.write_text(json.dumps({**fixture, "timeout": seconds}), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"Invalid run timeout" in failed.stderr
    for change, message in [
        (dict(cases=suite["cases"] * 2), b"Inconsistent suite results"),
        (dict(name="removed"), b"Inconsistent suite results"),
        (dict(properties=["test_missing"]), b"Invalid property list"),
        (dict(properties=suite["properties"] * 2), b"Invalid property list"),
        (dict(properties=suite["cases"]), b"Missing property inputs"),
        (dict(name="stdlib.9invalid"), b"Inconsistent suite results"),
        (dict(name="stdlib.<old>"), b"Inconsistent suite results"),
        (dict(results={**original, "extra": next(iter(original.values()))}), b"Unexpected test case"),
    ]:
        source.write_text(json.dumps({**fixture, "suites": [{**suite, **change}]}), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and message in failed.stderr
    # Updated reports distinguish setup from entries during the input loop.
    old = {k: v for k, v in suite.items() if k != "properties"}
    source.write_text(json.dumps({**fixture, "suites": [old]}), encoding="utf-8")
    subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
    assert "data-kind='unknown'" in page.read_text(encoding="utf-8")
    sample = suite["results"][suite["cases"][0]]
    sample["trial_hits"] = ["bytes.len"]
    fixture["sources"].update(unassigned=[], total=19, trial_executed=17)
    total = len(suite["calls"])
    missing = sorted(set(suite["calls"]) - {"bytes.len"})
    fixture["trial_calls"] = dict(total=total, executed=1, missing=missing)
    source.write_text(json.dumps(fixture), encoding="utf-8")
    subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
    html = page.read_text(encoding="utf-8")
    assert "18 of 19 RustV functions reached" in html and "17 during input trials" in html
    assert "Reached only outside input trials" in html
    assert f"1 of {total} reached during this suite’s input trials" in html
    assert f"1 of {total} named functions reached" in html
    assert "No trial hit in a suite naming these functions" in html
    assert html.count("class='call-gap'") == len(missing)
    for bad in [dict(executed=2), dict(total=total + 1), dict(missing=["bytes.len", *missing[1:]])]:
        changed = dict(fixture, trial_calls={**fixture["trial_calls"], **bad})
        source.write_text(json.dumps(changed), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"Invalid direct call trial coverage" in failed.stderr, failed
        assert page.read_text(encoding="utf-8") == html
    section = html.split("During input trials", 1)[1].split("</details>", 1)[0]
    inside, outside = section.split("Outside trials only", 1)
    assert "bytes.len" in inside and "example.rv" not in inside
    assert "bytes.len" not in outside and "core/example.rv/&lt;tag&gt;" in outside
    assert "data-phase='trial'" in inside and "data-phase='outside'" in outside
    if "--browser" in sys.argv:
        (work / "sampled.html").write_text(html, encoding="utf-8")
    verify_case_sites(work, source, page, fixture)
    # Continue testing the historical result and preserve it on failure.
    source.write_text(json.dumps(fixture), encoding="utf-8")
    subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
    assert page.read_text(encoding="utf-8") == html
    for count, inputs, names, error in [
        (17, (1 << 64) - 1, ["bytes.len"], b"Invalid trial hits"),
        (16, 86, ["bytes.len"], b"Invalid RustV trial coverage"),
        (19, 86, ["bytes.len"], b"Invalid RustV trial coverage"),
        (17, 86, ["bytes.len", "bytes.len"], b"Invalid trial hits"),
        (17, 86, ["bytes.other"], b"Invalid trial hits"),
        (17, 0, ["bytes.len"], b"Invalid trial hits"),
    ]:
        fixture["sources"]["trial_executed"] = count
        sample.update(trial_hits=names, inputs=inputs)
        source.write_text(json.dumps(fixture), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and error in failed.stderr, failed
        assert page.read_text(encoding="utf-8") == html
    fixture["sources"]["unassigned"] = ["core/<new>.rv/probe"]
    sample.update(trial_hits=["bytes.len"], inputs=86)
    for total in (0, 17, 19, 21, 1000000001):
        fixture["sources"]["total"] = total
        source.write_text(json.dumps(fixture), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"Invalid RustV source coverage" in failed.stderr, failed
        assert page.read_text(encoding="utf-8") == html
    fixture.pop("sources")
    fixture["library"]["observed"] = 3
    source.write_text(json.dumps(fixture), encoding="utf-8")
    failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
    assert failed.returncode and b"Invalid library coverage" in failed.stderr, failed
    assert page.read_text(encoding="utf-8") == html
    fixture.pop("library")
    fixture["kernel"]["executed"] += 1
    source.write_text(json.dumps(fixture), encoding="utf-8")
    failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
    assert failed.returncode and b"Invalid kernel coverage" in failed.stderr, failed
    assert page.read_text(encoding="utf-8") == html
    fixture.pop("kernel")
    fixture["lantern"]["executed"] += 1
    source.write_text(json.dumps(fixture), encoding="utf-8")
    failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
    assert failed.returncode and b"Invalid Lantern coverage" in failed.stderr, failed
    assert page.read_text(encoding="utf-8") == html
    fixture.pop("lantern")
    fixture.pop("lantern_exports")
    fixture["coverage"] = dict(lines=1, hit=2, branches=0, taken=0, missed=[])
    source.write_text(json.dumps(fixture), encoding="utf-8")
    failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
    assert failed.returncode and b"Invalid compiler coverage" in failed.stderr, failed
    assert page.read_text(encoding="utf-8") == html
    # A focused compiler run can reach just one arm on a shared line.
    site = dict(line=9, column=17, label="if false", block=0, arm=1)
    sample = dict(name="compiler.choose", source="compiler/example.rv", start=8, lines=3, hit=2,
                  trial_lines=1, branches=2, taken=1, uncovered=[11], unobserved=[site])
    coverage = dict(lines=3, hit=2, branches=2, taken=1, missed=[], functions=[sample])
    adapter = "stdlib/modules/net/socket_io.rv/WriteHalf.is_write_vectored"
    inventory = dict(total=2, executed=1, missing=[adapter], unassigned=[], shared=[], examples_only=[],
                     trial_executed=1, targets={})
    focused = dict(fixture, compiler=1, coverage=coverage, sources=inventory)
    source.write_text(json.dumps(focused), encoding="utf-8")
    subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
    html = page.read_text(encoding="utf-8")
    assert "1 partial" in html and "compiler/example.rv:8" in html
    assert "class='trial-summary'" not in html  # No per-trial outcome locations.
    assert "Gap counts use all recorded hits" in html and "value='trial-gaps'" not in html
    assert "class='review-trial-gaps'" not in html
    assert "Browse 1 source file" in html and "reached across all tests" in html
    assert "1 missed line</span><span>1 missed outcome" in html
    assert "data-lines='1' data-outcomes='1'" in html
    assert "9:17 if false" in html and "2/3 lines" in html and "1/2 outcomes" in html
    assert "<b>Missed lines</b> 11" in html and "1 line in input trials" in html
    if "--browser" in sys.argv:
        (work / "paths.html").write_text(html, encoding="utf-8")
    for bad in (dict(hit=3), dict(trial_lines=3), dict(uncovered=[7]), dict(unobserved=[]),
                dict(unobserved=[dict(site, column=0)]), dict(taken=0, unobserved=[site, site]),
                dict(lines=4, uncovered=[11, 12]), dict(name="other.choose")):
        changed = dict(focused, coverage=dict(coverage, functions=[dict(sample, **bad)]))
        source.write_text(json.dumps(changed), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"Invalid compiler coverage" in failed.stderr, failed
        assert page.read_text(encoding="utf-8") == html
    assert "Win64 source kit · Verification pending" in html
    assert "Android JNI source kit · Verification pending" in html
    mobile = focused["android_http"]
    kit = focused["winhttp"]
    key = kit["client"][0]
    proof = dict(mode="win64", source_id=kit["source_id"], stage=focused["stage"], seed=LIMIT, trials=2,
                 replay=None, from_input=str(int(LIMIT) - 1), from_draw=None, count=2,
                 hits=sorted(kit["client"] + kit["support"]), first_inputs=dict.fromkeys(kit["client"], LIMIT))
    for changed in (dict(mode="host"), dict(mode="other"), dict(stage=(proof["stage"] + 1) % 3),
                    dict(source_id="0"*64),
                    dict(count=1), dict(seed=str(1 << 64)), dict(hits=proof["hits"][:-1]),
                    dict(first_inputs={}), dict(first_inputs={**proof["first_inputs"], key: "0"}),
                    dict(first_inputs={**proof["first_inputs"], key: LIMIT+"x"})):
        invalid = dict(focused, winhttp=dict(kit, proof=dict(proof, **changed)))
        source.write_text(json.dumps(invalid), encoding="utf-8")
        result = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert result.returncode and b"Win64" in result.stderr, result
        assert page.read_text(encoding="utf-8") == html
    jvm = dict(proof, mode="jvm", source_id=mobile["source_id"],
               hits=sorted(mobile["client"] + mobile["support"]), first_inputs=dict.fromkeys(mobile["client"], LIMIT))
    for changed in (dict(mode="win64"), dict(mode="host"), dict(hits=jvm["hits"][1:]), dict(first_inputs={})):
        invalid = dict(focused, android_http=dict(mobile, proof=dict(jvm, **changed)))
        source.write_text(json.dumps(invalid), encoding="utf-8")
        result = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert result.returncode and b"Android JNI" in result.stderr, result
        assert page.read_text(encoding="utf-8") == html
    focused["android_http"] = dict(mobile, proof=jvm)
    focused["winhttp"] = dict(kit, proof=proof)
    # Current measured reports identify locations seen only outside trials.
    sample.update(example_lines=[10], trial_taken=0, example_outcomes=[dict(site, arm=0, label="if true")])
    coverage.update(trial_lines=1, trial_taken=0)
    source.write_text(json.dumps(focused), encoding="utf-8")
    subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
    html = page.read_text(encoding="utf-8")
    assert "Input trials reached 1/3 lines and 0/2 outcomes" in html
    assert "The bars exclude 1 native function with entry probes only." in html
    assert "Win64 source kit · 2 inputs passed" in html and f"--replay {LIMIT}" in html
    checklist = html.split("<details id='release-evidence'>", 1)[1].split("</details>", 1)[0]
    assert checklist.count("<li>") == 7
    assert "Inputs per test" in checklist
    assert "Release verification requires --sdk-coverage." in checklist
    assert checklist.count("Release verification requires boundary and generated inputs.") == 2
    assert "Expected a full check report." in checklist
    assert "Android JNI source kit · 2 inputs passed · Linux host JVM" in html
    assert f"--mode jvm --replay {LIMIT}" in html
    assert "aria-label='Lines reached' value='1' max='3'" in html
    assert "aria-label='Branch outcomes taken' value='0' max='2'" in html
    assert "aria-label='Functions with complete coverage' value='0' max='1'" in html
    assert "Outside trials only (1)" in html and "data-outside" in html
    assert "Lines reached only outside input trials</b> 10" in html and "9:17 if true" in html
    for changes, location in [({"trial_lines": 0}, {}), ({"trial_taken": 1}, {}),
                              ({}, {"trial_taken": 2}), ({}, {"example_lines": [11]}),
                              ({}, {"example_lines": []}), ({}, {"example_outcomes": [site]}),
                              ({}, {"example_outcomes": []}), ({}, {"trial_taken": None})]:
        invalid = dict(coverage, functions=[dict(sample, **location)], **changes)
        source.write_text(json.dumps(dict(focused, coverage=invalid)), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"Invalid compiler coverage" in failed.stderr, failed
        assert page.read_text(encoding="utf-8") == html
    if "--browser" in sys.argv:
        (work / "trials.html").write_text(html, encoding="utf-8")
    portable = [name for name in kit["client"] if "/lib.rv/" in name]
    simulation = dict(proof, mode="host", hits=sorted(portable + kit["support"]),
                      first_inputs=dict.fromkeys(portable, LIMIT))
    source.write_text(json.dumps(dict(focused, winhttp=dict(kit, proof=simulation))), encoding="utf-8")
    subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
    simulated = page.read_text(encoding="utf-8")
    assert f'Host simulation · {len(portable)}/{len(kit["client"])} client' in simulated
    assert "--mode host --replay" in simulated and "Win64 only" in simulated
    if "--browser" in sys.argv:
        (work / "winhttp-host.html").write_text(simulated, encoding="utf-8")
    focused["android_http"] = mobile
    focused["winhttp"] = kit
    focused.pop("sources")
    # The largest line gap is a function whose setup hit every line.
    # The largest branch gap belongs to a different function.
    partial = dict(sample, name="compiler.branch", trial_lines=2, example_lines=[])
    outside = dict(sample, name="compiler.setup", lines=5, hit=5, uncovered=[], trial_lines=2,
                   example_lines=[10, 11, 12], taken=2, trial_taken=2, unobserved=[], example_outcomes=[])
    full = dict(outside, name="compiler.all", lines=3, hit=3, trial_lines=3, example_lines=[])
    ranked = dict(coverage, lines=11, hit=10, trial_lines=7, branches=6, taken=5,
                  trial_taken=4, functions=[partial, outside, full])
    source.write_text(json.dumps(dict(focused, compiler=3, coverage=ranked)), encoding="utf-8")
    subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
    html = page.read_text(encoding="utf-8")
    assert "Missed in trials (2)" in html and "Full in trials (1)" in html
    assert "Compiler coverage by function · 1/3 complete in trials" in html
    assert "Review trial gaps (2)" in html
    assert "data-lines='3' data-outcomes='0'" in html and "data-lines='1' data-outcomes='2'" in html
    assert "reached during input trials" in html
    assert "1/3 complete</span><span>4 missed lines</span><span>2 missed outcomes" in html
    if "--browser" in sys.argv:
        (work / "ranking.html").write_text(html, encoding="utf-8")
        rows = [dict(full, name=f"compiler.fn{i:03d}") for i in range(100)]
        # A search for the shorter file name matches both. Choosing the
        # first file must filter by the exact path across every page.
        rows[-1]["source"] = "compiler/<nested>/compiler/example.rv"
        large = dict(coverage, lines=303, hit=302, trial_lines=302, branches=202,
                     taken=201, trial_taken=200, functions=[partial, *rows])
        # Put the only link to a runnable suite on the third page.
        # Searching must consult the filtered set across every page.
        paged = json.loads(json.dumps(dict(focused, compiler=101, coverage=large)))
        recorded = next(result for group in paged["suites"] for result in group["results"].values()
                        if "bytes.len" in result.get("trial_hits", []))
        recorded["hits"].append("compiler.fn099")
        recorded["trial_hits"].append("compiler.fn099")
        if "first_inputs" in recorded:
            recorded["first_inputs"].append(None)
        source.write_text(json.dumps(paged), encoding="utf-8")
        subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
        (work / "pages.html").write_bytes(page.read_bytes())
        assert b"Browse 2 source files" in page.read_bytes()
        assert b"compiler/<nested>" not in page.read_bytes()
    # The SDK and compiler can both report the same numeric block IDs.
    # Keep the two inventories and their trial evidence independent.
    entry = dict(sample, name="bytes.len", source="core/bytes.rv")
    sdk = dict(coverage, functions=[entry])
    detailed = dict(focused, stdlib=1, sdk_exports=0, lantern_exports=0, sdk_coverage=sdk,
                    library=dict(public=1, executed=1, helpers=0, observed=0, missing=[], untouched=[]),
                    lantern=dict(public=0, executed=0, missing=[]))
    source.write_text(json.dumps(detailed), encoding="utf-8")
    subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
    html = page.read_text(encoding="utf-8")
    assert "SDK coverage by function" in html and "data-sdk-coverage='true'" in html
    for prefix in ("path", "sdk-path"):
        assert html.count(f"id='{prefix}-search'") == 1
    for bad in (dict(lines=4), dict(trial_taken=2), dict(trial_lines=0), dict(functions=[sample]),
                dict(functions=[entry, entry]), dict(functions=[dict(entry, source="compiler/bytes.rv")]),
                *(dict(functions=[dict(entry, source=path)]) for path in (
                    "core/../bytes.rv", "core/bytes//value.rv", "core/./bytes.rv",
                    "core/bytes/.rv", "core/bytes\\value.rv", "core/bytes/value.txt.rv")),
                dict(functions=[dict(entry, example_lines=[11])])):
        source.write_text(json.dumps(dict(detailed, sdk_coverage={**sdk, **bad})), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"Invalid SDK coverage" in failed.stderr, failed
        assert page.read_text(encoding="utf-8") == html
    if "--browser" in sys.argv:
        (work / "sdk.html").write_text(html, encoding="utf-8")
    # One body can appear in the SDK and in direct source tests with
    # different sets of trial hits. Preserve both in the function dialog.
    nested = "core/raster/png/lengths.rv"
    helper = dict(entry, name=nested + "/length", source=nested)
    direct = dict(sdk, functions=[helper])
    other = dict(helper, trial_lines=2, example_lines=[])
    point = dict(detailed, direct_coverage=direct,
                 sdk_coverage=dict(sdk, functions=[other], trial_lines=2))
    source.write_text(json.dumps(point), encoding="utf-8")
    subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
    html = page.read_text(encoding="utf-8")
    assert "Direct source coverage by function" in html
    assert html.count("id='direct-path-search'") == 1
    assert html.count(f"data-key='{nested}/length'") == 2
    if "--browser" in sys.argv:
        (work / "direct.html").write_text(html, encoding="utf-8")
    for bad in (dict(lines=4), dict(trial_taken=2), dict(trial_lines=0), dict(functions=[entry]),
                dict(functions=[dict(helper, name="core/x.rv/length")]), dict(functions=[helper, helper]),
                dict(functions=[dict(helper, name=nested + "/")]), dict(functions=[sample]),
                dict(functions=[dict(helper, name=nested + "/x/y")])):
        source.write_text(json.dumps(dict(point, direct_coverage={**direct, **bad})), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"Invalid direct source" in failed.stderr, failed
        assert page.read_text(encoding="utf-8") == html
    # Kernel locations include SDL files as well as native code. Every
    # call runs in a trial, and an older export may omit this section.
    mix = dict(entry, name="kernel.mix", source="stdlib/sdl/src/audio.rv",
               trial_lines=2, trial_taken=1, example_lines=[], example_outcomes=[])
    bounds = dict(mix, name="kernel.native.fits", source="core/native/native_bounds.rv")
    paths = dict(lines=6, hit=4, trial_lines=4, branches=4, taken=2, trial_taken=2,
                 functions=[mix, bounds], missed=[])
    adapter = dict(public=1, executed=1, helpers=1, observed=1, missing=[], untouched=[])
    kernels = dict(point, kernels=1, kernel=adapter, kernel_coverage=paths)
    source.write_text(json.dumps(kernels), encoding="utf-8")
    subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
    html = page.read_text(encoding="utf-8")
    assert "Kernel coverage by function" in html and html.count("id='kernel-path-search'") == 1
    assert "stdlib/sdl/src/audio.rv:8" in html and "core/native/native_bounds.rv:8" in html
    if "--browser" in sys.argv:
        (work / "kernel.html").write_text(html, encoding="utf-8")
    for bad in (dict(lines=7), dict(trial_taken=1), dict(trial_lines=5), dict(functions=[mix]),
                dict(functions=[mix, mix]), dict(functions=[mix, entry]),
                dict(functions=[dict(mix, source="stdlib/audio.rv"), bounds]),
                dict(functions=[mix, dict(bounds, source=mix["source"])]),
                dict(functions=[mix, dict(bounds, name="kernel.native.")]),
                dict(functions=[mix, dict(bounds, name="kernel.native.x/y")]),
                dict(functions=[mix, dict(bounds, source="core/.rv")])):
        source.write_text(json.dumps(dict(kernels, kernel_coverage={**paths, **bad})), encoding="utf-8")
        failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert failed.returncode and b"Invalid kernel source" in failed.stderr, failed
        assert page.read_text(encoding="utf-8") == html
    # Counts can be individually valid but disagree on which helpers ran.
    wrong = dict(adapter, observed=0, untouched=["kernel.native.fits"])
    source.write_text(json.dumps(dict(kernels, kernel=wrong)), encoding="utf-8")
    failed = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
    assert failed.returncode and b"Invalid kernel source" in failed.stderr, failed
    assert page.read_text(encoding="utf-8") == html
    verify_full_trial_gate(work, source, page)
    # A previous report can predate both new inventory counts.
    fixture.pop("coverage")
    fixture.pop("kernels")
    fixture.pop("source_id")
    fixture.pop("file_ids")
    fixture["version"] = "old-version"
    fixture.pop("sdk_exports")
    fixture["stdlib"] = 42
    source.write_text(json.dumps(fixture), encoding="utf-8")
    subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, check=True, timeout=45)
    legacy = page.read_text(encoding="utf-8")
    assert "Direct calls" in legacy and "class='metric rose'" not in legacy
    assert "predates source tracking" in legacy and "42 std" in legacy
    assert "data-version='old-version'" in legacy


def verify_case_sites(work, source, page, fixture):
    suite, = fixture["suites"]
    first, second = suite["cases"][:2]
    site = dict(name="bytes.len", line=18)
    refs = {key: [] for key in suite["cases"]}
    refs[first] = [site]
    refs[second] = [dict(site, line=56, helper="helper<'&>")]

    def render(sites, message=None, sources=None):
        updated = dict(fixture, suites=[dict(suite, references=sites)])
        if sources is not None:
            updated["sources"] = sources
        source.write_text(json.dumps(updated), encoding="utf-8")
        before = page.read_bytes()
        result = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        if message:
            assert result.returncode and message in result.stderr, result
            assert page.read_bytes() == before
        else:
            assert result.returncode == 0, result.stderr

    render(refs)
    html = page.read_text(encoding="utf-8")
    assert "No trial hit in a test referencing these functions" in html
    assert "reached during trials by a test that references them" in html
    assert "data-line='18'" in html and "helper<'&>" not in html
    if "--browser" in sys.argv:
        (work / "linked.html").write_text(html, encoding="utf-8")
    # Shared bodies have distinct keys for the SDK and a linked copy.
    # Preserve the identity key only when that copy actually exists.
    body = "core/bytes.rv/len"
    outside = "core/fixture.rv/<only>"
    missing = "core/streams.rv/Output.write"
    targets = {body: ["bytes.len", body], outside: ["core/example.rv/<tag>"], missing: ["io.write"]}
    sources = dict(fixture["sources"], shared=[body], targets=targets)
    render(refs, sources=sources)
    html = page.read_text(encoding="utf-8")
    assert "class='source-targets'" in html and f">{body}</button>" in html
    assert f"<span>{missing}</span>" in html and f">{missing}</button>" not in html
    assert "core/fixture.rv/&lt;only&gt;" in html and "<tag>" not in html
    if "--browser" in sys.argv:
        (work / "targets.html").write_text(html, encoding="utf-8")
    # The raw HTML must include every entry even when browser paging is off.
    extra = [f"core/demo.rv/entry{i:03}" for i in range(102)]
    render(refs, sources=dict(sources, missing=extra + [missing], total=sources["total"] + len(extra)))
    html = page.read_text(encoding="utf-8")
    assert "id='source-search'" in html and "id='source-clear'" in html
    assert html.count(">core/demo.rv/entry") == len(extra) and ">io.write</button>" in html
    if "--browser" in sys.argv:
        (work / "source-pages.html").write_text(html, encoding="utf-8")
    for changes in ({body: []}, {body: ["bytes.len"]}, {body: ["bytes.len"] * 2},
                    {missing: [""]}, {missing: ["bytes.len"]}, {"not.listed": ["other.name"]}):
        render(refs, b"Invalid RustV source targets", dict(sources, targets={**targets, **changes}))
    # Only the second case has a reference but only the first hit bytes.len.
    render({**refs, first: []}, b"Invalid direct call trial coverage")
    for invalid in [{}, dict(refs, unknown=[]), {**refs, first: [site, site]},
                    *({**refs, first: [dict(site, **change)]} for change in
                      [dict(line=0), dict(line=1 << 63), dict(name="other.len"), dict(helper="")])]:
        render(invalid, b"Invalid test references")


def verify_full_trial_gate(work, source, page):
    # Every function ran during trials, but a separate example supplied
    # the last line and outcome. Only an older full check could pass.
    names = ["compiler.choose", "bytes.len", "kernel.native.load", "lantern.example"]
    row = dict(passed=True, inputs=23, hits=names, trial_hits=names, detail="")
    suite = dict(name="compiler.example", source="tests/contracts/compiler/example.rv",
                 calls=names, cases=["test_choose"], properties=["test_choose"],
                 results=dict(test_choose=row), passed=True)
    entry = dict(public=1, executed=1, missing=[])
    library = dict(entry, helpers=0, observed=0, untouched=[])
    check = dict(passed=True, gaps=[])
    item = dict(name="compiler.choose", source="compiler/example.rv", start=8,
                lines=2, hit=2, branches=2, taken=2, uncovered=[], unobserved=[])
    coverage = dict(lines=2, hit=2, branches=2, taken=2, missed=[], functions=[item])
    report = dict(stage=1, trials=1, seed=LIMIT, seconds=1, missing=[], suites=[suite],
                  compiler=1, kernels=1, stdlib=1, lantern_exports=1, full_check=check,
                  coverage=coverage, kernel=library, library=library, lantern=entry,
                  trial_calls=dict(total=4, executed=4, missing=[]),
                  sources=dict(total=4, executed=4, trial_executed=4, missing=[],
                               examples_only=[], shared=[], unassigned=[]))

    def render(lines, outcomes, accept):
        item.update(example_lines=[9] if lines < 2 else [],
                    example_outcomes=[dict(line=8, block=0, arm=1)] if outcomes < 2 else [])
        for counts in (item, coverage):
            counts.update(trial_lines=lines, trial_taken=outcomes)
        source.write_text(json.dumps(report), encoding="utf-8")
        before = page.read_bytes()
        result = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        if accept:
            assert result.returncode == 0, result.stderr
            return page.read_text(encoding="utf-8")
        assert result.returncode and b"Inconsistent full check result" in result.stderr, result
        assert page.read_bytes() == before

    assert "earlier full check" in render(1, 1, True)
    check.update(require_compiler_trials=True)
    render(1, 2, False)
    render(2, 1, False)
    html = render(2, 2, True)
    assert "Full check passed" in html and "earlier full check" not in html
    assert html.count("2 of 2 in input trials") == 2
    assert "matched function references and trial hits by suite" in html
    check.update(require_case_references=True)
    render(2, 2, False)
    suite["references"] = dict(test_choose=[dict(name=name, line=7) for name in names])
    html = render(2, 2, True)
    assert "Full check passed" in html and "matched function references and trial hits by suite" not in html
    assert "id='next-draws' data-first='1' data-count='1'" in html
    assert "id='review-compiler'" not in html and "id='review-sources'" not in html
    # An inventory can be pending in a catalog or a failed run. It
    # cannot be pending alongside a successful full check.
    client = "stdlib/windows/lib.rv/request"
    transport = "stdlib/windows/winhttp.rv/exchange"
    support = "stdlib/windows/build.rv/main"
    kit = dict(source_id="a"*64, client=[client, transport], support=[support])
    report["winhttp"] = kit
    render(2, 2, False)
    check.update(passed=False, gaps=["Missing Win64 check or host simulation"])
    assert "Win64 source kit · Verification pending" in render(2, 2, True)
    check.update(passed=True, gaps=[])
    for mode in ("host", "win64"):
        clients = [client] if mode == "host" else kit["client"]
        kit["proof"] = dict(mode=mode, stage=1, source_id=kit["source_id"], seed=LIMIT, trials=1,
                            replay="0", from_input=None, from_draw=None, count=1,
                            hits=clients+[support], first_inputs=dict.fromkeys(clients,"0"))
        assert "Full check passed" in render(2, 2, True)
    # Preserve reports from before shared sources moved out of windows/.
    del report["winhttp"]
    client = "stdlib/android/trust.rv/Frame.verify"
    support = "stdlib/android/jvm_checks.rv/attach"
    mobile = dict(source_id="b"*64, client=[client], support=[support])
    report["android_http"] = mobile
    render(2, 2, False)
    check.update(passed=False, gaps=["Missing Android JNI checks on a host JVM"])
    assert "Android JNI source kit · Verification pending" in render(2, 2, True)
    check.update(passed=True, gaps=[])
    mobile["proof"] = dict(mode="jvm", stage=1, source_id=mobile["source_id"], seed=LIMIT,
                           trials=1, replay="0", from_input=None, from_draw=None, count=1,
                           hits=[client, support], first_inputs={client: "0"})
    assert "Full check passed" in render(2, 2, True)
    del report["android_http"]
    # Both failures can occur with every test passing. Navigation is
    # derived from validated counts, even if diagnostic text changes.
    check.update(passed=False, gaps=["Compiler coverage", "Missing call"])
    row["trial_hits"] = names[:-1]
    report["trial_calls"] = dict(total=4, executed=3, missing=names[-1:])
    review = render(1, 1, True)
    assert "id='review-compiler'" in review and "id='review-sources'" in review
    assert "Review missing calls (1)" in review
    if "--browser" in sys.argv:
        (work / "requirements.html").write_text(review, encoding="utf-8")
    row["trial_hits"] = names
    report["trial_calls"] = dict(total=4, executed=4, missing=[])
    check.update(gaps=["Compiler coverage"])
    review = render(1, 2, True)
    assert "id='review-compiler'" in review and "id='review-sources'" not in review
    check.update(passed=True, gaps=[])
    report.update(from_draw=str(int(LIMIT) - 2), trials=2)
    row.update(inputs=2)
    assert f"id='next-draws' data-first='{LIMIT}' data-count='1'" in render(2, 2, True)
    report.update(from_draw=str(int(LIMIT) - 1))
    assert "id='next-draws'" not in render(2, 2, True)
    # The offline preview can copy a replay only for a runnable suite.
    suite.update(name="compiler.literals", source="tests/contracts/compiler/literals.rv")
    report.update(from_draw=None, from_input=str(int(LIMIT) - 2))
    assert f"id='next-draws' data-first='{LIMIT}' data-count='1'" in render(2, 2, True)
    report.update(from_input=str(int(LIMIT) - 1))
    row.update(first_inputs=[LIMIT, None, None, None])
    sequence = render(2, 2, True)
    assert "id='next-draws'" not in sequence and "data-sequence='2'" in sequence
    assert "id='preview-edge'" not in sequence
    if "--browser" in sys.argv:
        (work / "consecutive.html").write_text(sequence, encoding="utf-8")
    # Reject a short success and evidence outside the requested range.
    for invalid in (dict(inputs=1), dict(first_inputs=["0", None, None, None]), dict(trial="0")):
        old = row.copy()
        row.update(invalid)
        source.write_text(json.dumps(report), encoding="utf-8")
        result = subprocess.run([LAB, "--export", source], cwd=work, capture_output=True, timeout=45)
        assert result.returncode and b"Invalid trial hits" in result.stderr, result
        assert page.read_text(encoding="utf-8") == sequence
        row.clear()
        row.update(old)
    report.update(from_input=None, replay=LIMIT)
    row.update(inputs=1)
    assert "id='next-draws'" not in render(2, 2, True)


def connect(server):
    ready = Queue()
    Thread(target=lambda: ready.put(server.stdout.readline()), daemon=True).start()
    line = ready.get(timeout=45)
    address = re.fullmatch(r"RustV Test Lab  http://(127\.0\.0\.1:\d+)/#([a-f0-9]{64})\n", line)
    assert address, "Test Lab did not print a loopback link"
    host, key = address.groups()
    origin = "http://" + host

    def request(method, path, expected, data=None, **headers):
        fields = {"Origin": origin, "Host": host, "Content-Type": "application/json",
                  "X-RustV-Session": key, **headers}
        client = HTTPConnection(host, timeout=20)
        try:
            client.request(method, path, None if data is None else json.dumps(data), fields)
            response = client.getresponse()
            body = response.read().decode("utf-8")
            if expected is not None:
                assert response.status == expected, (path, data, response.status, body[:100])
            assert "frame-ancestors 'none'" in response.getheader("Content-Security-Policy")
            assert response.getheader("Cache-Control") == "no-store"
            assert key not in body
            if path.startswith("/report.") and response.status == 200:
                assert response.getheader("Content-Disposition") == "attachment"
                kind = "application/json" if path.startswith("/report.json") else "text/html"
                assert response.getheader("Content-Type") == kind + "; charset=utf-8"
            return body if expected is not None else response.status
        finally:
            client.close()

    return origin, key, request


def verify_open(work):
    # An explicit list takes the place of the saved run in memory.
    # Loading, comparing and downloading must leave the saved pair intact.
    page = work / "build/contracts/index.html"
    last = work / "build/contracts/last.json"
    prior = page.read_bytes(), last.read_bytes()
    fixture = json.loads(prior[1])
    sources = []
    for i in range(6):
        file = work / f"run {i}.json"
        report = dict(fixture, stage=2 - i % 3, version=f"run-{i}")
        if i == 5:
            report["trials"] = 10001
        file.write_text(json.dumps(report), encoding="utf-8")
        sources.append(file)
    incomplete = work / "incomplete.json"
    incomplete.write_text(json.dumps(dict(fixture, seconds=None)), encoding="utf-8")
    for files, expected in [([], b"one to 6"), (sources + [last], b"one to 6"),
                            ([sources[0], incomplete], b"Cannot open report 2. Incomplete test report."),
                            ([sources[0], page], b"Cannot open report 2")]:
        result = subprocess.run([LAB, "--open", *files], cwd=work, capture_output=True, timeout=45)
        assert result.returncode and expected in result.stderr and not result.stdout
    with subprocess.Popen([LAB, "--open", *sources], cwd=work, stdout=subprocess.PIPE, text=True) as server:
        try:
            _, _, request = connect(server)
            first = request("GET", "/view?0", 200)
            assert "data-version='run-0'" in first and "id='load-run'" in first
            assert "data-suites='stdlib.bytes'" in first and "id='baseline'" in first
            assert "id='load-run'" not in request("GET", "/report.html?0.0", 200)
            for i, file in enumerate(sources):
                received = json.loads(request("GET", f"/report.json?0.{i}", 200))
                assert received == json.loads(file.read_text(encoding="utf-8"))
            large = request("GET", "/view?5", 200)
            assert "id='copy-run'" in large and "id='load-run'" not in large
            request("GET", "/view?6", 404)
            assert not json.loads(request("GET", "/state", 200))["running"]
        finally:
            server.terminate()
            server.wait(timeout=10)
    assert (page.read_bytes(), last.read_bytes()) == prior


def exercise(work, server):
    origin, key, request = connect(server)
    plan = dict(stage=1, trials=1, seed=LIMIT, replay=LIMIT, suites=["stdlib.bytes"], measure=False)
    for asset in ("/", "/lab.css", "/lab.js"):
        assert request("GET", asset, 200, **{"X-RustV-Session": ""})
    for endpoint in ("/state", "/view?0", "/compare?0.0.1", "/report.json?0.0", "/report.html?0.0"):
        request("GET", endpoint, 403, **{"X-RustV-Session": ""})
    request("GET", "/run", 405)
    request("GET", "/refresh", 405)
    initial = dict(generation=0, revision=0)
    request("POST", "/refresh", 403, initial, **{"X-RustV-Session": ""})
    request("POST", "/refresh", 403, initial, Origin="https://example.invalid")
    request("POST", "/refresh", 403, initial, **{"Content-Type": "text/plain"})
    request("POST", "/refresh", 400, {**initial, "unknown": True})
    request("POST", "/refresh", 400, {})
    request("POST", "/refresh", 409, {**initial, "revision": 1})
    request("GET", "/view?x", 400)
    request("GET", "/view?1", 404)
    for endpoint in ("/report.json", "/report.html"):
        request("POST", endpoint + "?0.0", 405)
        request("GET", endpoint + "?0.1", 404)
        request("GET", endpoint + "?0.x", 400)
        request("GET", endpoint + "?0", 400)
        request("GET", endpoint + "?1.0", 409)
        request("GET", endpoint + "?0.0", 403, Origin="https://example.invalid")
    request("GET", "/report.json?0.0.1", 400)
    request("GET", "/report.html?0.0.0", 400)
    request("GET", "/report.html?0.0.1", 404)
    request("GET", "/report.csv?0.0", 404)
    request("POST", "/compare?0.0.1", 405)
    for invalid in ("", "0", "0.1", "x.0.1", "0..1", "0.1.x", "0.1.1", "0.0.1.2",
                    f"{int(LIMIT)+1}.0.1", f"0.{int(LIMIT)+1}.1", f"0.0.{int(LIMIT)+1}"):
        request("GET", "/compare?" + invalid, 400)
    request("GET", "/compare?0.0.1", 404)
    first = request("GET", "/view?0", 200)
    assert "id='baseline'" not in first and "id='downloads'" in first
    assert "id='downloads'" not in request("GET", "/report.html?0.0", 200)
    request("GET", "/../VERSION", 404)
    assert "data-trial='" + LIMIT + "'" in request("GET", "/view?0", 200)
    for headers in ({"Host": "localhost"}, {"Origin": ""}, {"Origin": "https://example.invalid"},
                    {"X-RustV-Session": "invalid"}, {"Content-Type": "text/plain"}):
        request("POST", "/run", 403, plan, **headers)
    for invalid in (dict(stage=3), dict(stage=-1), dict(trials=0), dict(trials=10001),
                    dict(all_stages=True), dict(stage=0, all_stages="true"),
                    dict(seed="1e9"), dict(seed=str(1 << 64)), dict(replay="-1"),
                    dict(from_draw="0"), dict(replay=None, from_draw=LIMIT, trials=2),
                    dict(replay=None, from_draw=str(1 << 64)), dict(replay=None, from_draw="-1"),
                    dict(from_input="0"), dict(replay=None, from_input=LIMIT, trials=2),
                    dict(replay=None, from_input="-1"), dict(replay=None, from_input=0),
                    dict(replay=None, from_input="1", from_draw="0"),
                    dict(replay=""), dict(seed=42), dict(measure="yes"), dict(sdk_coverage=1),
                    dict(timeout=0), dict(timeout=3601), dict(timeout="420"), dict(timeout=1.5),
                    dict(suites=["../bytes"]),
                    dict(suites=["--help"]), dict(suites=["stdlib.bytes"] * 2), dict(extra=True),
                    dict(require_all=True), dict(require_all="true", suites=[])):
        request("POST", "/run", 400, {**plan, **invalid})
    assert not json.loads(request("GET", "/state", 200))["running"]
    with ThreadPoolExecutor(max_workers=2) as pool:
        starts = list(pool.map(lambda _: request("POST", "/run", None, plan), range(2)))
    assert sorted(starts) == [202, 409], starts
    request("POST", "/refresh", 409, initial)
    deadline = time.monotonic() + 150
    active = False
    while True:
        state = json.loads(request("GET", "/state", 200))
        if not state["running"]:
            break
        assert state["total"] == 1 and state["completed"] <= 1
        assert state["elapsed"] >= state["batch_seconds"] and state["timeout"] == 420
        assert not state["failed"]
        if state["batch"]:
            active = True
            assert state["batch"] == ["stdlib.bytes"] and not state["completed"]
        assert time.monotonic() < deadline, state
        time.sleep(0.2)
    assert active and not state["batch"] and not state["completed"] and not state["timeout"]
    assert state["generation"] == 1 and not state["error"], state
    html = request("GET", "/view?0", 200)
    assert "data-seed='" + LIMIT + "'" in html and "data-replay='" + LIMIT + "'" in html
    assert html.count("data-state='passed'") == 1 and "data-state='failed'" not in html
    assert "id='history'" in html and "data-state='failed'" in request("GET", "/view?1", 200)
    request("GET", "/view?2", 404)
    saved = json.loads((work / "build/contracts/last.json").read_text(encoding="utf-8"))
    suite, = saved["suites"]
    assert suite["name"] == "stdlib.bytes" and suite["passed"] and saved["replay"] == LIMIT
    offline = (work / "build/contracts/index.html").read_text(encoding="utf-8")
    assert "data-timeout='420'" in offline
    for view in (html, offline):
        assert "class='gaps comparison'" in view and "now passing" in view
        assert "Input settings differ." in view
    assert "class='gaps comparison'" not in request("GET", "/view?1", 200)
    assert key not in offline and "data-state='passed'" in offline and "id='history'" not in offline

    # An otherwise passing run can still fail the full coverage check.
    window = {**plan, "suites": [], "measure": True, "require_all": True, "replay": None,
              "from_draw": LIMIT, "timeout": 3600}
    request("POST", "/run", 202, window)
    deadline = time.monotonic() + 30
    while True:
        state = json.loads(request("GET", "/state", 200))
        if not state["running"]:
            break
        assert time.monotonic() < deadline
        time.sleep(0.1)
    assert state["generation"] == 2 and not state["error"], state
    offline = (work / "build/contracts/index.html").read_text(encoding="utf-8")
    for view in (request("GET", "/view?0", 200), offline):
        assert "data-timeout='3600'" in view
        assert "Sources differ." in view and "0123456789ab</code>" in view
        assert f"data-from-draw='{LIMIT}'" in view and f"1 generated trial from draw {LIMIT}" in view
        assert "Archived suite · Unavailable" in view and "data-name='stdlib.replacement'" in view
        assert "data-name='stdlib.bytes'" in view and "Select stdlib.bytes" not in view
        assert "1 suite run" in view
        assert "Full check failed" in view and "Unmet requirements (1)" in view
        assert "No input trial reached" in view and "core/test.rv/&lt;missing&gt;" in view
        assert "id='copy-check'" in view and "data-state='failed'" not in view
    assert "Full check failed" not in request("GET", "/view?1", 200).split("<select id='history'")[0]
    assert "id='baseline'" not in offline
    assert "id='baseline' data-generation='2' data-index='0'" in request("GET", "/view?0", 200)
    request("GET", "/compare?1.0.1", 409)
    request("GET", f"/compare?2.0.{LIMIT}", 404)
    request("GET", f"/compare?2.{LIMIT}.1", 404)
    compare = request("GET", "/compare?2.0.2", 200)
    assert "1 now passing" in compare and "id='snapshot'" not in compare
    reverse = request("GET", "/compare?2.2.1", 200)
    assert "1 now failing" in reverse and f"Replay {LIMIT}" in reverse
    assert request("GET", "/report.html?2.0.1", 200) == offline
    assert "id='downloads'" not in offline and "id='history'" not in offline
    assert "class='gaps comparison'" not in request("GET", "/report.html?2.0", 200)
    earlier = request("GET", "/report.html?2.2.1", 200)
    assert reverse in earlier and "data-version='old-version'" in earlier
    assert json.loads(request("GET", "/report.json?2.1", 200)) == saved
    assert json.loads(request("GET", "/report.json?2.2", 200))["version"] == "old-version"
    request("GET", "/report.html?1.0.1", 409)
    assert (work / "build/contracts/index.html").read_text(encoding="utf-8") == offline
    archived = request("GET", "/view?2", 200)
    assert f"<code>Input {LIMIT}</code>" in archived and "data-trial=" not in archived
    request("POST", "/run", 400, plan)
    saved_window = (work / "build/contracts/last.json").read_bytes()
    # The simulated full check returns the preceding draw on purpose.
    # A mismatched report must leave both history and saved files intact.
    request("POST", "/run", 202, {**window, "from_draw": "000"})
    deadline = time.monotonic() + 30
    while True:
        state = json.loads(request("GET", "/state", 200))
        if not state["running"]:
            break
        assert time.monotonic() < deadline
        time.sleep(0.1)
    assert state["generation"] == 3 and "different inputs" in state["error"], state
    assert (work / "build/contracts/index.html").read_text(encoding="utf-8") == offline
    assert (work / "build/contracts/last.json").read_bytes() == saved_window
    request("GET", "/view?3", 404)
    # A valid report without the requested SDK detail is also stale.
    request("POST", "/run", 202, {**window, "sdk_coverage": True})
    deadline = time.monotonic() + 30
    while True:
        state = json.loads(request("GET", "/state", 200))
        if not state["running"]:
            break
        assert time.monotonic() < deadline
        time.sleep(0.1)
    assert "--sdk-coverage" in json.loads((work / "arguments.json").read_text(encoding="utf-8"))
    assert state["generation"] == 4 and "Unexpected SDK coverage" in state["error"], state
    # The stub echoes the previous limit. Even the shortest valid
    # limit is accepted by the server, but the report must match it.
    request("POST", "/run", 202, {**window, "timeout": 1})
    deadline = time.monotonic() + 30
    while True:
        state = json.loads(request("GET", "/state", 200))
        if not state["running"]:
            break
        assert time.monotonic() < deadline
        time.sleep(0.1)
    assert state["generation"] == 5 and "Unexpected batch timeout" in state["error"], state

    # Active suite counts and the final report must describe one run.
    # None of these invalid event streams may displace a valid export.
    for generation, limit in enumerate([2, 3, 4, 5, 6, 7, 8], start=6):
        request("POST", "/run", 202, {**window, "timeout": limit})
        deadline = time.monotonic() + 30
        while True:
            state = json.loads(request("GET", "/state", 200))
            if not state["running"]:
                break
            assert time.monotonic() < deadline
            time.sleep(0.1)
        assert state["generation"] == generation and "progress" in state["error"], state
    assert (work / "build/contracts/last.json").read_bytes() == saved_window
    assert (work / "build/contracts/index.html").read_text(encoding="utf-8") == offline
    request("GET", "/view?3", 404)

    def refresh(current, expect_success):
        # Hold discovery until these checks complete, independent of machine speed.
        gate = work / "hold-inventory"
        gate.touch()
        version = dict(generation=current["generation"], revision=current["revision"])
        request("POST", "/refresh", 202, version)
        try:
            pending = json.loads(request("GET", "/state", 200))
            assert pending["refreshing"] and not pending["running"]
            request("POST", "/run", 409, window)
            request("POST", "/refresh", 409, version)
            assert "id='history'" in request("GET", "/view?2", 200)
        finally:
            gate.unlink()
        deadline = time.monotonic() + 30
        while True:
            updated = json.loads(request("GET", "/state", 200))
            if not updated["refreshing"]:
                break
            assert time.monotonic() < deadline
            time.sleep(0.1)
        assert not updated["running"] and updated["generation"] == version["generation"]
        assert updated["revision"] == version["revision"] + 1
        assert (not updated["error"]) == expect_success, updated
        request("POST", "/refresh", 409, version)
        return updated

    original = (work / "catalog.json").read_bytes()
    (work / "catalog.json").write_bytes(b"{")
    state = refresh(state, False)
    assert "Could not refresh" in state["error"]
    stale = request("GET", "/view?0", 200)
    assert "stdlib.replacement" in stale and "source identifier is unavailable" in stale
    (work / "catalog.json").write_bytes(original)
    state = refresh(state, True)
    view = request("GET", "/view?0", 200)
    assert "Sources differ" in view
    changes = view.split("<details id='catalog-edits'>", 1)[1].split("</details>", 1)[0]
    assert "New suite" in changes and "data-suite='stdlib.replacement'" in changes
    assert "data-suite='stdlib.bytes'" not in changes

    # Change a reviewed assertion without rebuilding or restarting. A
    # malformed update must leave the last good review in both views.
    checklist = work / "tools/test_lab/checks.tsv"
    previous = checklist.read_text(encoding="utf-8")
    line = next(row for row in previous.splitlines() if "\tstdlib.math\ttest_math_scalar_words\t" in row)
    marker = "Updated review of the floating point bit pattern"
    replacement = line.rsplit("\t", 1)[0] + "\t" + marker
    assert marker not in view
    checklist.write_text(previous.replace(line, replacement), encoding="utf-8")
    state = refresh(state, True)
    download = f"/report.html?{state['generation']}.0"
    for endpoint in ("/view?0", download):
        assert marker in request("GET", endpoint, 200)
    checklist.write_text(previous + "\nbroken\n", encoding="utf-8")
    state = refresh(state, False)
    assert "Invalid or duplicate safety check" in state["error"]
    assert marker in request("GET", "/view?0", 200)
    assert marker in request("GET", download, 200)
    command = subprocess.run([LAB, "--verify-catalog"], cwd=work, capture_output=True,
                             text=True, timeout=45)
    assert command.returncode and "Invalid or duplicate safety check" in command.stderr, command
    checklist.write_text(previous, encoding="utf-8")
    state = refresh(state, True)
    assert marker not in request("GET", "/view?0", 200)
    assert (work / "build/contracts/last.json").read_bytes() == saved_window
    assert (work / "build/contracts/index.html").read_text(encoding="utf-8") == offline
    if "--browser" in sys.argv:
        # Allow time for launch and graceful shutdown outside the
        # browser's seven-minute deadline. On interruption let Node
        # notify Playwright before resorting to a forced exit.
        command = ["node", ROOT / "tests/browser/test_lab_browser.cjs"]
        with subprocess.Popen(command, cwd=work, stdin=subprocess.PIPE, text=True) as browser:
            try:
                browser.communicate(origin + "/#" + key, timeout=480)
            finally:
                if browser.poll() is None:
                    browser.terminate()
                    try:
                        browser.wait(timeout=15)
                    except subprocess.TimeoutExpired:
                        browser.kill()
            if browser.returncode:
                raise subprocess.CalledProcessError(browser.returncode, command)

    # A single reservation spans three independent reports. An unmet
    # full check still yields a report and must not suppress later stages.
    marker = work / "stage-sequence"
    gate = work / "hold-stage"
    marker.write_text("compare", encoding="utf-8")
    gate.touch()
    sequence = {**window, "stage": 0, "all_stages": True}
    version = state["generation"]
    request("POST", "/run", 202, sequence)
    deadline = time.monotonic() + 60
    try:
        while True:
            progress = json.loads(request("GET", "/state", 200))
            assert progress["running"] and progress["active_stage"] in (0, 1), progress
            if progress["active_stage"] == 1:
                break
            assert time.monotonic() < deadline
            time.sleep(0.1)
        assert progress["generation"] == version + 1
        assert len(progress["stages"]) == 1 and progress["stages"][0]["stage"] == 0
        request("POST", "/run", 409, sequence)
        request("POST", "/refresh", 409, initial)
    finally:
        gate.unlink()

    def finished():
        deadline = time.monotonic() + 60
        while True:
            status = json.loads(request("GET", "/state", 200))
            if not status["running"]:
                assert status.get("active_stage") is None
                return status
            assert time.monotonic() < deadline, status
            time.sleep(0.1)

    complete = finished()
    assert complete["generation"] == version + 3 and not complete["error"], complete
    assert [item["stage"] for item in complete["stages"]] == [0, 1, 2]
    for item in complete["stages"]:
        assert item["gaps"] and not item["failed"] and item["passed"] == item["total"] > 0
    for index in range(3):
        result = json.loads(request("GET", f"/report.json?{version+3}.{index}", 200))
        assert result["stage"] == 2-index and result["seed"] == LIMIT
        assert result["from_draw"] == LIMIT and result["trials"] == 1 and result["timeout"] == 3600
    marker.write_text("mismatch", encoding="utf-8")
    request("POST", "/run", 202, sequence)
    partial = finished()
    assert partial["generation"] == version + 5 and "different inputs" in partial["error"], partial
    assert [item["stage"] for item in partial["stages"]] == [0]
    assert json.loads((work / "build/contracts/last.json").read_text(encoding="utf-8"))["stage"] == 0
    # The same decimal value can denote a draw index or an input. A
    # runner that reports the wrong mode must not replace the result.
    literal = {**window, "stage": 0, "from_draw": None, "from_input": LIMIT}
    request("POST", "/run", 202, literal)
    done = finished()
    assert not done["error"], done
    output = work / "build/contracts/last.json"
    previous = output.read_bytes()
    assert json.loads(previous)["from_input"] == LIMIT
    marker.write_text("wrong-mode", encoding="utf-8")
    request("POST", "/run", 202, literal)
    assert "different inputs" in finished()["error"]
    assert output.read_bytes() == previous


with tempfile.TemporaryDirectory(dir=BUILD) as tmp:
    work = Path(tmp)
    (work / "tools").mkdir()
    # Refresh checks edit only the private review list.
    shutil.copytree(ROOT / "tools/test_lab", work / "tools/test_lab")
    # Forward ordinary runs to the source checkout. Simulate only the full
    # check so this regression never launches another full build inside it.
    (work / "tools/contracts.py").write_text(f"""
import json, os, sys
from pathlib import Path
if "--list" in sys.argv:
    import time
    for _ in range(600):
        if not Path("hold-inventory").exists():
            break
        time.sleep(0.05)
    print(Path("catalog.json").read_text(encoding="utf-8"))
    sys.exit(0)
if "--require-all" not in sys.argv:
    os.execv(sys.executable, [sys.executable, {str(ROOT / "tools/contracts.py")!r}, *sys.argv[1:]])
assert "--measure-stdlib" not in sys.argv and "stdlib.bytes" not in sys.argv
Path("arguments.json").write_text(json.dumps(sys.argv[1:]), encoding="utf-8")
report = json.loads(Path("build/contracts/last.json").read_text(encoding="utf-8"))
assert all(s["passed"] for s in report["suites"])
if Path("stage-sequence").exists():
    import time
    stage = int(sys.argv[sys.argv.index("--stage") + 1])
    if stage == 1:
        for _ in range(600):
            if not Path("hold-stage").exists():
                break
            time.sleep(0.05)
    wrong = stage == 1 and Path("stage-sequence").read_text(encoding="utf-8") == "mismatch"
    report["stage"] = 0 if wrong else stage
assert "--replay" not in sys.argv
assert ("--from-draw" in sys.argv) != ("--from-input" in sys.argv)
if "--from-input" in sys.argv:
    assert sys.argv[sys.argv.index("--from-input") + 1] == "{LIMIT}"
else:
    assert sys.argv[sys.argv.index("--from-draw") + 1] in ("{LIMIT}", "000")
assert "--progress-json" in sys.argv
print("   Compiling SDK", file=sys.stderr, flush=True)
print(json.dumps(dict(reason="build-finished", success=True)), file=sys.stderr, flush=True)
limit = int(sys.argv[sys.argv.index("--timeout") + 1])
assert limit in (*range(1, 9), 3600)
report.update(from_draw="{LIMIT}", from_input=None, replay=None, timeout=3600 if limit == 1 else limit)
if "--from-input" in sys.argv and Path("stage-sequence").read_text(encoding="utf-8") != "wrong-mode":
    report.update(from_draw=None, from_input="{LIMIT}")
def event(suites, completed, failed=0, total=1):
    print(json.dumps(dict(suites=suites, completed=completed, failed=failed, total=total)), flush=True)
if limit == 2:
    print("FAILED stdlib.bytes")
elif limit == 3:
    event(["stdlib.bytes"], 0)
elif limit == 4:
    event(["stdlib.bytes"], 0)
    event([], 1, 1)
elif limit == 5:
    event(["stdlib.bytes"], 0, total=2)
    event(["stdlib.bytes"], 1, total=2)
    event([], 2, total=2)
elif limit == 6:
    event(["stdlib.replacement"], 0)
    event([], 1)
elif limit == 7:
    event(["stdlib.bytes"], 0)
    event([], 1)
    event([], 1)
elif limit == 8:
    event(["stdlib.bytes"], {LIMIT}, total={LIMIT})
else:
    event(["stdlib.bytes"], 0)
    print("ok     stdlib.bytes", file=sys.stderr, flush=True)
    print("FAILED stdlib.replacement", file=sys.stderr, flush=True)
    event([], 1)
catalog = json.loads(Path("catalog.json").read_text(encoding="utf-8"))
catalog["source_id"] = "0123456789abcdef" * 4
for suite in catalog["suites"]:
    if suite["name"] == "stdlib.bytes":
        suite["name"] = "stdlib.replacement"
Path("catalog.json").write_text(json.dumps(catalog), encoding="utf-8")
report["full_check"] = dict(passed=False, gaps=["No input trial reached: core/test.rv/<missing>"])
Path(sys.argv[sys.argv.index("--report") + 1]).write_text(json.dumps(report), encoding="utf-8")
sys.exit(1)
""", encoding="utf-8")
    export(work)
    verify_open(work)
    with subprocess.Popen([LAB], cwd=work, stdout=subprocess.PIPE, text=True) as server:
        try:
            exercise(work, server)
        finally:
            server.terminate()
            server.wait(timeout=10)
print("RustV Test Lab export, validation, access controls, single-run queue and history passed")
