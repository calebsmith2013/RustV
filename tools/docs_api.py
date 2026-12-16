"""Build a searchable call index from the compiler registry and SDK exports."""
from pathlib import Path
import re
from lantern_interface import bindings
import sdk_packages

ROOT = Path(__file__).resolve().parents[1]
STDLIB = ROOT / "stdlib/modules"
SDK_PACKAGES = tuple(sdk_packages.GUIDES)


def modules():
    compiler = (ROOT / "bootstrap/compiler.rs").read_text()
    registry = compiler.split("const STANDARD_MODULES:", 1)[1].split("= &[", 1)[1].split("];", 1)[0]
    return re.findall(r'"([a-z_]+)"', registry)


def target_profiles(api):
    """Read the driver's actual import lists for the offline project view."""
    portable = (ROOT / "bootstrap/targets.rs").read_text()
    web = (ROOT / "bootstrap/web.rs").read_text()
    known = set(modules())

    def names(source, start, end):
        body = source.partition(start)[2].partition(end)[0]
        found = re.findall(r'"([a-z_]+)"', body)
        if not found or not set(found) <= known or len(set(found)) != len(found):
            raise ValueError(f"check the SDK module list at {start}")
        return sorted(found)

    # The JSON module is portable. Only its optional zstd snapshots need full.
    snapshots = ["json.read_zstd", "json.store_zstd"]
    if not set(snapshots) <= {item["name"] for item in api}:
        raise ValueError("check JSON snapshot call availability")
    return {
        "full": names(portable, "fn supports(module:", "\n}"),
        "graphics": names(portable, "const GRAPHICS:", "];"),
        "compiledWeb": names(web, "const MODULES:", "];"),
        "fullCalls": snapshots,
    }


def split_args(args):
    """Split a parameter list without splitting tuples or generic type arguments."""
    level, start = 0, 0
    for index, char in enumerate(args):
        if char in "<([":
            level += 1
        elif char in ">)]" and (char != ">" or args[index - 1] != "-"):
            level -= 1
        elif char == "," and not level:
            yield args[start:index]
            start = index + 1
    if args[start:].strip():
        yield args[start:]


def arguments_after(signature):
    """Match the parameter list, including any nested callback types."""
    angle = 0
    for index, char in enumerate(signature):
        if char == "<":
            angle += 1
        elif char == ">" and signature[index - 1] != "-":
            angle -= 1
        elif not angle and char == "(":
            start = index + 1
            break
    else:
        raise ValueError(signature)
    level = 1
    for index in range(start, len(signature)):
        char = signature[index]
        if char == "(":
            level += 1
        elif char == ")":
            level -= 1
        if level == 0:
            result = signature[index + 1:].strip().removeprefix("->").strip()
            return signature[start:index], result or "()"
    raise ValueError(signature)


def rust_exports(text, prefix="rv_", selected=None, *, top_level=False):
    # Only free functions are part of the core prelude. An associated
    # method (e.g. a borrowed read) may share the public function's name.
    start = r"(?m)^" if top_level else r"\b"
    for match in re.finditer(start + r"pub\s+(?:async\s+)?fn\s+" + prefix + r"(\w+)\b", text):
        name = match[1]
        if name[0].isupper() or (selected is not None and prefix + name not in selected):
            continue
        header = text[match.end():].split("{", 1)[0].split("where", 1)[0]
        args, result = arguments_after(header)
        names, types = [], []
        for part in split_args(args):
            raw, sep, typ = part.partition(":")
            arg = raw.strip().removeprefix("mut ").removeprefix("p_")
            if not sep or not re.fullmatch(r"[a-zA-Z_]\w*", arg):
                raise ValueError(f"unrecognized parameter of {name}: {part}")
            names.append(arg)
            types.append(typ)
        yield name, names, types, result


def with_includes(source, directory):
    """Expand local Rust includes once, even when a transport shares its framing code."""
    parts = [source]
    seen = set()
    for part in parts:
        for filename in re.findall(r'include!\("(\w+\.rs)"\)', part):
            if filename not in seen:
                seen.add(filename)
                parts.append((directory / filename).read_text())
    return "\n".join(parts)


def module_sources(source, directory):
    """Follow local includes and public re-exports, including renamed source files."""
    source = with_includes(source, directory)
    yield source, None
    paths = {name: filename for filename, name in re.findall(
        r'#\[path\s*=\s*"(\w+\.rs)"\]\s*mod (\w+);', source)}
    for part, names in re.findall(r"pub use (?:super::)?(\w+)::([^;]+);", source):
        path = directory / paths.get(part, part + ".rs")
        if not path.exists() or part.endswith("_unavailable"):
            continue  # External dependencies, generated RustV and platform stubs.
        selected = None if names == "*" else set(re.findall(r"\b\w+\b", names))
        yield with_includes(path.read_text(), directory), selected


