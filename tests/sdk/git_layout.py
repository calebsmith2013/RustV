# SPDX-License-Identifier: GPL-3.0-only
"""Check the Git adapter's 64-bit layout assertions against the C headers."""
import argparse
import os
from pathlib import Path
import re
import shlex
import subprocess

ROOT = Path(__file__).resolve().parents[2]


def assertions(source):
    yield "LIBGIT2_VERSION_MAJOR == 1 && LIBGIT2_VERSION_MINOR == 9"
    yield "sizeof(void *) == 8"
    for line in source.splitlines():
        line = line.strip()
        if line.startswith("pub const GIT_"):
            name, value = line.split(" = ")
            # Checkout flags can be written as a single shifted bit.
            literal, shift, width = value.removesuffix(";").partition(" << ")
            number = int(literal) << int(width) if shift else int(literal)
            yield f"{name.split(':')[0].split()[-1]} == {number}"
        if line.startswith("assert!("):
            body = line.removeprefix("assert!(").removesuffix(");")
            body = re.sub(r"\bBackend\b", "git_config_backend", body)
            body = re.sub(r"\bMemoryOptions\b", "git_config_backend_memory_options", body)
            body = re.sub(r"\bEntry\b", "git_config_entry", body)
            body = re.sub(r"\bRow\b", "git_config_backend_entry", body)
            body = re.sub(r"\bIterator\b", "git_config_iterator", body)
            body = re.sub(r"\bFilter\b", "git_filter", body)
            body = re.sub(r"\bOidArray\b", "git_oidarray", body)
            body = re.sub(r"\bSignature\b", "git_signature", body)
            body = re.sub(r"\bGitWhen\b", "git_time", body)
            body = re.sub(r"\bTrailer\b", "git_message_trailer", body)
            body = re.sub(r"\bTrailerArray\b", "git_message_trailer_array", body)
            body = re.sub(r"\bIndexEntry\b", "git_index_entry", body)
            body = body.replace("DiffFile", "git_diff_file").replace("DiffDelta", "git_diff_delta")
            body = re.sub(r"size_of::<(\w+)>\(\)", r"sizeof(\1)", body)
            body = re.sub(r"align_of::<(\w+)>\(\)", r"_Alignof(\1)", body)
            yield body.replace("offset_of!(", "offsetof(")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cc", default=os.environ.get("CC", "cc"), help="C11 compiler command")
    parser.add_argument("--include", type=Path, help="alternate directory containing git2.h")
    args = parser.parse_args()
    include = args.include
    if include is None:
        pin = ROOT / "build/git_engine.id"
        if not pin.is_file():
            parser.error("build the full SDK or select a header directory with --include")
        key = pin.read_text(encoding="ascii").strip()
        if not re.fullmatch("[a-f0-9]{64}", key):
            parser.error("invalid Git engine source ID")
        include = ROOT / "build/git-engine" / key / "libgit2/include"
    if not (include / "git2.h").is_file():
        parser.error(f"missing {include / 'git2.h'}")
    source = (ROOT / "stdlib/modules/git/git_system.rv").read_text(encoding="utf-8")
    source += (ROOT / "stdlib/git_driver/filters.rv").read_text(encoding="utf-8")
    source += (ROOT / "stdlib/git_driver/oid.rv").read_text(encoding="utf-8")
    source += (ROOT / "stdlib/git_driver/signatures.rv").read_text(encoding="utf-8")
    source += (ROOT / "stdlib/git_driver/buffers.rv").read_text(encoding="utf-8")
    source += (ROOT / "stdlib/git_driver/values.rv").read_text(encoding="utf-8")
    source += (ROOT / "stdlib/git_driver/backend.rv").read_text(encoding="utf-8")
    # Private bitfield packing differs between the Windows and Unix ABIs.
    # A system installation supplies public headers only.
    private = include.parent / "src/libgit2/commit_list.h"
    node = ""
    if private.is_file():
        header = private.read_text(encoding="utf-8")
        start = header.index("#define FLAG_BITS")
        end = header.index("} git_commit_list_node;", start) + len("} git_commit_list_node;")
        node = (header[start:end] + "\n" +
                "typedef git_commit_list_node WalkNode;\n"
                "#ifdef _WIN32\ntypedef uint32_t Marks;\n#else\ntypedef uint16_t Marks;\n#endif\n")
        source += (ROOT / "stdlib/git_driver/divergence.rv").read_text(encoding="utf-8")
        # Compile the pinned declarations alongside the public backend.
        def declaration(path, first, last):
            raw = path.read_text(encoding="utf-8")
            start = raw.index(first)
            end = raw.index(last, start) + len(last)
            return raw[start:end] + "\n"

        util = private.parent.parent / "util"
        node += "#include <git2/sys/refdb_backend.h>\n"
        node += "typedef int32_t git_atomic32;\n"
        node += declaration(util / "util.h", "typedef struct {\n\tgit_atomic32 refcount;", "} git_refcount;")
        node += declaration(util / "vector.h", "typedef int (*git_vector_cmp)", "} git_vector;")
        node += declaration(private.with_name("reflog.h"), "struct git_reflog_entry {", "git_vector entries;\n};")
        node += declaration(private.with_name("refdb.h"), "struct git_refdb {", "};")
        node += ("typedef git_reflog Log;\ntypedef git_reflog_entry LogEntry;\n"
                 "typedef git_refdb RefStore;\ntypedef git_refdb_backend LogBackend;\n")
        source += (ROOT / "stdlib/git_driver/reflog.rv").read_text(encoding="utf-8")
        node += "#ifndef GIT_FLEX_ARRAY\n#define GIT_FLEX_ARRAY\n#endif\n"
        node += declaration(private.with_name("refs.h"), "struct git_reference {", "\n};")
        node += ("typedef git_reference Reference;\ntypedef git_reference_iterator RefCursor;\n"
                 "typedef git_refcount RefCount;\n")
        source += (ROOT / "stdlib/git_driver/refdb.rv").read_text(encoding="utf-8")
        node += declaration(private.with_name("fetchhead.h"), "typedef struct git_fetchhead_ref {",
                            "} git_fetchhead_ref;")
        node += declaration(util / "net.h", "typedef struct git_net_url {", "} git_net_url;")
        node += "typedef git_fetchhead_ref FetchHead;\ntypedef git_net_url NetUrl;\n"
        source += (ROOT / "stdlib/git_driver/fetchhead.rv").read_text(encoding="utf-8")



    checks = list(assertions(source))
    if len(checks) < 60:
        raise ValueError("expected the Git adapter's constants and layout assertions")
    program = "#include <stddef.h>\n#include <git2.h>\n#include <git2/sys/filter.h>\n#include <git2/sys/config.h>\n" + node + "".join(
        f'_Static_assert({expr}, "{expr}");\n' for expr in checks)
    subprocess.run([*shlex.split(args.cc), "-I", include, "-std=c11", "-fsyntax-only", "-x", "c", "-"],
                   text=True, input=program, check=True)
    print(f"Checked {len(checks)} Git ABI assertions with {args.cc}")


if __name__ == "__main__":
    main()
