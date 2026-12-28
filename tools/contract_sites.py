# SPDX-License-Identifier: GPL-3.0-only
"""Collect optional line and decision coverage in the private contract SDK."""

from bisect import bisect_right
import json
import re

MARK = "RustV SDK site "
TABLE = re.compile(r"^\s*static SDK_SITES: \[&str; (\d+)\] = (\[.*\]);$", re.M)
LABEL = re.compile(r"((?:core(?:/\w+)*|stdlib/sdl/src)/\w+\.rv):([1-9]\d*)(?::([1-9]\d*):(if|\?|match):(\d+))?")


class SdkCoverage:
    def __init__(self, files):
        self.files = set(files)
        self.labels = set()
        self.seen = set()
        self.sampled = set()

    def register(self, generated):
        """Use the actual generated tables, unioning repeated module copies."""
        for size, raw in TABLE.findall(generated):
            labels = json.loads(raw)
            if len(labels) != int(size):
                raise ValueError("Incomplete SDK probe table")
            for label in labels:
                match = LABEL.fullmatch(label)
                if not match or match[1] not in self.files:
                    raise ValueError(f"Unknown SDK probe {label}")
                self.labels.add(label)

    def index(self, root, definitions, origins):
        """Resolve methods and private helpers using the frozen input files."""
        self.rows = {}
        # Public exports have separate entry probes. The generated site
        # table identifies the source body, regardless of its module.
        names = {}
        for key, origin in origins.items():
            names[origin] = origin if origin in names else key
        bounds = {}
        for source in sorted(self.files):
            declarations = list(definitions(root / source))
            starts = [line for name, line in declarations]
            keys = []
            for name, first in declarations:
                origin = f"{source}/{name}"
                key = names.get(origin, origin)
                if key in self.rows:
                    raise ValueError(f"Duplicate SDK function {key}")
                keys.append(key)
                self.rows[key] = dict(name=key, source=source, start=first)
            bounds[source] = starts, keys
        if self.rows.keys() != set(names.values()):
            diff = self.rows.keys() ^ set(names.values())
            raise ValueError("SDK coverage inventory differs from function probes: " + ", ".join(sorted(diff)))
        self.sites = []
        blocks = {}
        for label in sorted(self.labels):
            source, line, column, kind, arm = LABEL.fullmatch(label).groups()
            line = int(line)
            starts, keys = bounds[source]
            index = bisect_right(starts, line) - 1
            if index < 0:
                raise ValueError(f"SDK probe outside a function: {label}")
            key = keys[index]
            outcome = None
            if kind:
                decision = (source, line, int(column), kind)
                block = blocks.setdefault(decision, len(blocks))
                arm = int(arm)
                if kind != "match" and arm > 1:
                    raise ValueError(f"Invalid SDK outcome: {label}")
                if kind == "if":
                    title = ("if true", "if false")[arm]
                elif kind == "?":
                    title = ("? continue", "? propagate")[arm]
                else:
                    title = f"match arm {arm+1}"
                outcome = dict(line=line, column=int(column), block=block, arm=arm, label=title)
            self.sites.append((key, line, outcome, label))
        self.sites.sort(key=lambda row: (row[0], row[1], (row[2] or {}).get("column", 0),
                                        (row[2] or {}).get("arm", 0)))
        missing = self.rows.keys() - {key for key, line, arm, label in self.sites if arm is None}
        if missing:
            raise ValueError("No SDK line probes for " + ", ".join(sorted(missing)) +
                             ". Rebuild build/rustv0 and the SDK.")

    def record(self, message, in_trial, hits, sampled):
        phase, _, label = message.partition(" ")
        if phase not in {"1", "2"} or label not in self.labels:
            raise ValueError(f"Unknown SDK coverage marker {message}")
        hits.add(label)
        if phase == "2" and in_trial:
            sampled.add(label)

    def finish(self, hits, sampled):
        # Credit only runs which produced a test status. Keep the union so
        # memory use is independent of the number of tests or input draws.
        self.seen.update(hits)
        self.sampled.update(sampled)
        hits.clear()
        sampled.clear()

    def report(self):
        rows = {key: dict(entry, lines=0, hit=0, branches=0, taken=0, trial_lines=0, trial_taken=0,
                          uncovered=[], unobserved=[], example_lines=[], example_outcomes=[])
                for key, entry in self.rows.items()}
        for key, line, outcome, label in self.sites:
            row = rows[key]
            if outcome is None:
                row["lines"] += 1
                row["hit"] += label in self.seen
                row["trial_lines"] += label in self.sampled
                if label not in self.seen:
                    row["uncovered"].append(line)
                elif label not in self.sampled:
                    row["example_lines"].append(line)
            else:
                row["branches"] += 1
                row["taken"] += label in self.seen
                row["trial_taken"] += label in self.sampled
                if label not in self.seen:
                    row["unobserved"].append(outcome)
                elif label not in self.sampled:
                    row["example_outcomes"].append(outcome)
        fields = ("lines", "hit", "branches", "taken", "trial_lines", "trial_taken")
        totals = {name: sum(r[name] for r in rows.values()) for name in fields}
        return dict(totals, functions=list(rows.values()), missed=[k for k, v in rows.items() if not v["hit"]])
