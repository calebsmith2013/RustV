"""Build a searchable call index from the compiler registry and SDK exports."""
from pathlib import Path
import re
from lantern_interface import bindings
import sdk_packages

ROOT = Path(__file__).resolve().parents[1]
STDLIB = ROOT / "stdlib/modules"
SDK_PACKAGES = tuple(sdk_packages.GUIDES)
TEXTURE_SOURCE = ROOT / "stdlib/runtime/texture_adapter.rv"
MEDIA_SOURCES = (TEXTURE_SOURCE, ROOT / "stdlib/runtime/png_adapter.rv", ROOT / "stdlib/runtime/glb_adapter.rv")


def modules():
    compiler = (ROOT / "bootstrap/compiler.rs").read_text()
    registry = compiler.split("const STANDARD_MODULES:", 1)[1].split("= &[", 1)[1].split("];", 1)[0]
    return re.findall(r'"([a-z_][a-z0-9_]*)"', registry)


def target_profiles(api):
    """Attach the same target support the compiler reports for each call."""
    from target_matrix import TARGETS, profiles, read
    calls = {name: (mask, requirement) for kind, name, mask, requirement in read() if kind == "call"}
    for item in api:
        if item["name"] not in calls:
            raise ValueError(f"update bootstrap/capabilities.api for {item['name']}")
        mask, requirement = calls[item["name"]]
        item["targets"] = [target for target, flag in zip(TARGETS, mask, strict=True) if flag != "-"]
        if requirement != "-":
            item["requires"] = requirement
    return profiles()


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


def rust_exports(text, prefix="rv_", selected=None, *, top_level=False, native=False):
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
            if native:
                typ, sep, raw = part.rpartition(" ")
                # A mutable native parameter is still passed by value.
                typ = typ.removeprefix("mut ")
            else:
                raw, sep, typ = part.partition(":")
            arg = raw.strip().removeprefix("mut ").removeprefix("p_")
            if not sep or not re.fullmatch(r"[a-zA-Z_]\w*", arg):
                raise ValueError(f"unrecognized parameter of {name}: {part}")
            names.append(arg)
            types.append(typ)
        yield name, names, types, result


def with_includes(source, directory):
    """Follow Rust include! paths from the file containing each invocation."""
    parts = [(source, directory)]
    seen = set()
    for part, parent in parts:
        for filename in re.findall(r'include!\("((?:\.\./)?(?:\w+/)*\w+\.rs)"\)', part):
            path = (parent / filename).resolve()
            if path not in seen:
                seen.add(path)
                parts.append((path.read_text(), path.parent))
    return "\n".join(text for text, _ in parts)


# Command modules include the lowered adapter by its generated name. Use
# the same map as the SDK so a clean checkout needs no generated sources.
HOST_INCLUDE = r'include!\(concat!\(env!\("RUSTV_CORE_DIR"\), "/(\w+)\.rs"\)\);'


def host_source(source):
    """Expand direct native includes while retaining nested module boundaries."""
    def replace(match):
        path = sdk_packages.MODULE_HOST.get(match[1])
        return path.read_text() if path else match[0]
    return re.sub("^" + HOST_INCLUDE, replace, source, flags=re.M)


def module_paths(source):
    paths = {name: filename for filename, name in re.findall(
        r'#\[path\s*=\s*"((?:\w+/)*\w+\.rs)"\]\s*(?:pub )?mod (\w+);', source)}
    for name, host in re.findall(r"\bmod (\w+) \{\s*" + HOST_INCLUDE + r"\s*\}", source):
        if host in sdk_packages.MODULE_HOST:
            paths[name] = sdk_packages.MODULE_HOST[host]
    return paths


def module_sources(source, directory, parent_paths):
    """Follow public re-exports, preserving restrictions at every adapter boundary."""
    parts = [(with_includes(host_source(source), directory), directory, None, False)]
    seen = set()
    for text, folder, exported, native in parts:
        yield text, exported, native
        paths = module_paths(text)
        for parent, part, names in re.findall(r"pub use (super::)?(\w+)::([^;]+);", text):
            files = parent_paths if parent else paths
            # Nested adapters can forward types from a generated module.
            # Do not mistake external crate names for sibling source files.
            if native and part not in files:
                continue
            path = folder / files.get(part, part + ".rs")
            if not path.is_file() or part.endswith("_unavailable"):
                continue
            selected = exported
            if "*" not in names:
                direct = frozenset(re.findall(r"\b\w+\b", names))
                selected = direct if exported is None else exported & direct
                if not selected:
                    continue
            if (path, selected) in seen:
                continue
            seen.add((path, selected))
            target = with_includes(host_source(path.read_text()), path.parent)
            if path.suffix == ".rv":
                parts.append((target, path.parent, selected, True))
            else:
                yield target, selected, False


