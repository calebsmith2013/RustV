"""Exercise nominal record checks and Lantern plane normalization."""
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class Records(unittest.TestCase):
    def program(self, source, command="check"):
        with tempfile.TemporaryDirectory(dir=ROOT) as folder:
            path = Path(folder) / "test.rv"
            path.write_text(source)
            return subprocess.run([ROOT / "rustv-prototype", command, path], capture_output=True, text=True)

    def test_plane(self):
        result = self.program("""use lantern;
            fn main() {
                let p = lantern.plane_new(0.0, 2.0, 0.0, -4.0);
                print(f32_text(p.normal.y));
                print(f32_text(lantern.plane_distance(p, lantern.Vec3(1.0, 5.0, 0.0))));
                print(f32_text(lantern.plane_new(0.0, 0.0, 0.0, 7.0).d));
            }""", "run")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines(), ["1.0", "3.0", "7.0"])

    def test_invalid_programs(self):
        for body, message in [
            ("let v = Vec2(0.0, 0.0); lantern.dot(v, v);", "expects lantern.Vec2"),
            ("let v = lantern.Vec2(0.0, 0.0).z;", "has no field z"),
            ("let v = lantern.Vec2(0.0, 1);", "expects f32"),
            ("spawn lantern.Vec2(0.0, 0.0);", "expected async function"),
        ]:
            with self.subTest(body=body):
                result = self.program("use lantern; struct Vec2(f32 x, f32 y); fn main() {" + body + "}")
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(message, result.stderr)


if __name__ == "__main__":
    unittest.main()
