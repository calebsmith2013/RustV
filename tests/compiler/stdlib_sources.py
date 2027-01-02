# SPDX-License-Identifier: GPL-3.0-only
"""Keep source counts consistent with the standard-library call catalog."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
import contract_coverage
import contracts
import docs_api
import stdlib_progress


def main():
    functions = stdlib_progress.functions()
    records = {}
    api = docs_api.collect(records=records)
    docs_api.target_profiles(api)
    names = {item["name"] for item in api}
    for name in ("git.StatusReport", "git.StatusPath", "git.WorktreeInfo"):
        assert records[name] and name not in names, name
    assert records["git.WorktreeInfo"] == ["path root", "text label", "option<text> branch"]
    catalog = {item["name"] for item in api
               if item["platform"] == "standard" and item["name"].split(".")[-1][0].islower()}
    found = []
    for module, kinds in functions.items():
        for names in kinds.values():
            assert all(name.startswith(module + ".") for name in names)
            assert names == sorted(names)
            found.extend(names)
    assert len(found) == len(catalog) and set(found) == catalog
    # Constructors, private helpers and host-only entry points do not
    # inflate the count of functions defined in RustV.
    assert "binary.Decoder" not in found and "encoding._hex" not in found
    assert functions["env"]["rustv"] == ["env.get", "env.os", "env.path", "env.process_id", "env.temp_dir"]
    assert not functions["env"]["other"]
    assert {"error.here", "error.trace"} <= set(functions["error"]["rustv"])
    assert not functions["error"]["other"]
    assert {"http.client", "http.read_bytes", "http.read_text", "http.read_chunk",
            "http.close", "http.listen_tls", "http.serve_content_tls", "http.serve_streams_tls",
            "http.serve_uploads_tls", "http.serve_uploads_with_tls"} <= set(functions["http"]["rustv"])
    assert not functions["http"]["other"]
    assert {"http.request", "http.query", "http.set_header", "http.send", "http.json_body",
            "http.read_json", "http.get", "http.get_retry", "http.get_retry_all", "http.link",
            "http.get_text", "http.get_public_bytes"} <= set(functions["http"]["rustv"])
    assert "encoding.open_aes256_gcm" in functions["encoding"]["rustv"]
    assert not functions["encoding"]["other"]
    assert len(functions["crypto"]["rustv"]) == 11 and not functions["crypto"]["other"]
    assert not {"crypto.SigningKey", "crypto.Sealed"} & {item["name"] for item in api}
    # fs re-exports watch, which forwards only Change from its private queue.
    assert records["fs.Change"] == ["text kind", "list<path> paths", "text message"]
    assert "fs.Events" not in records
    assert records["task.ReadSlot"] == ["int revision", "option<T> value"]
    cache = next(item for item in api if item["name"] == "task.cache_get")
    assert cache["types"] == ["task.Cache<T>", "text"] and cache["returns"] == "option<T>", cache
    assert records["crypto.Sealed"] == ["bytes nonce", "bytes data"]
    assert not records.get("crypto.SigningKey")
    assert {"encoding.bytes", "encoding.text", "encoding.base64", "encoding.hex", "encoding.sha1",
            "encoding.sha1_parts", "encoding.sha1_bucket", "encoding.sha256",
            "encoding.sha256_parts", "encoding.u64_le", "encoding.uint_le", "encoding.uint_be",
            "encoding.read_uint_le", "encoding.read_uint_be", "encoding.decode_utf16"} <= set(functions["encoding"]["rustv"])
    assert {"math.leading_zeros", "math.trailing_zeros", "math.count_ones", "math.reverse_bits",
            "math.swap_bytes64", "math.i64_bits", "math.i64_from_bits"} <= set(functions["math"]["rustv"])
    assert {"math.from_int", "math.from_i64", "math.real", "math.real_i64", "math.saturating_int", "math.saturating_int64", "math.saturating_i64", "math.trunc_i64"} <= set(functions["math"]["rustv"])
    assert {"math.narrow", "math.widen", "math.rem_euclid", "math.rem_euclid64"} <= set(functions["math"]["rustv"])
    assert {"math.overflowing_add", "math.overflowing_sub", "math.overflowing_mul"} <= set(functions["math"]["rustv"])
    assert {"math.sqrt64", "math.hypot", "math.hypot64"} <= set(functions["math"]["rustv"])
    assert {"math.ln", "math.ln_1p", "math.log2", "math.log10", "math.ln64", "math.ln_1p64", "math.log2_64", "math.log10_64"} <= set(functions["math"]["rustv"])
    assert {"math.exp", "math.exp_m1", "math.exp64", "math.exp_m1_64", "math.sinh64"} <= set(functions["math"]["rustv"])
    assert {"math.asin64", "math.acos64", "math.atan2_64", "math.asin", "math.acos", "math.atan2"} <= set(functions["math"]["rustv"])
    assert {"math.sin", "math.cos", "math.tan", "math.sin64", "math.cos64", "math.tan64"} <= set(functions["math"]["rustv"])
    assert {"math.pow", "math.pow64"} <= set(functions["math"]["rustv"])
    assert not functions["math"]["other"]
    assert {"math.bits", "math.bits64", "math.from_bits", "math.from_bits64"} <= set(functions["math"]["rustv"])
    assert "math.clamp64" in functions["math"]["rustv"]
    assert not any("math.invalid_bounds" in names for names in functions["math"].values())
    assert {"math.isqrt", "math.mul_div", "math.hypot_int", "math.total_less",
            "math.integer", "math.fixed64", "math.checked_add", "math.checked_div_euclid", "math.saturating_mul",
            "math.wrapping_sub", "math.abs_diff", "math.rotate_left", "math.half_bits", "math.from_bfloat_bits"} <= set(functions["math"]["rustv"])
    assert not functions["hash"]["other"]
    assert "text.byte_len" in functions["text"]["rustv"]
    assert not functions["text"]["other"]
    assert "text.Builder" not in {item["name"] for item in api}
    text_api = {item["name"]: item for item in api if item["module"] == "text"}
    assert text_api["text.view"]["returns"] == "text.View"
    assert text_api["text.builder_append_view"]["types"] == ["text.Builder", "text.View"]
    assert {"text.debug_literal", "text.get_range", "text.repeat", "text.starts_with",
            "text.ends_with"} <= set(functions["text"]["rustv"])
    assert {"text.iter_codepoints", "text.iter_lines", "text.iter_trimmed_lines", "text.iter_split",
            "text.iter_lowercase", "text.iter_uppercase", "text.iter_words"} <= set(functions["text"]["rustv"])
    assert {"text.char_windows", "text.char_offset", "text.ellipsize", "text.escape_html",
            "text.wrap", "text.dedent", "text.rsplit_once", "text.find", "text.split_once",
            "text.view_find", "text.view_trim", "text.view_split", "text.view_join",
            "text.lower", "text.upper", "text.identifier_words", "text.is_alphanumeric",
            "text.parse_radix", "text.from_codepoints"} <= set(functions["text"]["rustv"])
    assert {"test.expect", "test.close", "test.close64", "test.equal", "test.not_equal",
            "test.fixture", "test.fixture_bytes"} <= set(functions["test"]["rustv"])
    assert not functions["test"]["other"]
    assert {"lfs.sync", "lfs.sync_https"} <= set(functions["lfs"]["rustv"])
    assert {"lfs.checkout_step", "lfs.checkout_step_https", "lfs.checkout_step_ssh"} <= set(functions["lfs"]["rustv"])
    readers = {path.stem for path in (docs_api.ROOT / "core/git").glob("*.rv")}
    assert contracts.COMPANIONS["stdlib.git_build"] == ("utf8_decode", "git_delta", "git_runs", "git_filters", "git_oid", "civil_calendar", "git_date_words", "git_wildmatch", "git_build", "git_text", "git_sort", "git_queue", "git_zstream", "git_delta_write", "git_vector", "git_lines", "git_buffers", "git_strings", "git_codecs", "git_escape", "git_trailers", "git_date_parse", "git_signatures", "git_settings", "git_config_events", "git_refspec", "git_mailmap", "git_pool", "git_allocation", "git_runtime", "git_index_map", "git_options", "git_values", "git_backend", "git_divergence", "git_utility", "git_reflog", "git_refdb", "git_fetchhead")
    readers.remove("git_build")
    readers.remove("git_text")
    readers.remove("git_sort")
    readers.remove("git_queue")
    readers.remove("git_zstream")
    readers.remove("git_delta_write")
    readers.remove("git_vector")
    readers.remove("git_lines")
    readers.remove("git_buffers")
    readers.remove("git_strings")
    readers.remove("git_codecs")
    readers.remove("git_escape")
    readers.remove("git_trailers")
    readers.remove("git_date_parse")
    readers.remove("git_signatures")
    readers.remove("git_config_events")
    readers.remove("git_mailmap")
    readers.remove("git_pool")
    readers.remove("git_allocation")
    readers.remove("git_runtime")
    readers.remove("git_index_map")
    readers.remove("git_options")
    readers.remove("git_values")
    readers.remove("git_backend")
    readers.remove("git_divergence")
    readers.remove("git_utility")
    readers.remove("git_reflog")
    readers.remove("git_refdb")
    readers.remove("git_fetchhead")
    # The private response parser is measured through the slice ABI.
    assert docs_api.ROOT / "core/git/git_http.rv" in contracts.contract_kernels.sources(docs_api.ROOT)
    readers.remove("git_http")
    assert sorted(contracts.COMPANIONS["stdlib.git"]) == sorted(readers | {"civil_calendar"})
    assert "git.status_report" in functions["git"]["rustv"]
    assert {"git.commit", "git.head_commit", "git.blob", "git.snapshot_text", "git.sha256_checkout"} <= set(functions["git"]["rustv"])
    assert {"git.open", "git.https_credentials", "git.clone", "git.clone_public",
            "git.clone_https"} <= set(functions["git"]["rustv"])
    assert {"git.clone_external", "git.fetch_external"} <= set(functions["git"]["rustv"])
    assert {"git.fetch_update_public", "git.fetch_update_https", "git.update_public",
            "git.update_https"} <= set(functions["git"]["rustv"])
    assert "git.mirror" in functions["git"]["rustv"]
    assert {"git.update_status"} <= set(functions["git"]["rustv"])
    assert {"git.fetch_update", "git.fetch_update_at", "git.update"} <= set(functions["git"]["rustv"])
    assert {"git.apply_update"} <= set(functions["git"]["rustv"])
    assert {"git.working_files", "git.worktrees", "git.blob_size"} <= set(functions["git"]["rustv"])
    assert {"git.head", "git.bounded_head", "git.limits"} <= set(functions["git"]["rustv"])
    assert {"git.changed_paths", "git.history_paths", "git.history_commits", "git.literal_file_pattern",
            "git.diff_paths", "git.diff_patch", "git.grep_tree", "git.grep_worktree", "git.status_v2",
            "git.version_refs", "git.is_lfs_pointer"} <= set(functions["git"]["rustv"])
    assert set(functions["document"]["rustv"]) == {
        "document.extract", "document.extract_for", "document.capabilities", "document.profile",
    }
    assert set(functions["desktop"]["rustv"]) == {
        "desktop.open", "desktop.virtual", "desktop.resume_virtual", "desktop.next", "desktop.update", "desktop.snapshot",
    }
    assert set(functions["process"]["rustv"]) == {
        "process.capture_command", "process.executable", "process.finish", "process.next_line", "process.pipe_read",
        "process.pipe_wait", "process.pipe_write", "process.read_text", "process.run_inherited",
        "process.shell_text", "process.background_self", "process.start_program", "process.start_self", "process.pipe_self",
    }
    assert not functions["process"]["other"]
    assert "process.CapturedOutput" not in {item["name"] for item in api}
    assert {"service.install", "service.install_on_login", "service.remove", "service.start",
            "service.status", "service.serve"} == set(functions["service"]["rustv"])
    assert {"sdl.date", "sdl.timestamp", "sdl.day_info", "sdl.ticks_ns", "sdl.ticks_ms", "sdl.to_filetime",
            "sdl.from_filetime", "sdl.utc", "sdl.gamepad_label", "sdl.gamepad_value", "sdl.roll", "sdl.crc16",
            "sdl.crc32", "sdl.murmur3", "sdl.pq_to_nits", "sdl.pq_from_nits", "sdl.srgb_to_linear",
            "sdl.srgb_from_linear", "sdl.memory", "sdl.writer", "sdl.tell", "sdl.stream_size", "sdl.seek",
            "sdl.contents", "sdl.read_bytes", "sdl.read_exact", "sdl.write_bytes", "sdl.read_uint", "sdl.read_int",
            "sdl.write_uint", "sdl.write_int", "sdl.audio_spec", "sdl.audio_frames", "sdl.audio_stream",
            "sdl.push_audio", "sdl.finish_audio", "sdl.remap_audio", "sdl.load_wav", "sdl.save_wav",
            "sdl.convert_audio", "sdl.mix", "sdl.surface", "sdl.point", "sdl.rect", "sdl.vertex", "sdl.geometry",
            "sdl.blit", "sdl.blit_region", "sdl.draw_points", "sdl.draw_lines", "sdl.fill_rects", "sdl.nine_slice",
            "sdl.resize", "sdl.rotate", "sdl.flip", "sdl.closest", "sdl.quantize", "sdl.index_spec",
            "sdl.index_bytes", "sdl.pack_indices", "sdl.unpack_indices", "sdl.encode_indexed", "sdl.indexed_image",
            "sdl.pixel_spec", "sdl.pixel_bytes", "sdl.pixel_pitch", "sdl.pack_rows", "sdl.update_pixels",
            "sdl.encode_pixels", "sdl.decode_pixels", "sdl.convert_pixels", "sdl.pack", "sdl.unpack"
            } == set(functions["sdl"]["rustv"])
    assert {"vault.delete", "vault.get", "vault.merge", "vault.names", "vault.set"} == set(functions["vault"]["rustv"])
    assert set(functions["log"]["rustv"]) == {"log.error", "log.debug", "log.info", "log.warn"}
    assert {"tracing.filter", "tracing.enabled", "tracing.event", "tracing.span",
            "tracing.record", "tracing.open", "tracing.close"} == set(functions["tracing"]["rustv"])
    assert {"json.pointer_parts", "json.pointer_text", "json.fixed", "json.number_between"} <= set(functions["json"]["rustv"])
    assert {"json.raw_array", "json.raw_field", "json.stream", "json.stream_bytes", "json.buffer",
            "json.feed", "json.finish", "json.offset", "json.buffered"} <= set(functions["json"]["rustv"])
    assert {"json.value", "json.encode", "json.encode_lines", "json.encode_record", "json.encode_record_pretty",
            "json.encode_pretty"} <= set(functions["json"]["rustv"])
    assert {"json.decode", "json.decode_bytes"} <= set(functions["json"]["rustv"])
    assert {"json.decode_at", "json.from_value"} <= set(functions["json"]["rustv"])
    assert len(functions["json"]["rustv"]) == 45 and not functions["json"]["other"]
    assert {"json.decode_lines", "json.next_record"} <= set(functions["json"]["rustv"])
    assert {"json.parse", "json.parse_bytes", "json.next", "json.array", "json.at",
            "json.int", "json.real", "json.text", "json.bool", "json.is_null", "json.is_i64",
            "json.get", "json.keys", "json.with_field", "json.pointer", "json.remove_at", "json.replace_at",
            "json.redact_keys"} <= set(functions["json"]["rustv"])
    assert not any(item["name"] in {"json.Stream", "json.Value"} for item in api)
    assert functions["system"]["rustv"] == ["system.clipboard_text", "system.copy_text", "system.notify"]
    assert not functions["system"]["other"]
    assert not functions["storage"]["other"]
    assert set(functions["storage"]["rustv"]) == {
        "storage.persistent", "storage.load", "storage.save", "storage.remove", "storage.keys",
        "storage.best", "storage.load_versioned", "storage.save_versioned", "storage.replace_versioned",
        "storage.backup", "storage.backup_keys", "storage.backup_value",
        "storage.backup_versioned", "storage.pack_versioned",
    }
    root = docs_api.ROOT / "core"
    assert dict(contract_coverage.sdk_symbols(root / "json/json_value.rv"))["keys"] == "keys"
    assert dict(contract_coverage.sdk_symbols(root / "runtime/storage_list.rv"))["keys"] == "__rv_local_9_slot_list_keys"
    names = [match[2] for match, _ in docs_api.rustv_headers(
        "// Example\nmodule local_ops;\nfn hidden() {}\npub fn visible() {}")]
    assert names == ["visible"]
    assert not any(item["name"] == "storage.Save" for item in api)
    assert {"fs.watch_paths", "fs.application_dir", "fs.checked_join", "fs.child_directories",
            "fs.directory", "fs.link_kind", "fs.permissions", "fs.sibling"} <= set(functions["fs"]["rustv"])
    assert {"fs.relative_to", "fs.empty", "fs.os_equal"} <= set(functions["fs"]["rustv"])
    assert {"fs.join", "fs.join_path", "fs.append_os", "fs.with_file_name"} <= set(functions["fs"]["rustv"])
    assert {"fs.watcher", "fs.watch_next", "fs.watch_change"} <= set(functions["fs"]["rustv"])
    assert {"fs.lock", "fs.lock_dir"} <= set(functions["fs"]["rustv"])
    assert {"fs.digest", "fs.sha256_stamped", "fs.scoped_file_info"} <= set(functions["fs"]["rustv"])
    assert {"fs.display", "fs.to_text"} <= set(functions["fs"]["rustv"])
    assert {"fs.exists", "fs.is_directory", "fs.canonical", "fs.remove_file"} <= set(functions["fs"]["rustv"])
    assert "fs.create_dirs" in functions["fs"]["rustv"]
    assert "fs.temporary_in" in functions["fs"]["rustv"]
    assert not functions["fs"]["other"]
    assert {"fs.parent", "fs.file_name", "fs.file_stem", "fs.extension"} <= set(functions["fs"]["rustv"])
    assert {"fs.stage_text", "fs.update_text", "fs.publish_staged"} <= set(functions["fs"]["rustv"])
    assert {"fs.file_stamp", "fs.entry_exists", "fs.entries", "fs.remove_stamped"} <= set(functions["fs"]["rustv"])
    assert {"fs.keep_dir", "fs.discard_dir", "fs.publish_dir", "fs.build_dir", "fs.temporary"} <= set(functions["fs"]["rustv"])
    assert {"fs.copy_file", "fs.copy_tree"} <= set(functions["fs"]["rustv"])
    assert {"fs.walk_regular", "fs.read_scoped_regular"} <= set(functions["fs"]["rustv"])
    assert {"fs.read_bounded_detailed", "fs.read_bounded", "fs.read_regular_bounded",
            "fs.read_text_bounded", "fs.read_stamped", "fs.read_range_stamped",
            "fs.find_stamped"} <= set(functions["fs"]["rustv"])
    assert {"fs.create_text", "fs.replace_text", "fs.replace_text_exact", "fs.replace_text_with_mode",
            "fs.replace_text_preserving_mode"} <= set(functions["fs"]["rustv"])
    assert {"io.stdin", "io.stdout", "io.stdin_terminal", "io.stdout_terminal",
            "io.stderr_terminal"} <= set(functions["io"]["rustv"])
    assert not functions["io"]["other"]
    assert not {"io.Reader", "io.Writer", "io.terminal"} & {item["name"] for item in api}
    assert {"io.open", "io.open_detailed", "io.open_text_file"} <= set(functions["io"]["rustv"])
    assert {"io.close", "io.tell", "io.peek_byte", "io.read_byte", "io.read_stdin"} <= set(functions["io"]["rustv"])
    assert {"io.read_chunk", "io.read_chunk_detailed", "io.read_up_to", "io.read_exact",
            "io.read_all", "io.read_remaining", "io.seek", "io.seek_tail", "io.skip"} <= set(functions["io"]["rustv"])
    assert {"io.next_line", "io.next_line_bounded", "io.read_line", "io.read_until"} <= set(functions["io"]["rustv"])
    assert {"io.tail_lines", "io.prompt_line", "io.secret_line", "io.write_line"} <= set(functions["io"]["rustv"])
    assert {"io.write", "io.write_bytes", "io.write_text", "io.flush"} <= set(functions["io"]["rustv"])
    assert {"io.with_reader", "io.with_writer"} <= set(functions["io"]["rustv"])
    assert {"io.stage", "io.stage_detailed", "io.commit", "io.commit_detailed", "io.discard",
            "io.commit_until", "io.commit_until_detailed"} <= set(functions["io"]["rustv"])
    assert "io.local_connect" in functions["io"]["rustv"]
    assert {"io.local_accept", "io.local_timeout"} <= set(functions["io"]["rustv"])
    assert "io.local_bind" in functions["io"]["rustv"]
    assert "io.local_forward_stdin" in functions["io"]["rustv"]
    assert {"io.local_exchange_line", "io.local_read_line", "io.local_write_line"} <= set(functions["io"]["rustv"])
    assert {"fs.chunks", "fs.lines"} <= set(functions["fs"]["rustv"])
    assert len(functions["regex"]["rustv"]) == 11 and not functions["regex"]["other"]
    replace = next(item for item in api if item["name"] == "regex.replace_records")
    assert replace["types"][1:3] == ["io.Reader", "io.Writer"]
    assert not {"regex.Pattern", "regex.BytePattern", "regex.Match"} & {item["name"] for item in api}
    assert not functions["archive"]["other"]
    assert len(functions["archive"]["rustv"]) == 5
    assert not any(item["name"] == "archive.Writer" for item in api)
    assert not functions["bytes"]["other"]
    assert len(functions["bytes"]["rustv"]) == 38
    assert {"bytes.zeroed", "bytes.utf8_prefix", "bytes.utf8_range"} <= set(functions["bytes"]["rustv"])
    assert not {"bytes.SplitPair", "bytes.AsciiRun", "bytes.AsciiRuns", "bytes.Chunks",
                "bytes.Windows", "bytes.Lines"} & {item["name"] for item in api}
    assert {"csv.row", "csv.dialect", "csv.parse", "csv.decode_rows",
            "csv.encode_rows", "csv.align_tabs"} <= set(functions["csv"]["rustv"])
    assert not any(item["name"] == "csv.Dialect" for item in api)
    assert {"csv.open", "csv.open_flexible", "csv.next"} <= set(functions["csv"]["rustv"])
    assert not any(item["name"] == "csv.Reader" for item in api)
    assert {"csv.columns", "csv.encode", "csv.encode_with", "csv.decode", "csv.decode_with"} <= set(
        functions["csv"]["rustv"])
    sites = {item["name"]: item["args"] for item in api if item["name"] in ("error.here", "error.trace")}
    assert sites == {"error.here": [], "error.trace": ["outcome", "message"]}
    clock = {item["name"]: (item["args"], item["types"]) for item in api
             if item["name"] in ("test.advance", "test.event")}
    assert clock == {"test.advance": (["milliseconds"], ["int"]), "test.event": (["name"], ["text"])}
    typed = {item["name"]: item for item in api if item["name"].startswith("csv.")}
    assert typed["csv.columns"]["args"] == []
    assert typed["csv.columns"]["returns"] == "list<text>"
    assert typed["csv.decode"]["args"] == ["text"]
    assert typed["csv.decode_with"]["types"] == ["bytes", "csv.Dialect"]
    assert typed["csv.encode_with"]["types"] == ["list<T>", "csv.Dialect"]
    assert typed["csv.encode"]["returns"] == "result<text>"
    assert {"csv.writer", "csv.write", "csv.write_many", "csv.write_record", "csv.finish",
            "csv.create_index"} <= set(functions["csv"]["rustv"])
    assert typed["csv.write"]["types"] == ["csv.Output", "list<bytes>"]
    assert typed["csv.write_many"]["types"] == ["csv.Output", "list<list<bytes>>"]
    assert typed["csv.write_record"]["types"] == ["csv.Output", "T"]
    assert typed["csv.write_record"]["returns"] == "result<unit>"
    assert {"csv.headers", "csv.read", "csv.read_many", "csv.skip", "csv.read_record",
            "csv.lookup"} <= set(functions["csv"]["rustv"])
    assert typed["csv.read_record"]["returns"] == "result<option<T>>"
    assert typed["csv.read_many"]["types"] == ["csv.Input", "int"]
    assert typed["csv.lookup"]["types"] == ["csv.Input", "list<int>"]
    assert len(functions["csv"]["rustv"]) == 31 and not functions["csv"]["other"]
    assert typed["csv.reader"]["types"] == ["option<path>", "csv.Dialect"]
    assert typed["csv.index_count"]["returns"] == "result<option<int>>"
    assert typed["csv.seek"]["types"] == ["csv.Input", "int"]
    assert functions["xml"]["rustv"] == ["xml.elements", "xml.next", "xml.open"]
    assert not {"xml.Item", "xml.Stream"} & {item["name"] for item in api}
    assert not functions["unicode"]["other"]
    assert len(functions["unicode"]["rustv"]) == 30
    assert not any(item["name"] == "unicode.Graphemes" for item in api)
    assert not functions["color"]["other"]
    assert len(functions["color"]["rustv"]) == 35
    assert not {"color.Named", "color.Value", "color.Gradient", "color.Components", "color.Iteration", "color.Palette"} & {item["name"] for item in api}
    assert not functions["random"]["other"]
    assert len(functions["random"]["rustv"]) == 15
    assert "db.remote" in functions["db"]["rustv"]
    for driver in ("mysql", "postgres", "mssql"):
        expected = {f"{driver}.{op}_tls" for op in ("connect", "query", "transaction")}
        assert expected <= set(functions[driver]["rustv"])
    for driver in ("mysql", "postgres"):
        expected = {f"{driver}.{op}_mtls" for op in ("connect", "query", "transaction")}
        assert expected <= set(functions[driver]["rustv"])
    assert not functions["net"]["other"]
    assert set(functions["net"]["rustv"]) == {
        "net.client_matches", "net.client_tls", "net.server_mtls", "net.tcp_client_tls",
        "net.server_tls", "net.replace_tls", "net.tcp_server_tls",
        "net.listener_close", "net.tcp_accept", "net.tcp_close", "net.udp_close",
        "net.ws_accept", "net.ws_accept_origin", "net.ws_connect", "net.ws_text", "net.ws_binary", "net.ws_receive", "net.ws_close",
        "net.resolve", "net.tcp_connect", "net.tcp_connect_detailed", "net.tcp_finish",
        "net.tcp_listen", "net.tcp_read", "net.tcp_read_detailed", "net.tcp_read_exact",
        "net.tcp_receive_frame", "net.tcp_send_frame", "net.tcp_start_tls", "net.tcp_start_tls_pinned", "net.tcp_start_tds_tls", "net.tcp_write",
        "net.udp_bind", "net.udp_receive", "net.udp_send",
    }
    assert "net.Datagram" not in {item["name"] for item in api}
    assert functions["audio"]["rustv"] == ["audio.play_wav"]
    assert functions["wav"]["rustv"] == ["wav.encode_pcm16", "wav.info", "wav.read_pcm16"]
    assert "wav.Info" not in {item["name"] for item in api}
    assert functions["glob"]["rustv"] == ["glob.matches_segments", "glob.next", "glob.open", "glob.paths"]
    assert not functions["glob"]["other"]
    assert len(functions["ids"]["rustv"]) == 21 and not functions["ids"]["other"]
    assert len(functions["uuid"]["rustv"]) == 25 and not functions["uuid"]["other"]
    for record in ("ids.Ulid", "ids.Sequence", "ids.ObjectId", "uuid.Value", "uuid.Timestamp"):
        assert not any(item["name"] == record for item in api)
    assert len(functions["stats"]["rustv"]) == 54 and not functions["stats"]["other"]
    for name in ("stats.Table", "stats.Column", "stats.Frequency", "stats.Series", "stats.Summary"):
        assert not any(item["name"] == name for item in api)
    assert set(functions["time"]["rustv"]) == {
        "time.now_rfc3339", "time.format_utc", "time.format_rfc3339", "time.parse_rfc3339",
        "time.zone_offset", "time.format_zoned", "time.monotonic_ms", "time.unix_ms",
        "time.unix_nanos_le", "time.sleep"}
    assert not functions["time"]["other"]
    assert docs_api.rustv_name("time", "sleep_ms") == "sleep"
    assert docs_api.rustv_name("other", "sleep_ms") == "sleep_ms"
    names = {docs_api.rustv_name("time", name): symbol
             for name, symbol in contract_coverage.sdk_symbols(root / "time/clock_read.rv")}
    assert names["sleep"] == "sleep_ms"
    assert {"task.deadline", "task.is_cancelled", "task.cancel", "task.cancellation", "task.child", "task.wait_cancelled"} <= set(functions["task"]["rustv"])
    assert {"task.wait_cancelled_timeout", "task.send_until"} <= set(functions["task"]["rustv"])
    assert {"task.timeout", "task.run_until"} <= set(functions["task"]["rustv"])
    assert {"task.next_timeout", "task.next_until"} <= set(functions["task"]["rustv"])
    assert {"task.group", "task.submit", "task.pending", "task.cancel_group", "task.next"} <= set(functions["task"]["rustv"])
    assert not functions["task"]["other"]
    assert {"task.receive_timeout", "task.receive_until"} <= set(functions["task"]["rustv"])
    assert {"task.channel", "task.channel_of", "task.receive", "task.close"} <= set(functions["task"]["rustv"])
    assert {"task.pool", "task.close_pool", "task.pool_size", "task.worker_index", "task.scope", "task.fork"} <= set(functions["task"]["rustv"])
    assert {"task.send", "task.try_send", "task.send_timeout", "task.try_receive"} <= set(functions["task"]["rustv"])
    assert {"task.select_timeout", "task.select_until"} <= set(functions["task"]["rustv"])
    assert {"task.select", "task.select_pair"} <= set(functions["task"]["rustv"])
    assert {"task.retry", "task.retry_until"} <= set(functions["task"]["rustv"])
    assert {"task.try_map", "task.map_limit", "task.parallel_map"} <= set(functions["task"]["rustv"])
    assert {"task.slot", "task.slot_read", "task.slot_publish"} <= set(functions["task"]["rustv"])
    assert "task.cpu_count" in functions["task"]["rustv"]
    assert len(functions["terminal"]["rustv"]) == 7 and not functions["terminal"]["other"]
    assert not any(item["name"] in {"terminal.Colors", "terminal.Size"} for item in api)
    assert len(functions["qr"]["rustv"]) == 10 and not functions["qr"]["other"]
    assert not any(item["name"] == "qr.Code" for item in api)
    assert {"raster.grayscale", "raster.threshold", "raster.invert", "raster.tint",
            "raster.overlay", "raster.blur", "raster.pixelate",
            "raster.crop", "raster.flip", "raster.rotate", "raster.resize",
            "raster.thumbnail", "raster.replicate_rgba", "raster.encode_jpeg"} <= set(functions["raster"]["rustv"])
    assert len(functions["raster"]["rustv"]) == 18 and not functions["raster"]["other"]
    assert {"compression.xz", "compression.unxz"} <= set(functions["compression"]["rustv"])
    assert {"tensor.quantize_i8_f32", "tensor.dequantize_i8_f32", "tensor.matvec_i8_f32",
            "tensor.mul_add_i8_f32"} <= set(functions["tensor"]["rustv"])
    assert {"tensor.kernel3x3_f32", "tensor.image3x3_f32", "tensor.conv3x3_rows_f32",
            "tensor.valid_image3x3_f32",
            "tensor.conv3x3_backward_f32", "tensor.channel_mean_f32", "tensor.leaky_relu_f32",
            "tensor.unfold3x3_rows_f32", "tensor.kernel3x3_matrix_f32", "tensor.add_bias_f32",
            "tensor.channel_spline_f32", "tensor.channel_spline_backward_f32"} <= set(functions["tensor"]["rustv"])
    assert {"vision.rgb_f32", "vision.rgba_f32",
            "vision.upsample_rgb_rows_f32"} <= set(functions["vision"]["rustv"])
    assert len(functions["cli"]["rustv"]) == 57 and not functions["cli"]["other"]
    assert {"cli.parse", "cli.parse_args", "cli.report"} <= set(functions["cli"]["rustv"])
    assert {"cli.command", "cli.subcommand", "cli.flag", "cli.visible_alias", "cli.manpage", "cli.completion"} <= set(functions["cli"]["rustv"])
    assert {"cli.child", "cli.get_path", "cli.numbers", "cli.has", "cli.selected"} <= set(functions["cli"]["rustv"])
    assert not {"cli.Argument", "cli.Command", "cli.Matches", "cli.Diagnostic"} & {item["name"] for item in api}
    assert len(functions["docopt"]["rustv"]) == 6 and not functions["docopt"]["other"]
    assert not any(item["name"] == "docopt.Matches" for item in api)
    assert {"toml.index", "toml.key", "toml.query", "toml.document", "toml.get_json",
            "toml.get_text", "toml.fragment", "toml.render", "toml.is_table_at",
            "toml.remove", "toml.set_json", "toml.set_text",
            "toml.edit_table", "toml.restore_entry", "toml.parse", "toml.decode",
            "toml.encode", "toml.encode_pretty"} <= set(functions["toml"]["rustv"])
    assert not any(item["name"] in ("toml.Query", "toml.Document") for item in api)
    assert not functions["binary"]["other"]
    print(f"Checked source attribution for {len(catalog)} functions in {len(functions)} std modules")


if __name__ == "__main__":
    main()