RUSTV_MODULES = ("algorithms", "archive", "arduino", "atlas", "audio", "autodiff", "avi", "bigdecimal", "binary", "buffer", "bytes", "calendar", "case", "cbor", "cli", "collections", "color", "compression", "crc", "cron", "crypto", "csv", "datagrid", "db", "decimal", "devices", "devicetree", "diff", "disk", "docopt", "dotenv", "dsp", "editing", "elf", "encoding", "env", "fat", "firmware", "forms", "fs", "fuzzy", "geo", "glob", "graph", "grid", "hash", "hdf5", "history", "html", "http", "http_stream", "humanize", "ids", "initrd", "io", "iter", "json", "layout", "log", "math", "matrix", "modbus", "mqtt", "mssql", "multiboot", "multipart", "music", "mysql", "navigation", "net", "neural", "numeric", "option", "packed", "packet", "parallel", "parquet", "pcm", "pe", "physics", "plot", "postgres", "psf", "qr", "random", "ranges", "raster", "regex", "resample", "result", "safetensors", "semver", "sensors", "seq", "sketch", "source", "sse", "stats", "streams", "strokes", "tar", "task", "tensor", "terminal", "test", "text", "time", "tokenizer", "toml", "tracing", "transformer", "tween", "uefi", "ui", "unicode", "url", "uuid", "vision", "wav", "webapp", "wire", "xml")


# These workers and codecs borrow callbacks, record metadata or streams.
# Take the user-facing parameter names and types from the SDK adapter
# while retaining the RustV implementation for source links and tests.
ADAPTER_SIGNATURES = {
    "encoding.open_aes256_gcm",
    "error.here", "error.trace",
    "sdl.load_wav", "sdl.save_wav", "sdl.audio_stream", "sdl.push_audio", "sdl.finish_audio",
    "sdl.remap_audio", "sdl.convert_audio",
    "sdl.memory", "sdl.writer", "sdl.tell", "sdl.stream_size", "sdl.seek", "sdl.contents",
    "sdl.read_bytes", "sdl.read_exact", "sdl.write_bytes", "sdl.read_uint", "sdl.read_int",
    "sdl.write_uint", "sdl.write_int",
    "document.extract", "document.extract_for", "document.capabilities", "document.profile",
    "desktop.open", "desktop.virtual", "desktop.resume_virtual", "desktop.next", "desktop.update", "desktop.snapshot",
    "hash.pool", "hash.read", "hash.mapped",
    "process.executable",
    "process.shell_text", "process.finish", "process.run_inherited", "process.next_line",
    "process.start_program", "process.start_self", "process.pipe_self", "process.background_self",
    "process.pipe_read", "process.pipe_write", "process.pipe_wait",
    "lfs.sync", "lfs.sync_https",
    "lfs.checkout_step", "lfs.checkout_step_https", "lfs.checkout_step_ssh",
    "git.status_report",
    "git.commit", "git.head_commit", "git.blob", "git.snapshot_text", "git.sha256_checkout",
    "git.open", "git.https_credentials", "git.clone", "git.clone_public", "git.clone_https",
    "git.clone_external", "git.fetch_external",
    "git.fetch_update_public", "git.fetch_update_https", "git.update_public", "git.update_https",
    "git.mirror",
    "git.update_status",
    "git.fetch_update", "git.fetch_update_at", "git.update",
    "git.apply_update",
    "git.working_files", "git.worktrees", "git.blob_size",
    "git.head", "git.bounded_head", "git.limits",
    "test.expect", "test.equal", "test.not_equal", "test.close", "test.close64",
    "test.advance", "test.event",
    "http.client", "http.read_bytes", "http.read_text", "http.read_chunk", "http.close",
    "http.listen", "http.serve",
    "net.ws_connect", "net.ws_accept", "net.ws_accept_origin",
    "net.listener_close", "net.tcp_accept", "net.tcp_close", "net.udp_close",
    "crypto.verify_hmac_sha256",
    "task.deadline", "task.is_cancelled", "task.cancel", "task.cancellation", "task.child", "task.wait_cancelled",
    "task.wait_cancelled_timeout", "task.send_until",
    "task.timeout", "task.run_until",
    "task.next_timeout", "task.next_until",
    "task.group", "task.submit", "task.pending", "task.cancel_group", "task.next",
    "task.receive_timeout", "task.receive_until",
    "task.channel", "task.channel_of", "task.receive", "task.close",
    "task.pool", "task.close_pool", "task.pool_size", "task.worker_index", "task.scope", "task.fork",
    "task.send", "task.try_send", "task.send_timeout", "task.try_receive",
    "task.select_timeout", "task.select_until",
    "task.select", "task.select_pair",
    "task.retry", "task.retry_until",
    "task.try_map", "task.map_limit", "task.parallel_map",
    "task.gather", "task.try_gather", "task.mark", "task.marked", "task.take_mark", "task.signals",
    "task.cache", "task.cache_get", "task.cache_put", "task.cache_peek", "task.cache_clear",
    "task.cache_remove", "task.cache_keys", "task.slot_publish", "task.slot", "task.slot_read",
    "io.local_read_line", "io.local_write_line", "io.local_forward_stdin", "io.local_bind", "io.local_connect", "io.local_accept", "io.local_timeout",
    "io.write", "io.write_bytes", "io.write_text", "io.flush",
    "io.with_reader", "io.with_writer",
    "io.stage", "io.stage_detailed", "io.commit", "io.commit_detailed", "io.discard",
    "io.commit_until", "io.commit_until_detailed",
    "io.open", "io.open_detailed", "io.open_text_file",
    "io.tail_lines", "io.prompt_line", "io.secret_line",
    "io.close", "io.tell", "io.peek_byte", "io.read_byte", "io.read_stdin",
    "io.next_line", "io.next_line_bounded", "io.read_until",
    "io.read_chunk", "io.read_chunk_detailed", "io.read_up_to", "io.read_exact",
    "io.read_all", "io.read_remaining", "io.seek", "io.seek_tail", "io.skip",
    "glob.open", "glob.next",
    "fs.watcher", "fs.watch_next", "fs.watch_change",
    "fs.lock", "fs.lock_dir",
    "fs.digest", "fs.sha256_stamped", "fs.scoped_file_info",
    "fs.display", "fs.to_text",
    "fs.exists", "fs.is_directory", "fs.canonical", "fs.remove_file",
    "fs.create_dirs",
    "fs.temporary_in",
    "fs.relative_to", "fs.empty", "fs.os_equal",
    "fs.join", "fs.join_path", "fs.append_os", "fs.with_file_name",
    "fs.parent", "fs.file_name", "fs.file_stem", "fs.extension",
    "fs.stage_text", "fs.update_text", "fs.publish_staged",
    "fs.file_stamp", "fs.entry_exists", "fs.entries", "fs.remove_stamped",
    "fs.build_dir", "fs.keep_dir", "fs.publish_dir", "fs.discard_dir",
    "fs.copy_file", "fs.copy_tree",
    "fs.walk_regular", "fs.read_scoped_regular",
    "fs.application_dir", "fs.checked_join", "fs.child_directories", "fs.directory", "fs.link_kind",
    "fs.permissions", "fs.sibling",
    "fs.read_bounded_detailed", "fs.read_bounded", "fs.read_regular_bounded", "fs.read_text_bounded",
    "fs.read_stamped", "fs.read_range_stamped", "fs.find_stamped",
    "fs.create_text", "fs.replace_text", "fs.replace_text_with_mode", "fs.replace_text_exact",
    "fs.replace_text_preserving_mode",
    "json.decode", "json.decode_bytes", "json.from_value", "json.decode_at",
    "json.read_zstd", "json.store_zstd",
    "regex.replace_records",
    "csv.columns", "csv.decode", "csv.decode_with", "csv.encode", "csv.encode_with",
    "csv.write", "csv.write_many", "csv.write_record",
    "csv.headers", "csv.read", "csv.read_many", "csv.skip", "csv.read_record", "csv.lookup",
    "csv.indexed", "csv.index_memory", "csv.index_count", "csv.seek",
}