RUSTV_MODULES = ("algorithms", "binary", "collections", "editing", "geo", "graph", "grid", "history", "io", "iter", "matrix", "music", "numeric", "option", "parallel", "pcm", "ranges", "resample", "result", "stats", "streams", "test", "tween", "unicode")


def lantern_sources():
    core = ROOT / "core"
    yield from sorted(core.glob("lantern*.rv"))
    yield core / "texture_pixel.rv"


def rustv_headers(code):
    """Return public declarations and their type parameters in source order."""
    for match in re.finditer(r"^(fn|(?:(?:copy|eq|ord) )*struct) (\w+)(?:<([^>]+)>)?\(", code, re.MULTILINE):
        params = [arg.partition(":")[0].strip() for arg in split_args(match[3] or "")]
        yield match, params


def rustv_exports(source):
    # Match balanced callback parentheses before looking for the return type.
    # A positional record also contributes a callable constructor.
    code = source.read_text()
    for match, params in rustv_headers(code):
        end = code.index("{" if match[1] == "fn" else ";", match.end())
        args, result = arguments_after(code[match.end() - 1:end])
        names, types = [], []
        for arg in split_args(args):
            typ, name = arg.strip().rsplit(maxsplit=1)
            names.append(name)
            # A mutable value parameter is still passed by value, but a
            # stateful callback borrows captures across invocations.
            types.append(typ if typ.startswith("mut fn(") else typ.removeprefix("mut "))
        if match[1] != "fn":
            result = match[2]
            if params:
                result += "<" + ", ".join(params) + ">"
        yield match[2], names, types, result


ATOMIC = {
    "sdl::Vertex": "sdl.Vertex",
    "sdl::Rect": "sdl.Rect",
    "sdl::IndexSpec": "sdl.IndexSpec",
    "rv_Vec2": "lantern.Vec2", "rv_Vec3": "lantern.Vec3",
    "String": "text", "PathBuf": "path", "u64": "int", "()": "unit", "Image": "image",
    "Arc<[u8]>": "bytes", "glb::Handle": "model", "RvMount": "Mount", "RvSpace": "Space",
    "serde_json::Value": "json.Value", "super::git::HttpsCredentials": "git.HttpsCredentials",
    "super::regex::Pattern": "regex.Pattern",
}
CONTAINERS = {
    "Option": "option", "Result": "result", "RvList": "list", "RvArray": "array", "RvBox": "box", "RvMap": "map", "RvSet": "set",
    "RvMapKeys": "map_key_view", "RvMapValues": "map_value_view",
}


def type_name(group, raw):
    """Display types as RustV spells them, hiding native task and buffer storage."""
    if raw.strip().startswith("mut fn("):
        return "mut " + type_name(group, raw.strip().removeprefix("mut "))
    word = re.sub(r"\s+", "", raw).removeprefix("rustv_std::").removeprefix("prelude::")
    word = re.sub(r"<'_(?:,'_)*>$", "", word)
    if word in ATOMIC:
        return ATOMIC[word]
    if word.startswith("(") and word.endswith(")"):
        items = [type_name(group, part) for part in split_args(word[1:-1])]
        return "(" + ", ".join(items) + ("," if len(items) == 1 else "") + ")"
    word = word.removeprefix("super::").removeprefix("std::path::").removeprefix("std::sync::")
    if word in ATOMIC:
        return ATOMIC[word]
    if word.startswith(("implAsyncFn(", "implAsyncFnOnce(", "implAsyncFnMut(", "implFn(", "fn(")):
        params, output = arguments_after(word)
        inputs = ", ".join(type_name(group, raw) for raw in split_args(params))
        mode = "mut " if word.startswith("implAsyncFnMut(") else ""
        return f"{mode}fn({inputs}) -> {type_name(group, output)}"
    if group in ("sqlite", "sqlite_store") and word == "Value":
        return "json.Value"
    if group == "task" and word == "TryJob":
        return "fn(T) -> result<U>"
    if word == "F":
        # These callbacks return a future in Rust and a plain value in RustV.
        if group == "lantern":
            return "mut fn(lantern.Frame, lantern.Input, S) -> result<option<S>>"
        if group == "task":
            return "fn(T) -> U"
        if group == "http":
            return "fn(http.Request) -> result<http.Reply>"
    if word.endswith(">"):
        base, _, inner = word[:-1].partition("<")
        parts = [type_name(group, part) for part in split_args(inner)]
        if base == "TaskFuture":
            return parts[0]
        if base == "Result" and parts[-1] == "text":
            parts.pop()
        prefix = CONTAINERS[base] if base in CONTAINERS else type_name(group, base)
        return f"{prefix}<{', '.join(parts)}>"
    if word in ("Reader", "Writer") and group in ("regex", "hash"):
        return "io." + word
    if word in ("task::Receiver", "task::Sender"):
        return word.replace("::", ".")
    if group == "unicode" and word == "View":
        return "text.View"
    if group == "docopt" and word == "Diagnostic":
        return "cli.Diagnostic"
    if group in ("csv", "stats") and word in ("Row", "Rows"):
        return "list<bytes>" if word == "Row" else "list<list<bytes>>"
    word = word.removeprefix("rv_")
    if re.fullmatch(r"[A-Z]\w+", word) and group != "core":
        return f"{group}.{word}"
    return word


