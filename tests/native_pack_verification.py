# SPDX-License-Identifier: GPL-3.0-only
"""Exercise native pack hashing without a compiler or external dependencies."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path
import sys
import tempfile
from unittest.mock import patch

sys.path.insert(0, str(Path(sys.argv[1] if len(sys.argv) > 1 else "tools").resolve()))
import native_pack as pack


def reject(root, expected, message):
    try:
        pack.verify_libraries(root, expected, {}, jobs=3)
    except ValueError as error:
        assert message in str(error), error
    else:
        raise AssertionError(f"expected {message}")


with tempfile.TemporaryDirectory(prefix="RustV pack checks ") as folder:
    root = Path(folder)
    expected = {}
    for i, size in enumerate((4, 1, 2, 3, 1)):
        name = f"archive-{i}.rlib"
        data = bytes([i]) * (size * 1024 * 1024)
        (root / name).write_bytes(data)
        expected[name] = sha256(data).hexdigest()

    with patch("concurrent.futures.ThreadPoolExecutor", wraps=ThreadPoolExecutor) as pool:
        assert pack.inventory(root) == pack.inventory(root, 1) == expected
        serial = pack.verify_libraries(root, expected, {}, jobs=1)
        pool.assert_not_called()
        assert pack.inventory(root, 20) == expected
        pool.assert_called_once_with(max_workers=4)
        pool.reset_mock()
        assert pack.verify_libraries(root, expected, {}, jobs=2) == serial
        pool.assert_called_once_with(max_workers=2)

    # Make both the precise and ambiguous timestamp paths portable.
    with patch.object(pack, "signature", return_value=[1]):
        previous = dict.fromkeys(expected, [1])
        with patch.object(pack, "digest", wraps=pack.digest) as digest:
            assert pack.verify_libraries(root, expected, previous, jobs=3) == previous
            digest.assert_not_called()
            del previous["archive-0.rlib"]
            with patch("concurrent.futures.ThreadPoolExecutor") as pool:
                pack.verify_libraries(root, expected, previous, jobs=3)
                pool.assert_not_called()
            digest.assert_called_once_with(root / "archive-0.rlib")
    with patch.object(pack, "signature", return_value=None):
        previous = dict.fromkeys(expected)
        assert pack.verify_libraries(root, expected, previous, jobs=3) == previous
        wrong = dict(expected)
        wrong["archive-4.rlib"] = "0" * 64
        try:
            pack.verify_libraries(root, wrong, previous, jobs=3)
        except ValueError as error:
            assert "archive-4.rlib" in str(error)
        else:
            raise AssertionError("an ambiguous signature skipped a checksum")
    with patch.object(pack, "digest", side_effect=OSError("read failure")):
        try:
            pack.verify_libraries(root, expected, {}, jobs=4)
        except OSError as error:
            assert str(error) == "read failure"
        else:
            raise AssertionError("lost reader exception")

    local = root / "workspace"
    local.mkdir()
    (local / "skip.rlib").write_bytes(b"local")
    reject(root, expected, "inventory mismatch")
    assert pack.verify_libraries(root, expected, {}, ("workspace",), jobs=2) == serial
    (local / "more.rlib").write_bytes(b"small")
    with patch("concurrent.futures.ThreadPoolExecutor") as pool:
        assert pack.inventory(local, 2) == pack.inventory(local)
        pool.assert_not_called()
    (local / "more.rlib").unlink()
    (local / "skip.rlib").unlink()
    changed = root / "archive-4.rlib"
    with changed.open("r+b") as stream:
        stream.write(b"X")
    reject(root, expected, changed.name)
    changed.unlink()
    reject(root, expected, "inventory mismatch")
    try:
        changed.symlink_to(root / "archive-1.rlib")
    except OSError:
        pass  # Creating a symlink can require a Windows privilege.
    else:
        reject(root, expected, "expected regular file")

print("native pack verification passed")
