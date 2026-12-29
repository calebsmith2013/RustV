# Compare versions and match requirements

Import `use std semver;` to read [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html) numbers, sort releases, plan the next version and check a version against a Cargo or npm requirement. The [module is written in RustV](../../core/semver/semver.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly.

## Read and order versions

`parse` accepts exactly `MAJOR.MINOR.PATCH` with optional `-prerelease` and `+build` identifiers. `parse_loose` also accepts surrounding spaces, a leading `v` and a missing minor or patch number, as found in Git tags. Sort with `sort` or pass `semver.less` to `sorted_with`.

```rustv
use std semver;

fn main() -> result<unit> {
    let tags = ["v1.10.0", "1.2.0-rc.1", "1.2", "1.2.0-beta.11", "1.2.0-beta.2+linux"];
    let mut versions = list<semver.Version>();
    for tag in tags { push(versions, semver.parse_loose(tag)?); }
    for v in semver.sort(versions) { print(semver.text(v)); }
    let latest = option_ok_or(semver.max(versions), "no releases")?;
    let target = semver.Version(2, 0, 0, [], []);
    if semver.less(latest, target) { print("latest before 2.0.0 is " + semver.text(latest)); }
    let exact = semver.parse("2.0.0-alpha.1+build.5")?;
    print(f"{exact.major} {text_join(exact.pre, \"/\")} {text_join(exact.build, \"/\")}");
    print(f"{semver.is_prerelease(exact)} {semver.compare(exact, semver.version(2, 0, 0))}");
    if let err(reason) = semver.parse("1.02.3") { print(reason); }
    ok(())
}
```

```text
1.2.0-beta.2+linux
1.2.0-beta.11
1.2.0-rc.1
1.2.0
1.10.0
latest before 2.0.0 is 1.10.0
2 alpha/1 build/5
true -1
leading zero in minor version number `02`
```

Numeric identifiers compare as numbers, so `beta.2` comes before `beta.11`. A prerelease comes before its release. Build metadata is kept but never changes the order.

### `semver.Version`

Construct a version from `int major`, `int minor`, `int patch` and the identifier lists `list<text> pre` and `list<text> build`. Prefer `parse` or `version`, which check the identifiers. Equality compares every field, including build metadata.

### `semver.version`

Create a release version with no prerelease or build identifiers.

### `semver.parse`

Read a strict Semantic Versioning 2.0.0 string. Numbers cannot have leading zeros and must fit in `int`. Identifiers use ASCII letters, digits and hyphens. Numeric prerelease identifiers cannot have leading zeros. The error names the first problem. Input longer than 1,024 bytes is rejected.

### `semver.parse_loose`

Read a version after trimming whitespace and removing a leading `=`, `v` or `V`. A missing minor or patch number counts as zero. Prerelease and build identifiers follow the same rules as `parse`.

### `semver.text`

Format a version as `MAJOR.MINOR.PATCH`, followed by `-` and the prerelease identifiers and `+` and the build identifiers when present.

### `semver.compare`

Return `-1i64`, `0i64` or `1i64` as the first version has lower, equal or higher precedence than the second. Build metadata is ignored. Numeric prerelease identifiers of any length compare by value and sort before alphanumeric ones.

### `semver.less`

Return true when the first version has lower precedence. Use it with `sorted_with` or as a callback.

### `semver.sort`

Return the versions in ascending precedence. Versions that differ only in build metadata keep their input order.

### `semver.max`

Return the version with the highest precedence, or `none()` for an empty list. On ties the first such version wins.

### `semver.is_prerelease`

Return true when the version has prerelease identifiers.

## Plan the next release

Bump a component to publish a change. Bumping a prerelease publishes the release it leads to when the prerelease already belongs to that component, as npm does. `bump_pre` starts or continues a numbered prerelease series.

```rustv
use std semver;

fn main() -> result<unit> {
    let current = semver.parse("1.4.2")?;
    let major = option_ok_or(semver.bump_major(current), "overflow")?;
    print(semver.text(semver.with_pre(major, "preview.1")?));
    print(semver.text(option_ok_or(semver.bump_minor(current), "overflow")?));
    let beta = semver.bump_pre(current, "beta")?;
    print(semver.text(beta));
    let next = semver.bump_pre(beta, "beta")?;
    print(semver.text(next));
    print(semver.text(semver.bump_pre(next, "rc")?));
    print(semver.text(option_ok_or(semver.bump_patch(next), "overflow")?));
    print(semver.difference(current, next));
    print(f"{semver.compatible(current, semver.parse(\"1.9.0\")?)} {semver.compatible(semver.parse(\"0.3.1\")?, semver.parse(\"0.4.0\")?)}");
    print(semver.text(semver.with_build(semver.release(next), "git.5f3e1")?));
    ok(())
}
```

```text
2.0.0-preview.1
1.5.0
1.4.3-beta.0
1.4.3-beta.1
1.4.3-rc.0
1.4.3
patch
true false
1.4.3+git.5f3e1
```

### `semver.bump_major`

Return the next major release with minor and patch reset to zero. A prerelease of `X.0.0` becomes `X.0.0`. Return `none()` if the number would overflow.

### `semver.bump_minor`

Return the next minor release with patch reset to zero. A prerelease of `X.Y.0` becomes `X.Y.0`. Return `none()` if the number would overflow.

### `semver.bump_patch`

Return the next patch release. A prerelease becomes its release. Return `none()` if the number would overflow.

### `semver.bump_pre`

Increment the last numeric prerelease identifier, or append `0` if there is none. A release first moves to the next patch and starts at `label.0`. A different label restarts at `label.0` on the same version. Pass `""` to number without a label. The label must be a single identifier. Build metadata is dropped.

### `semver.release`

Remove the prerelease and build identifiers.

### `semver.with_pre`

Replace the prerelease identifiers with a dot-separated list. Pass `""` to remove them. The build metadata is kept.

### `semver.with_build`

Replace the build metadata with a dot-separated list. Pass `""` to remove it.

### `semver.difference`

Name the most significant field that differs: `"major"`, `"minor"`, `"patch"`, `"prerelease"` or `"build"`. Equal versions return `""`.

### `semver.compatible`

Return true when Cargo treats the two versions as compatible. The leftmost nonzero number of `MAJOR.MINOR.PATCH` must match. For `0.0.x` versions the patch must match too. Prerelease identifiers are ignored.

## Choose a dependency version

`requirement` reads Cargo syntax. A bare version is a caret requirement and commas separate comparators that must all hold. `range` reads npm syntax with `||` alternatives, whitespace between comparators and inclusive hyphen ranges. A bare npm version, `1.x` or `*` matches exactly what it fixes.

```rustv
use std semver;

fn main() -> result<unit> {
    let published = ["0.9.0", "1.0.0", "1.3.1", "1.4.0-beta.1", "1.4.0", "2.0.0-rc.1", "2.0.0"];
    let mut versions = list<semver.Version>();
    for item in published { push(versions, semver.parse(item)?); }
    let cargo = semver.requirement("1.3")?;
    print(semver.describe(cargo));
    let floor = semver.Comparator(">=", semver.version(1, 3, 0));
    let limits = semver.comparators(cargo);
    if limits[0][0] == floor { print("minimum 1.3.0"); }
    print(semver.text(option_ok_or(semver.max_satisfying(cargo, versions), "no match")?));
    let npm = semver.range("1.0.0 - 1.3 || >=2.0.0-rc.0 <3")?;
    print(semver.describe(npm));
    for v in versions {
        if semver.matches(npm, v) { print("  " + semver.text(v)); }
    }
    print(semver.text(option_ok_or(semver.min_satisfying(semver.requirement(">=1.3.5, <2")?, versions), "no match")?));
    ok(())
}
```

```text
>=1.3.0 <2.0.0-0
minimum 1.3.0
1.4.0
>=1.0.0 <1.4.0-0 || >=2.0.0-rc.0 <3.0.0-0
  1.0.0
  1.3.1
  2.0.0-rc.1
  2.0.0
1.4.0
```

Both syntaxes reject a prerelease unless a comparator in the same alternative names a prerelease of the same `MAJOR.MINOR.PATCH`. Here `1.4.0-beta.1` is excluded, while `2.0.0-rc.1` matches because the second alternative names `2.0.0-rc.0`. An upper bound ending in `-0` excludes every prerelease of that version.

### `semver.requirement`

Read a Cargo requirement. Comparators use `^`, `~`, `=`, `>`, `>=`, `<` or `<=` and are separated by commas. A bare version means `^`, while a bare wildcard such as `1.2.*` or `*` fixes only the numbers it names. `^1.2.3` allows `>=1.2.3 <2.0.0-0`, `^0.2.3` allows `>=0.2.3 <0.3.0-0` and `~1.2` allows `>=1.2.0 <1.3.0-0`. A partial caret tests only its written prefix, so `^1.2, >=1.2.0-alpha` includes `1.2.0-beta`. An empty requirement and input longer than 4,096 bytes are errors.

### `semver.range`

Read an npm range. `||` separates alternatives and whitespace separates comparators within one. `A - B` includes both ends, and a partial upper end such as `2.3` allows all of `2.3.x`. A bare version, `x`, `X` or `*` wildcard matches what it fixes, a leading `v` is ignored and `~>` means `~`. An empty alternative matches every release. Within a set, `*` contributes no lower bound. For example, `* >=0.0.0-alpha` includes `0.0.0-alpha`. Tabs and line breaks also separate comparators.

### `semver.matches`

Return true when any alternative of the [requirement](../api-types.md#semverrequirement) accepts the version. Every comparator in that alternative must hold, and a prerelease also needs a comparator that names a prerelease of the same `MAJOR.MINOR.PATCH`.

### `semver.max_satisfying`

Return the highest matching version, or `none()`. On ties the first such version wins.

### `semver.min_satisfying`

Return the lowest matching version, or `none()`. On ties the first such version wins.

### `semver.comparators`

Return the alternatives of a requirement. Each holds the primitive comparators that must all hold.

### `semver.Comparator`

One primitive bound with `text op` of `=`, `>`, `>=`, `<` or `<=` and a `semver.Version version`.

### `semver.describe`

Format the lowered requirement in npm syntax, with spaces between comparators and ` || ` between alternatives.
