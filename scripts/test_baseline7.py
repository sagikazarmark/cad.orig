"""Fast negative controls for measurement and release matching. No browser needed."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from baseline7 import check_outputs, compare, manifest, timings, verify
from extend7 import snapshot


class Evidence(unittest.TestCase):
    def test_extension_snapshot_detects_added_sources_and_rejects_links(self):
        source = self.root / "source"
        worker = source / "crates/cad-worker"
        worker.mkdir(parents=True)
        (worker / "Cargo.toml").write_text("fixture")
        original = snapshot(source)
        (worker / "build.rs").write_text("fn main() {}")
        self.assertEqual(snapshot(source).keys() - original.keys(), {"crates/cad-worker/build.rs"})
        (worker / "src").symlink_to(self.matched)
        with self.assertRaisesRegex(ValueError, "Unexpected staged link"):
            snapshot(source)

    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.matched = self.root / "matched"
        dist = self.matched / "dist"
        for path in (dist / "customizer/customizer_bg.wasm", dist / "customizer/engine-worker.js",
                     dist / "cad-studio/cad-studio_bg.wasm", dist / "cad-studio/engine-worker.js",
                     dist / "cad/cad_worker_bg.wasm", dist / "forms/forms_bg.wasm",
                     self.matched / "cad", self.matched / "Cargo.lock"):
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"fixture")
        self.record_files()
        values = {"preview": 100, "dispatch": 80, "prepare": 50}
        self.report = dict(browser="test", display={}, customizer=7, worker=7, **{"cad-studio":7},
                           samples=[values.copy() for _ in range(11)], medianMs=values,
                           sha256={k: v for k, v in manifest(dist).items() if not k.startswith("forms/")})
        self.save()

    def record_files(self):
        (self.root / "matched.json").write_text(json.dumps(manifest(self.matched)))

    def save(self):
        (self.root / "timing7.log").write_text(json.dumps(self.report))

    def test_mismatch_and_old_measurement(self):
        compare(self.root, self.root)
        (self.matched / "dist/customizer/engine-worker.js").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "asset mismatch"):
            verify(self.root)
        self.record_files()
        with self.assertRaisesRegex(ValueError, "timing assets"):
            timings(self.root)

    def test_build_rejects_output_links_before_writing(self):
        dist = self.matched / "dist"
        check_outputs(dist)
        link = dist / "cad-studio/cad-studio.js"
        link.symlink_to(self.root / "elsewhere")
        with self.assertRaisesRegex(ValueError, "unsafe build destination"):
            check_outputs(dist)
        another = self.root / "other"
        another.mkdir()
        (another / "cad").symlink_to(dist / "cad")
        with self.assertRaisesRegex(ValueError, "symlink"):
            check_outputs(another)
        third = self.root / "hardlinks"
        (third / "customizer").mkdir(parents=True)
        (third / "customizer/app.css").hardlink_to(self.root / "matched.json")
        with self.assertRaisesRegex(ValueError, "unsafe build destination"):
            check_outputs(third)

    def test_measurement_integrity(self):
        for key, bad, reason in [
            ("customizer", 8, "size"),
            ("cad-studio", 8, "size"),
            ("samples", self.report["samples"][:-1], "11 measured"),
            ("medianMs", dict(self.report["medianMs"], dispatch=79), "median"),
            ("samples", [dict(s, prepare=float("nan")) for s in self.report["samples"]], "invalid"),
        ]:
            with self.subTest(reason=reason):
                old = self.report[key]
                self.report[key] = bad
                self.save()
                with self.assertRaisesRegex(ValueError, reason):
                    timings(self.root)
                self.report[key] = old

    def test_require_both_apps_even_if_manifest_was_rewritten(self):
        for app in ("customizer", "cad-studio"):
            for name in (f"{app}_bg.wasm", "engine-worker.js"):
                with self.subTest(app=app, name=name):
                    path = self.matched / "dist" / app / name
                    path.unlink()
                    self.record_files()
                    with self.assertRaisesRegex(ValueError, "incomplete baseline"):
                        verify(self.root)
                    path.write_bytes(b"fixture")


if __name__ == "__main__":
    unittest.main()