# These RustV records replace read-only host results. Keep their fields
# in the editor without exporting unchecked positional constructors.
READ_ONLY = {"autodiff": ("Carry",), "avi": ("Packet", "Envelope"),
             "devicetree": ("Header",), "hdf5": ("Entry",), "multiboot": ("Header",),
             "crypto": ("Sealed",),
             "http_stream": ("ResponseHead", "Received", "Response", "RequestBlock", "Upload"),
             "bytes": ("SplitPair", "AsciiRun", "AsciiRuns"), "cli": ("Diagnostic",), "csv": ("Dialect",),
             "color": ("Components", "Named", "Iteration", "Palette"), "navigation": ("Route",), "safetensors": ("Entry",), "tokenizer": ("Token",), "physics": ("Body", "Contact", "Event", "Hit"), "forms": ("Conflict", "Field", "PageStep"), "layout": ("Scroll", "Row",), "ui": ("Control", "DisplayInfo", "Event", "Line", "Placement", "Viewport", "Target", "Scrollbar", "Layer", "MenuRow", "Menu",), "webapp": ("Match", "ByteRange",), "devices": ("Poll", "Press", "Rotation", "Summary",), "wire": ("Batch",), "mqtt": ("Packet", "Batch", "Step",), "source": ("Token", "Section",), "firmware": ("Uf2",), "arduino": ("Profile", "Pin", "Serial", "Program", "PinUse", "Wiring"), "elf": ("Member", "Header", "Section", "Segment", "Plan",), "pe": ("Region", "Header",), "uefi": ("Summary",), "disk": ("Legacy", "Header",), "fat": ("Geometry", "Entry", "Report",), "neural": ("Gradient",), "seq": ("Partition",),
             "modbus": ("Query", "Reply", "Change", "Frame", "Batch", "SerialStep", "GatewayStatus", "Dispatch", "Delivery", "GatewayStep"),
             "datagrid": ("Window", "Region", "Draft", "Conflict"), "error": ("Location",), "stats": ("Summary", "Frequency", "Column"),
             "parquet": ("Column", "FileInfo", "Page", "RowGroup"),
             "git": ("Entry", "Snapshot", "HistoryPaths", "HistoryEntry", "HistoryCommits", "GitText",
                     "GrepLine", "GrepResult", "VersionRefs", "StatusPath", "StatusReport", "WorktreeInfo"),
             "net": ("Datagram", "Message"),
             "process": ("CapturedOutput",),
             "pcm": ("Level",),
             "sdl": ("DateTime", "DayInfo", "Roll", "Wave", "AudioSpec", "Rect", "Point", "Vertex",
                     "PixelSpec", "IndexSpec"),
             "sensors": ("Plan", "Climate", "Probe", "Environment", "Observation", "TraceBatch"),
             "plot": ("Mark", "Summary", "Point", "Crossing"),
             "atlas": ("Cut",),
             "vision": ("Plan", "Component", "Segments", "Assignment"),
             "strokes": ("Hit",),
             "dsp": ("Response", "Block", "AudioBlock"),
             "packed": ("Field",), "multipart": ("Batch", "Piece"), "sse": ("Batch", "Replay", "Retention"), "regex": ("Match",), "storage": ("Save",),
             "terminal": ("Colors", "Size"), "text": ("SplitPair",),
             "url": ("Ip", "Network"), "uuid": ("Timestamp",), "wav": ("Info",), "xml": ("Item",)}