def import_line(group, name):
    if group in SDK_PACKAGES:
        return f"use sdk {group};"
    if name == "sdk_path":
        return "use std process;"
    return {
        "core": "",
        "lantern": "use lantern;",
        "engine": "use lantern engine;",
        "native": "use native;",
    }.get(group, f"use std {group};")


def rust_records(group, source, selected):
    """RustV can read the public p_ fields of exported Rust records."""
    for name, body in re.findall(r"\bpub\s+struct\s+(\w+)(?:<[^>]+>)?\s*\{([^}]*)\}", source):
        if selected is not None and name not in selected:
            continue
        fields = []
        for part in split_args(body):
            field = re.search(r"\bpub\s+p_(\w+)\s*:\s*(.+)", part, re.DOTALL)
            if field:
                fields.append(f"{type_name(group, field[2])} {field[1]}")
        if fields:
            yield type_name(group, name), fields


def collect(*, records=None):
    """Collect call signatures and optionally the fields of exported records."""
    index = {}
    lib = (STDLIB / "lib.rs").read_text()
    inline = dict(re.findall(r"^pub mod (\w+) \{(.*?)^\}", lib, re.MULTILINE | re.DOTALL))

    def add(group, entries, platform="standard"):
        for name, args, types, result in entries:
            full = name if group == "core" else f"{group}.{name}"
            if full in index and "_" in args:
                continue
            item = dict(name=full, args=args, module=group, platform=platform,
                        statement=import_line(group, full),
                        types=[type_name(group, raw) for raw in types],
                        returns=type_name(group, result))
            if platform == "sdk" and result.startswith("TaskFuture<"):
                item["awaitRust"] = True
            # Positional RustV record constructors use the field names and types.
            if records is not None and name[0].isupper() and full == item["returns"].partition("<")[0]:
                records[full] = [f"{typ} {arg}" for typ, arg in zip(item["types"], args, strict=True)]
            index[full] = item

    def add_rust(group, source, platform, directory=None, prefix="rv_"):
        parts = module_sources(source, directory) if directory else [(source, None)]
        for text, selected in parts:
            add(group, rust_exports(text, prefix, selected, top_level=group == "core"), platform)
            if records is not None:
                records.update(rust_records(group, text, selected))

    for group in SDK_PACKAGES:
        source = ROOT / "stdlib/packages" / group / "lib.rs"
        add_rust(group, source.read_text(), "sdk", prefix="")
    for group in modules():
        directory = STDLIB
        if group in ("parquet", "audio"):
            directory = ROOT / "stdlib" / group
            source = (directory / "lib.rs").read_text()
        elif group in inline:
            source = inline[group]
        else:
            source = (STDLIB / f"{group}.rs").read_text()
        add_rust(group, source, "standard", directory)
        if group in ("glob", "csv", "time"):
            selected = {"glob": "paths", "csv": "row", "time": "now_rfc3339"}[group]
            add(group, (entry for entry in rustv_exports(ROOT / "core" / f"{group}.rv") if entry[0] == selected))
        if group in RUSTV_MODULES:
            add(group, rustv_exports(ROOT / "core" / f"{group}.rv"))
        if group == "error":
            # The compiler inserts a source location at each call site.
            add(group, [("here", [], [], "Location"),
                        ("trace", ["outcome", "message"], ["Result<T,Error>", "String"], "Result<T,Error>")])
        if group == "time":
            add(group, [("sleep", ["ms"], ["int"], "unit")])
        if not any(item["module"] == group for item in index.values()):
            raise ValueError(f"no API entries for {group}")
    for part in ("runtime", "scalar", "pure", "collections", "maps", "sets", "system", "texture", "png", "glb"):
        source = ROOT / "bootstrap" / f"{part}.rs"
        if part == "maps" and not source.is_file():
            continue  # Some SDK revisions declare map operations in collections.rs.
        add_rust("core", source.read_text(), "core")
    sorting = (ROOT / "bootstrap/sorting.rs").read_text()
    add("core", (entry for entry in rust_exports(sorting) if entry[0] == "list_is_sorted"), "core")
    add("core", [
        ("print", ["message"], ["text"], "unit"), ("sleep", ["ms"], ["int"], "unit"),
        ("embed_bytes", ["file"], ["text"], "bytes"),
        ("embed_text", ["file"], ["text"], "text"),
        ("some", ["value"], ["T"], "option<T>"), ("none", [], [], "option<T>"),
        ("ok", ["value"], ["T"], "result<T,E>"), ("err", ["error"], ["E"], "result<T,E>"),
        ("list", [], [], "list<T>"), ("map", [], [], "map<K,V>"), ("set", [], [], "set<T>"),
        ("set_insert", ["items", "value"], ["set<T>", "T"], "bool"),
        ("set_remove", ["items", "value"], ["set<T>", "T"], "bool"),
        ("set_clear", ["items"], ["set<T>"], "unit"),
        ("push", ["items", "value"], ["list<T>", "T"], "unit"),
        ("list_replace", ["items", "index", "value"], ["list<T>", "int", "T"], "option<T>"),
        ("byte_replace", ["data", "index", "value"], ["bytes", "int", "int"], "option<int>"),
        ("list_truncate", ["items", "length"], ["list<T>", "int"], "unit"),
        ("list_extend", ["items", "other"], ["list<T>", "list<T>"], "unit"),
        ("list_pop", ["items"], ["list<T>"], "option<T>"),
        ("list_sort", ["items"], ["list<T>"], "unit"),
        ("list_sort_unstable", ["items"], ["list<T>"], "unit"),
        ("list_dedup", ["items"], ["list<T>"], "unit"),
        ("list_reverse", ["items"], ["list<T>"], "unit"),
        ("list_insert", ["items", "index", "value"], ["list<T>", "int", "T"], "unit"),
        ("list_remove", ["items", "index"], ["list<T>", "int"], "T"),
        ("list_swap_remove", ["items", "index"], ["list<T>", "int"], "T"),
        ("list_split_off", ["items", "index"], ["list<T>", "int"], "list<T>"),
        ("list_swap", ["items", "first", "second"], ["list<T>", "int", "int"], "unit"),
        ("sorted_by", ["items", "key", "limit?"], ["list<T>", "impl Fn(T) -> K", "int"], "list<T>"),
        ("sorted_with", ["items", "before"], ["list<T>", "impl Fn(T,T) -> bool"], "list<T>"),
        ("put", ["entries", "key", "value"], ["map<K,V>", "K", "V"], "unit"),
        ("map_set", ["entries", "key", "value"], ["map<K,V>", "K", "V"], "option<V>"),
        ("map_clear", ["entries"], ["map<K,V>"], "unit"),
        ("map_take", ["entries", "key"], ["map<K,V>", "K"], "option<V>"),
        ("text_append", ["value", "suffix"], ["text", "text"], "unit"),
        ("text_push_codepoint", ["value", "code"], ["text", "int"], "bool"),
        ("text_clear", ["value"], ["text"], "unit"),
        ("sdk_path", [], [], "path"),
        ("borrow", ["value"], ["T"], "&T"),
        ("owned", ["value"], ["&T"], "U"),
        ("rust_result", ["value"], ["result<T,E>"], "result<T>"),
        ("await_rust", ["future"], ["Future<T>"], "T"),
    ], "core")
    for source in lantern_sources():
        add("lantern", rustv_exports(source), "core")
    for source in bindings(ROOT):
        add_rust("lantern", source.read_text(), "engine")
    for source in sorted((ROOT / "native/lantern").glob("*.rv")):
        add("lantern", rustv_exports(source), "engine")
    for source in ("native/engine.rs", "native/canvas.rs"):
        add_rust("engine", (ROOT / source).read_text(), "engine")
    # Both native backends share the byte comparisons. Use the C ABI
    # declarations for the common operations and the public argument names.
    abi = (ROOT / "bootstrap/abi.rs").read_text()
    sources = dict.fromkeys(re.findall(r'include_str!\("(abi_\w+\.rs)"\)', abi))
    memory = "\n".join((ROOT / "bootstrap" / part).read_text() for part in sources
                       if part not in {"abi_runtime.rs", "abi_slices.rs"})
    add_rust("native", memory, "native")
    for read, write, value in re.findall(r"access!\(rv_(\w+), rv_(\w+), \w+, (\w+)\);", memory):
        add("native", [(read, ["view", "offset"], ["View", "int"], value),
                       (write, ["output", "offset", "value"], ["Buffer", "int", value], "bool")], "native")
    mutations = (ROOT / "bootstrap/mutations.rs").read_text()
    for name in re.findall(r'"(\w+)" => Self::', mutations):
        index[name]["mutates"] = True
    return [index[key] for key in sorted(index)]
