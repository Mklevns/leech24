import copy
import json
import tempfile
import unittest
from pathlib import Path

from metrics import compare, parse

P1 = Path(__file__).resolve().parents[1] / "benchmarks" / "p1"


class MetricsTests(unittest.TestCase):
    def setUp(self):
        self.old = json.loads((P1 / "metrics.json").read_text())
        self.new = copy.deepcopy(self.old)

    def test_slowdown(self):
        self.new["us"]["default"]["dispatch"] *= 1.11
        text, count = compare(self.old, self.new, 10)
        self.assertEqual(count, 1)
        self.assertIn("+11.00%", text)

    def test_boundary(self):
        self.new["us"]["avx512"]["dispatch"] *= 1.1
        self.assertEqual(compare(self.old, self.new, 10)[1], 0)

    def test_mismatched_backend(self):
        self.new["backend"]["avx512"] = "Scalar"
        with self.assertRaisesRegex(ValueError, "incompatible backend"):
            compare(self.old, self.new, 10)

    def test_missing_and_nonfinite(self):
        for value in (0, float("nan"), float("inf")):
            self.new["us"]["default"]["dispatch"] = value
            with self.assertRaises(ValueError):
                compare(self.old, self.new, 10)
        del self.new["us"]["default"]["dispatch"]
        with self.assertRaises(ValueError):
            compare(self.old, self.new, 10)

    def test_parse_and_truncation(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            for stem in ("bench_simd", "bench_pareto"):
                name = stem + "-default.txt"
                path = directory / name
                path.write_text("Backend: Avx2\n" + (P1 / name).read_text())
            self.assertEqual(parse(directory, "default")[1], self.old["us"]["default"])
            path.write_text(path.read_text().split("LEECH-24-768-B")[0])
            with self.assertRaises(ValueError):
                parse(directory, "default")

    def test_parse_keygen_label_without_shared(self):
        # Key generation is per variant, so bench_pareto prints "KeyGen"; older records say "Shared KeyGen".
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            for stem in ("bench_simd", "bench_pareto"):
                name = stem + "-default.txt"
                text = "Backend: Avx2\n" + (P1 / name).read_text()
                (directory / name).write_text(text.replace("Shared KeyGen", "KeyGen"))
            self.assertEqual(parse(directory, "default")[1], self.old["us"]["default"])