def rustv_sources():
    """A target-specific part can add declarations to a public module."""
    for module in RUSTV_MODULES:
        yield module, sdk_packages.core_source(module)
    yield "db", sdk_packages.core_source("db_schema")
    for driver in ("mysql", "postgres", "mssql"):
        yield driver, sdk_packages.core_source("db_client")
    for driver in ("mysql", "postgres"):
        yield driver, sdk_packages.core_source("db_text_protocol")
    yield "mysql", sdk_packages.core_source("mysql_rows")
    yield "mssql", sdk_packages.core_source("tds_rpc")
    yield "mssql", sdk_packages.core_source("tds_session")
    yield "time", ROOT / "core/time/clock_read.rv"
    yield "fs", ROOT / "core/fs/watch_queue.rv"
    yield "fs", ROOT / "core/fs/fs_lexical.rv"
    yield "fs", ROOT / "core/fs/fs_paths.rv"
    yield "fs", ROOT / "core/fs/fs_read.rv"
    yield "fs", ROOT / "core/fs/fs_write.rv"
    yield "fs", ROOT / "core/fs/fs_stream.rv"
    yield "io", ROOT / "core/io/io_read.rv"
    yield "io", ROOT / "core/io/io_write.rv"
    yield "io", ROOT / "core/io/io_send.rv"
    yield "io", ROOT / "core/io/io_frame.rv"
    yield "glob", ROOT / "core/fs/glob_cursor.rv"
    yield "raster", ROOT / "core/raster/raster_resize.rv"
    yield "raster", ROOT / "core/raster/raster_format.rv"
    yield "error", ROOT / "core/error/error.rv"
    yield "error", ROOT / "core/runtime/error_context.rv"
    yield "regex", ROOT / "core/regex/regex_api.rv"
    yield "regex", ROOT / "core/regex/regex_rewrite.rv"
    yield "net", ROOT / "core/net/net_tls.rv"
    yield "net", ROOT / "core/net/net_socket.rv"
    yield "net", ROOT / "core/net/net_lifetime.rv"
    yield "net", ROOT / "core/net/websocket_io.rv"
    yield "net", ROOT / "core/net/net_tds.rv"
    yield "http", ROOT / "core/http/http_client.rv"
    yield "http", ROOT / "core/http/http_cursor.rv"
    yield "http", ROOT / "core/http/http_request.rv"
    yield "http", ROOT / "core/http/http_store.rv"
    yield "http", ROOT / "core/http/http_serve.rv"
    yield "http", ROOT / "core/http/http_tls.rv"
    yield "json", ROOT / "core/json/json_path.rv"
    yield "json", ROOT / "core/json/json_raw.rv"
    yield "json", ROOT / "core/json/json_stream.rv"
    yield "json", ROOT / "core/json/json_records.rv"
    yield "json", ROOT / "core/json/json_encode.rv"
    yield "json", ROOT / "core/json/json_value.rv"
    yield "json", ROOT / "core/json/json_parse.rv"
    yield "json", ROOT / "core/json/json_typed.rv"
    yield "json", ROOT / "core/json/json_snapshot.rv"
    yield "json", ROOT / "core/json/json_access.rv"
    yield "json", ROOT / "core/json/json_compact.rv"
    yield "lfs", ROOT / "core/lfs/lfs_checkout.rv"
    for name in (*sdk_packages.GIT_TREE, *sdk_packages.GIT_HISTORY):
        yield "git", sdk_packages.core_source(name, ROOT)
    yield "git", sdk_packages.core_source("git_exchange", ROOT)
    yield "test", ROOT / "core/test/test_assertions.rv"
    yield "test", ROOT / "core/test/test_fixtures.rv"
    yield "test", ROOT / "core/test/test_schedule.rv"
    yield "document", ROOT / "core/document/document.rv"
    yield "desktop", ROOT / "core/desktop/desktop.rv"
    yield "process", ROOT / "core/runtime/process_io.rv"
    yield "process", ROOT / "core/process/process.rv"
    yield "service", ROOT / "core/service/service.rv"
    for name in ("time", "controls", "stream", "audio", "audio_stream", "audio_frames",
                 "draw", "index", "pixels", "image", "blit"):
        yield "sdl", ROOT / "core/sdl" / f"sdl_{name}.rv"
    yield "system", ROOT / "core/system/system.rv"
    yield "vault", ROOT / "core/vault/vault.rv"
    yield "uefi", ROOT / "core/uefi/uefi_link.rv"
    yield "storage", ROOT / "core/storage/storage.rv"
    yield "storage", ROOT / "core/runtime/storage_list.rv"
    yield "toml", ROOT / "core/toml/toml_document.rv"
    yield "toml", ROOT / "core/toml/toml_edit.rv"
    yield "toml", ROOT / "core/toml/toml_tables.rv"
    yield "toml", ROOT / "core/runtime/record_values.rv"
    yield "toml", ROOT / "core/toml/toml_value.rv"
    yield "toml", ROOT / "core/toml/toml_codec.rv"
    yield "toml", ROOT / "core/toml/toml_records.rv"
    yield "http_stream", ROOT / "core/http/http_content.rv"
    yield "http_stream", ROOT / "core/http/http_response.rv"
    yield "http_stream", ROOT / "core/http/http_tus.rv"
    yield "modbus", ROOT / "core/modbus/modbus_gateway.rv"
    yield "arduino", ROOT / "core/arduino/arduino_pins.rv"
    yield "sensors", ROOT / "core/arduino/sensors_trace.rv"
    yield "autodiff", ROOT / "core/tensor/autodiff_ops.rv"
    yield "autodiff", ROOT / "core/tensor/autodiff_recurrent.rv"
    yield "autodiff", ROOT / "core/autodiff/autodiff_lora.rv"
    yield "transformer", ROOT / "core/transformer/transformer_lora.rv"
    yield "transformer", ROOT / "core/transformer/transformer_batch.rv"
    yield "tensor", ROOT / "core/tensor/tensor_quantized.rv"
    yield "tensor", ROOT / "core/tensor/tensor_spatial.rv"
    yield "tensor", ROOT / "core/tensor/tensor_views.rv"
    yield "tensor", ROOT / "core/tensor/tensor_sparse.rv"
    yield "tensor", ROOT / "core/tensor/tensor_attention.rv"
    yield "tensor", ROOT / "core/tensor/tensor_vectors.rv"
    yield "ui", ROOT / "core/ui/ui_view.rv"
    yield "ui", ROOT / "core/ui/ui_overlay.rv"
    yield "ui", ROOT / "core/ui/ui_canvas.rv"
    yield "ui", ROOT / "core/ui/ui_input.rv"
    yield "ui", ROOT / "core/ui/ui_display.rv"
    yield "forms", ROOT / "core/forms/forms_review.rv"
    yield "forms", ROOT / "core/forms/forms_design.rv"
    yield "forms", ROOT / "core/forms/forms_pages.rv"
    yield "forms", ROOT / "core/forms/forms_draft.rv"
    yield "datagrid", ROOT / "core/datagrid/datagrid_edits.rv"
    yield "webapp", ROOT / "core/webapp/webapp_service.rv"
    yield "webapp", ROOT / "core/webapp/webapp_coding.rv"
    yield "webapp", ROOT / "core/webapp/webapp_json.rv"
    yield "webapp", ROOT / "core/webapp/webapp_document.rv"
    yield "webapp", ROOT / "core/webapp/webapp_room.rv"
    yield "math", ROOT / "core/math/elementary.rv"
    yield "math", ROOT / "core/math/angles.rv"
    yield "math", ROOT / "core/text/math_text.rv"
    yield "text", ROOT / "core/text/text_case.rv"
    yield "text", ROOT / "core/text/text_views.rv"
    yield "text", ROOT / "core/text/text_segments.rv"
    yield "text", ROOT / "core/text/text_ranges.rv"
    yield "text", ROOT / "core/text/text_storage.rv"
    yield "text", ROOT / "core/text/text_decimal.rv"
    yield "bytes", ROOT / "core/bytes/byte_runs.rv"
    yield "bytes", ROOT / "core/bytes/byte_segments.rv"
    yield "csv", ROOT / "core/csv/csv_file.rv"
    yield "csv", ROOT / "core/csv/csv_columns.rv"
    yield "csv", ROOT / "core/csv/csv_output.rv"
    yield "csv", ROOT / "core/csv/csv_cursor.rv"
    yield "csv", ROOT / "core/csv/csv_index.rv"
    for part in ("grapheme", "words", "sentences", "views", "width", "columns", "normalize"):
        yield "unicode", ROOT / f"core/unicode/unicode_{part}.rv"
    yield "color", ROOT / "core/color/color_spaces.rv"
    yield "color", ROOT / "core/color/color_gradient.rv"
    yield "color", ROOT / "core/color/color_distance.rv"
    yield "color", ROOT / "core/color/color_names.rv"
    yield "color", ROOT / "core/color/color_terminal.rv"
    yield "color", ROOT / "core/color/color_parse.rv"
    yield "color", ROOT / "core/color/color_format.rv"
    yield "color", ROOT / "core/color/color_palette.rv"
    yield "random", ROOT / "core/random/seeded.rv"
    yield "random", ROOT / "core/random/random_native.rv"
    yield "url", ROOT / "core/url/url_value.rv"
    yield "url", ROOT / "core/url/url_scope.rv"
    yield "uuid", ROOT / "core/ids/uuid_native.rv"
    yield "hash", ROOT / "core/hash/hash_files.rv"
    yield "hash", ROOT / "core/hash/hash_equal.rv"
    yield "encoding", ROOT / "core/hash/sha1_api.rv"
    yield "encoding", ROOT / "core/hash/sha256_api.rv"
    yield "encoding", ROOT / "core/bytes/utf8_convert.rv"
    yield "encoding", ROOT / "core/crypto/encoding_aes.rv"
    yield "crypto", ROOT / "core/crypto/auth.rv"
    yield "ids", ROOT / "core/ids/object_id.rv"
    yield "ids", ROOT / "core/ids/cuid.rv"
    yield "ids", ROOT / "core/ids/cuid_state.rv"
    yield "stats", ROOT / "core/stats/stats_series.rv"
    yield "stats", ROOT / "core/stats/stats_columns.rv"
    yield "syntax", ROOT / "core/syntax/syntax_tree.rv"
    yield "stats", ROOT / "core/stats/stats_fields.rv"
    yield "stats", ROOT / "core/stats/stats_table.rv"
    yield "task", ROOT / "core/runtime/task_state.rv"
    yield "task", ROOT / "core/runtime/task_schedule.rv"
    yield "task", ROOT / "core/runtime/task_queue.rv"


