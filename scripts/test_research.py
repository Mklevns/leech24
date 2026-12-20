"""Cross-check the published parameters, fixture lengths and workspace version."""
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


class ResearchTests(unittest.TestCase):
    def test_parameters(self):
        params = json.loads((ROOT / "research/parameters.json").read_text())
        version = params["release"].removeprefix("v")
        self.assertIn(f'version = "{version}"', (ROOT / "Cargo.toml").read_text())
        fixture = ROOT / "crates/leech24-kem/tests/vectors/research.txt"
        fields = dict(line.split("=") for line in fixture.read_text().splitlines())
        sizes = params["bytes"]
        expected = {key: sizes[key] for key in ("d", "z", "ek", "dk")}
        codec = params["leech"]
        self.assertEqual((codec["blocks"] - 1) * codec["bits"] + codec["last_bits"], 8 * sizes["m"])
        ring = params["ring"]
        for name, variant in params["variants"].items():
            count = ring["n"] if name == "baseline" else codec["blocks"] * codec["coordinates"]
            self.assertEqual(variant["v_count"], count)
            bits = ring["k"] * ring["n"] * variant["du"] + count * variant["dv"]
            self.assertEqual(bits, 8 * variant["ct_bytes"])
            for field in ("m", "ss"):
                expected[f"{name}.{field}"] = sizes[field]
            expected[f"{name}.ct"] = variant["ct_bytes"]
        self.assertEqual({k: len(bytes.fromhex(v)) for k, v in fields.items()}, expected)
