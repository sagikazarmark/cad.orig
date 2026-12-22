"""Negative controls for the offline geometry comparison."""
import json
import tempfile
import unittest
from pathlib import Path
from zipfile import ZipFile

from check import match, read, scaled, transform
from xml.etree.ElementTree import Element
from profile import MACHINE
from run import CASES, RELEASES


class CompareTest(unittest.TestCase):
    a = ("key", [(0., 0., 0.), (3., 0., 0.), (0., 2., 0.)], [(0, 1, 2)])
    shift = (1., 2., 0.)
    translated = [(1., 4., 0.), (1., 2., 0.), (4., 2., 0.)]

    def test_reindexed(self):
        b = ("key", self.translated, [(2, 0, 1)])
        self.assertEqual(match(self.a, b, self.shift), 0.)
        with self.assertRaises(AssertionError):
            match(self.a, b, (0., 0., 0.))

    def test_winding(self):
        with self.assertRaises(AssertionError):
            match(self.a, ("key", self.translated, [(1, 0, 2)]), self.shift)

    def test_scale_identity(self):
        a = ("key", self.a[1]+[(0.,0.,5.)], self.a[2])
        def resize(scale):
            return ("key",[tuple(x*s for x,s in zip(v,scale)) for v in a[1]],a[2])
        b=resize([1.1]*3)
        scaled([a,a],[a,b],1)
        for bad in ([b,b],[b,a],[b],[a,resize([1.,1.1,1.1])],[a,a]):
            with self.assertRaises(AssertionError):
                scaled([a,a],bad,1)
        # A sibling can keep its dimensions while changing pose or topology.
        for sibling in (("key",[(x+.01,y,z) for x,y,z in a[1]],a[2]),
                        ("key",a[1],[(0,2,1)]),
                        ("key",a[1][:-1]+[(.02,0.,5.)],a[2])):
            with self.assertRaises(AssertionError):
                scaled([a,a],[sibling,b],1)

    def test_invalid_matrix(self):
        for first in ("-1","0","NaN","inf","1 1"):
            with self.assertRaises(AssertionError):
                transform(self.a[1],Element("item",transform=first+" 0 0 0 1 0 0 0 1 0 0 0"))

    def test_vertex(self):
        for last in [(4.01, 2., 0.), self.translated[0], (4., 2., .1)]:
            with self.assertRaises(AssertionError):
                match(self.a, ("key", [*self.translated[:2], last], self.a[2]), self.shift)

    def test_sliced_member(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "control.3mf"
            with ZipFile(path, "w") as z:
                z.writestr("Metadata/plate_1.gcode", b"")
            with self.assertRaises(AssertionError):
                read(path)

    def test_recorded_routes(self):
        evidence = Path("docs/m5.5/evidence")
        report = json.loads((evidence / "slicers/report.json").read_text())
        hashes = {f: h for h, f in (line.split() for line in
                  (evidence / "SHA256SUMS").read_text().splitlines())}
        shifts = {"edited": [0, -5.246, 0], "a1": [0, 0, 0],
                  "small1": [53, 53, 0], "small2": [53, 53, 0]}
        for app, (version, _, url, digest) in RELEASES.items():
            vendor = report[app]
            self.assertEqual((vendor["version"], vendor["url"], vendor["sha256"]),
                             (version, url, digest))
            self.assertEqual(vendor["gui_profile"], MACHINE)
            for case, path in CASES.items():
                row = vendor["cases"][case]
                self.assertEqual(row["input_sha256"], hashes[path])
                routes = ["cli", "open", "add"]
                if case == "edited":
                    routes += ["startup", "drag_part_004"]
                for route in routes:
                    check = row[route]
                    self.assertLess(check["max_error_mm"], .001)
                    self.assertEqual(len(check["names"]), len(row["triangles"]))
                    if case in shifts:
                        names = [f"part-{i+1:03}" for i in range(len(row["triangles"]))]
                        self.assertEqual(check["names"], names)
                    if route == "drag_part_004":
                        self.assertLess(check["shift_mm"][0], -10)
                    else:
                        expected = [0, 0, 0] if route == "cli" else shifts.get(case, [62.5, 71.5, 0])
                        self.assertEqual(check["shift_mm"], expected)


if __name__ == "__main__":
    unittest.main()