def lantern_sources(root=ROOT):
    return sdk_packages.lantern_sources(root)


def source_module(code):
    """Read the optional local module name at the start of an SDK source."""
    header = re.match(r"(?:\s|//[^\n]*\n)*module\s+(\w+)\s*;", code)
    return header[1] if header else ""


def rustv_headers(code):
    """Return public declarations and their type parameters in source order."""
    # A named local module exports only declarations marked pub.
    prefix = r"^pub[ \t]+" if source_module(code) else "^"
    for match in re.finditer(prefix + r"(fn|(?:(?:copy|eq|ord) )*struct) (\w+)(?:<([^>]+)>)?\(", code, re.MULTILINE):
        # A RustV library can keep a helper inside the generated module.
        # The enclosing SDK module exports only the public entry points.
        if match[2].startswith("_"):
            continue
        params = [arg.partition(":")[0].strip() for arg in split_args(match[3] or "")]
        yield match, params


def rustv_name(group, symbol):
    """Translate a RustV definition to the name re-exported by its SDK module."""
    # time.rs exports sleep_ms under the reserved runtime name.
    return "sleep" if (group, symbol) == ("time", "sleep_ms") else symbol


def rustv_exports(source, group=None, records=None):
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
            # The presence of a private field removes the constructor.
            # Still describe the public fields, including an empty list
            # for opaque types. Do not expose private names in the SDK.
            if any(ty.startswith("private ") for ty in types):
                if records is not None:
                    records[f"{group}.{result}"] = [
                        f"{type_name(group, ty)} {field}" for ty, field in zip(types, names, strict=True)
                        if not ty.startswith("private ")]
                continue
            if params:
                result += "<" + ", ".join(params) + ">"
        yield rustv_name(group, match[2]), names, types, result


