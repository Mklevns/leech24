"""Synthetic regression tests for the assembly scanner."""
import contextlib
import io
import unittest

from ct2_scan import TARGETS, scan


def body(name, code="retq"):
    return f"{name}:\n\t{code}\n\t.size {name}, .-{name}\n"


def fixture(code="retq"):
    return body(TARGETS[0], code) + body(TARGETS[1]) + body(TARGETS[2])


def check(source):
    output = io.StringIO()
    with contextlib.redirect_stdout(output):
        scan(source.splitlines())
    return output.getvalue()


class ScannerTests(unittest.TestCase):
    def test_divisions(self):
        for op in ("div", "idiv", "divb", "idivw", "divl", "IDIVQ"):
            with self.subTest(op=op), self.assertRaisesRegex(ValueError, "division"):
                check(fixture(f".Ltmp0:\n  {op} %rcx"))

    def test_jump_list_is_complete(self):
        report = check(fixture("jne .L1\n" * 50 + "jmp .L2\ncmovb %ax, %bx"))
        self.assertEqual(report.count("jump at"), 51)
        self.assertIn("jumps=51 cmovs=1", report)

    def test_scope(self):
        source = body("other", "divq %rcx") + fixture("divsd %xmm0, %xmm1 # idiv")
        self.assertIn("PASS", check(source))

    def test_missing_duplicate_empty_and_truncated(self):
        for source in ("", fixture().replace("encode_26bit", "encode_26bit_extra"),
                       fixture() + body(TARGETS[0]), fixture("# comment"),
                       fixture().rsplit(".size", 1)[0],
                       fixture().replace(".size encode", ".size other")):
            with self.subTest(source=source), self.assertRaises(ValueError):
                check(source)

    def test_rust_symbols(self):
        for name in ("_RNvNtC123_12leech24_core5codec12decode_26bit",
                     "_ZN12leech24_core5codec12decode_26bit17h0123456789abcdefE"):
            self.assertIn("PASS", check(fixture().replace("decode_26bit", name)))


if __name__ == "__main__":
    unittest.main()
