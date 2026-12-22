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
        expected = {key: sizes[key] for key in ("d", "z")}
        leech = params["leech"]
        ring = params["ring"]
        for name, variant in params["variants"].items():
            if name == "baseline":
                count = ring["n"]
            else:
                # Every word fits in one block, and the words carry exactly the message.
                self.assertLessEqual(variant["bits"], leech["max_bits"])
                self.assertLessEqual(variant["last_bits"], variant["bits"])
                words = (variant["blocks"] - 1) * variant["bits"] + variant["last_bits"]
                self.assertEqual(words, 8 * sizes["m"])
                count = variant["blocks"] * leech["coordinates"]
            self.assertEqual(variant["v_count"], count)
            bits = ring["k"] * ring["n"] * variant["du"] + count * variant["dv"]
            self.assertEqual(bits, 8 * variant["ct_bytes"])
            for field in ("ek", "dk", "m", "ss"):
                expected[f"{name}.{field}"] = sizes[field]
            expected[f"{name}.ct"] = variant["ct_bytes"]
        self.assertEqual({k: len(bytes.fromhex(v)) for k, v in fields.items()}, expected)

    def test_domain_labels(self):
        params = json.loads((ROOT / "research/parameters.json").read_text())
        labels = {name: v["domain_label"] for name, v in params["variants"].items()}
        self.assertEqual(labels["baseline"], "")
        self.assertEqual(len(set(labels.values())), len(labels))
        kem = (ROOT / "crates/leech24-kem/src/kem.rs").read_text()
        for name, variant in params["variants"].items():
            self.assertIn(f'KemVariant::{variant["rust"]} => b"{variant["domain_label"]}"', kem)