ATOMIC = {
    "sdl::Vertex": "sdl.Vertex",
    "sdl::Rect": "sdl.Rect",
    "sdl::IndexSpec": "sdl.IndexSpec",
    "rv_Vec2": "lantern.Vec2", "rv_Vec3": "lantern.Vec3",
    "String": "text", "PathBuf": "path", "u64": "int", "()": "unit", "Image": "image",
    "Arc<[u8]>": "bytes", "glb::Handle": "model", "RvMount": "Mount", "RvSpace": "Space",
    "serde_json::Value": "json.Value", "super::git::HttpsCredentials": "git.HttpsCredentials",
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
    if group == "compute" and word == "Tensor":
        return "tensor.Tensor"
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
        if base in ("Result", "result") and len(parts) == 2 and parts[-1] == "text":
            parts.pop()
        prefix = CONTAINERS[base] if base in CONTAINERS else type_name(group, base)
        return f"{prefix}<{', '.join(parts)}>"
    if word == "Error" and group in ("io", "fs", "net"):
        return "error.Error"
    if word in ("Reader", "Writer") and group in ("regex", "hash"):
        return "io." + word
    if word in ("task::Receiver", "task::Sender", "task::Cancellation"):
        return word.replace("::", ".")
    if group == "unicode" and word == "View":
        return "text.View"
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


def rust_records(group, source, selected, *, native=False):
    """RustV can read the public p_ fields of exported Rust records."""
    for name, body in re.findall(r"\bpub\s+struct\s+(\w+)(?:<[^>]+>)?\s*\{([^}]*)\}", source):
        if selected is not None and name not in selected:
            continue
        fields = []
        for part in split_args(body):
            if native:
                entry = re.search(r"\bpub\s+(.+)\s+p_(\w+)$", part.strip(), re.DOTALL)
                if entry:
                    fields.append(f"{type_name(group, entry[1])} {entry[2]}")
                continue
            field = re.search(r"\bpub\s+p_(\w+)\s*:\s*(.+)", part, re.DOTALL)
            if field:
                fields.append(f"{type_name(group, field[2])} {field[1]}")
        if fields:
            yield type_name(group, name), fields


NATIVE_INTERFACES = {
    "bytes": ("byte_search.rv",),
    "color": ("adapter.rv",),
    "csv": ("format.rv", "stream.rv"),
    "json": ("model.rv", "typed.rv", "stream.rv", "snapshot.rv"),
    "http": ("http_server.rv",),
    "qr": ("adapter.rv",),
    "random": ("adapter.rv", "seeded.rv"),
    "raster": ("adapter.rv", "filters.rv"),
    "regex": ("replace.rv",),
    "sdl": ("adapter.rv",),
    "test": ("adapter.rv",),
    "text": ("values.rv",),
    "url": ("adapter.rv",),
    "task": ("task_cache.rv", "task_pool.rv", "task_jobs.rv", "task_channels.rv"),
}


def service_exports(path):
    """Return the source kind and public signatures for one optional host package."""
    if (path.parent / "Cargo.toml").is_file():
        return "other", rust_exports(path.read_text(), prefix="", top_level=True, native=True)
    return "rustv", rustv_exports(path)


def collect(*, records=None, rustv_functions=None, service_clients=False):
    """Collect signatures, optionally recording fields and std functions defined in RustV."""
    index = {}
    lib = host_source(with_includes((STDLIB / "lib.rv").read_text(), STDLIB))
    # Command adapters are shared by the standalone and full native libraries.
    commands = (STDLIB / "command_modules.rv").read_text() + "\n" + sdk_packages.MODULE_HOST["host_files"].read_text()
    parent_paths = module_paths(lib + "\n" + commands)
    module = re.compile(r"^pub mod (\w+) \{(.*?)^\}", re.MULTILINE | re.DOTALL)
    native_modules = dict(module.findall(commands))
    inline = {**dict(module.findall(lib)), **native_modules}
    for name, body in inline.items():
        host = re.fullmatch(HOST_INCLUDE, body.strip())
        if host and host[1] in sdk_packages.MODULE_HOST:
            inline[name] = sdk_packages.MODULE_HOST[host[1]].read_text()
            native_modules[name] = inline[name]

    def add(group, entries, platform="standard"):
        for name, args, types, result in entries:
            full = name if group == "core" else f"{group}.{name}"
            if full in index and "_" in args:
                continue
            item = dict(name=full, args=args, module=group, platform=platform,
                        statement=f"use sdk {group};" if platform == "sdk" else import_line(group, full),
                        types=[type_name(group, raw) for raw in types],
                        returns=type_name(group, result))
            if platform == "sdk" and result.startswith("TaskFuture<"):
                item["awaitRust"] = True
            # Positional RustV record constructors use the field names and types.
            if records is not None and name[0].isupper() and full == item["returns"].partition("<")[0]:
                records[full] = [f"{typ} {arg}" for typ, arg in zip(item["types"], args, strict=True)]
            index[full] = item

    def add_rust(group, source, platform, directory=None, prefix="rv_"):
        paths = parent_paths if directory == STDLIB else {}
        parts = module_sources(source, directory, paths) if directory else [(source, None, False)]
        for position, (text, selected, adapter) in enumerate(parts):
            # A re-export can use a different field syntax from its parent.
            native = adapter or (position == 0 and group in native_modules and directory == STDLIB)
            add(group, rust_exports(text, prefix, selected, top_level=group == "core", native=native), platform)
            if records is not None:
                records.update(rust_records(group, text, selected, native=native))

    def add_rustv(group, entries):
        entries = list(entries)
        for entry in entries:
            full = f"{group}.{entry[0]}"
            if full in ADAPTER_SIGNATURES:
                if full not in index:
                    raise ValueError(f"Missing public signature for {full}")
            else:
                add(group, [entry])
        if rustv_functions is not None:
            rustv_functions.update(f"{group}.{name}" for name, *_ in entries if name[0].islower())

    if service_clients:
        # Opt-in host packages have compiler signatures even in a clean
        # checkout. Keep them out of the bundled SDK and playground.
        for path in sorted((ROOT / "stdlib/service_clients").glob("*/lib.rv")):
            _, entries = service_exports(path)
            add(path.parent.name, entries, "sdk")
        compute = (ROOT / "stdlib/compute/lib.rv").read_text(encoding="utf-8")
        add("compute", rust_exports(compute, prefix="", top_level=True, native=True), "sdk")
        if records is not None:
            records.update(rust_records("compute", compute, None, native=True))

    for group in SDK_PACKAGES:
        folder = ROOT / "stdlib/packages" / group
        if group in sdk_packages.NATIVE_PACKAGES:
            source = (folder / "lib.rv").read_text()
            add(group, rust_exports(source, prefix="", top_level=True, native=True), "sdk")
            if records is not None:
                records.update(rust_records(group, source, None, native=True))
        else:
            add_rust(group, (folder / "lib.rs").read_text(), "sdk", prefix="")
    sources = {}
    for module, path in rustv_sources():
        sources.setdefault(module, []).append(path)
    # The native and web runtimes include the same list of unmodified
    # modules. Their signatures come entirely from the core RustV files.
    shared = re.findall(r"^shared_module!\((\w+)\);$", (STDLIB / "shared_modules.rv").read_text(), re.M)
    registered = modules()
    if len(shared) != len(set(shared)) or not set(shared) <= sources.keys() & set(registered):
        raise ValueError("duplicate or unregistered entry in shared_modules.rv")
    for group in registered:
        directory = STDLIB
        if group in shared:
            if group in inline or (STDLIB / f"{group}.rs").exists():
                raise ValueError(f"extra adapter for shared module {group}")
            source = ""
        elif group in {"audio", "json", "parquet"}:
            # These modules define their APIs in RustV. Read any native
            # interfaces below before collecting the portable kernels.
            source = ""
        elif group in inline:
            source = inline[group]
        else:
            source = (STDLIB / f"{group}.rs").read_text()
        add_rust(group, source, "standard", directory)
        # Read public type-first declarations before their portable kernels.
        # Internal adapters have no public namespace of their own.
        for file in NATIVE_INTERFACES.get(group, ()):
            adapter = (STDLIB / group / file).read_text()
            add(group, rust_exports(adapter, native=True))
            if records is not None:
                records.update(rust_records(group, adapter, None, native=True))
        if group == "error":
            # The compiler inserts a source location at each call site.
            add(group, [("here", [], [], "Location"),
                        ("trace", ["outcome", "message"], ["Result<T,Error>", "String"], "Result<T,Error>")])
        for path in sources.get(group, ()):
            add_rustv(group, rustv_exports(path, group, records))
        if group == "net":
            # The WebSocket codec is a private translation unit. Its Decoded
            # result is re-exported as net.Message. Publish the field types
            # from that declaration without exposing the codec or constructor.
            codec = rustv_exports(ROOT / "core/net/websocket_frame.rv", group)
            add_rustv(group, (("Message", args, types, "Message")
                              for name, args, types, _ in codec if name == "Decoded"))
        for record in READ_ONLY.get(group, ()):
            del index[f"{group}.{record}"]
        if not any(item["module"] == group for item in index.values()):
            raise ValueError(f"no API entries for {group}")
    for part in ("runtime", "scalar", "pure", "collections", "maps", "sets", "system"):
        source = ROOT / "bootstrap" / f"{part}.rs"
        if part == "maps" and not source.is_file():
            continue  # Some SDK revisions declare map operations in collections.rs.
        add_rust("core", source.read_text(), "core")
    for source in MEDIA_SOURCES:
        add("core", rust_exports(source.read_text(), top_level=True, native=source.suffix == ".rv"), "core")
    sorting = (ROOT / "bootstrap/sorting.rs").read_text()
    add("core", (entry for entry in rust_exports(sorting) if entry[0] == "list_is_sorted"), "core")
    add("core", [
        ("print", ["message"], ["text"], "unit"), ("sleep", ["ms"], ["int"], "unit"),
        ("bit_cast", ["value"], ["T"], "U"),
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
        code = source.read_text()
        add("lantern", rust_exports(code, native=True), "engine")
        if records is not None:
            records.update(rust_records("lantern", code, None, native=True))
    for source in sorted((ROOT / "native/lantern").glob("*.rv")):
        add("lantern", rustv_exports(source), "engine")
    for path in sorted((ROOT / "native/synchronous").glob("*.rv")):
        source = path.read_text()
        add("engine", rust_exports(source, native=True), "engine")
        if records is not None:
            records.update(rust_records("engine", source, None, native=True))
    # Both native backends share the byte comparisons. Use the C ABI
    # declarations for the common operations and the public argument names.
    abi = (ROOT / "bootstrap/abi.rs").read_text()
    sources = dict.fromkeys(re.findall(r'include_str!\("(abi_\w+\.rs)"\)', abi))
    memory = "\n".join((ROOT / "bootstrap" / part).read_text() for part in sources
                       if part not in {"abi_runtime.rs", "abi_slices.rs"})
    add_rust("native", memory, "native")
    for path in sorted((ROOT / "core/native").glob("native_*.rv")):
        add("native", rustv_exports(path, "native", records), "native")
    for read, write, value in re.findall(r"access!\(rv_(\w+), rv_(\w+), \w+, (\w+)\);", memory):
        add("native", [(read, ["view", "offset"], ["View", "int"], value),
                       (write, ["output", "offset", "value"], ["Buffer", "int", value], "bool")], "native")
    mutations = (ROOT / "bootstrap/mutations.rs").read_text()
    for name in re.findall(r'"(\w+)" => Self::', mutations):
        index[name]["mutates"] = True
    return [index[key] for key in sorted(index)]
