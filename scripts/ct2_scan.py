"""Check three named bodies in rustc x86-64 ELF assembly. No dataflow analysis."""
import re
import sys
from pathlib import Path

TARGETS = ("decode_l24_torus_16q", "decode_26bit", "encode_26bit")
LABEL = re.compile(r"([\w.$]+):")
DIV = re.compile(r"i?div[bwlq]?")
JUMP = re.compile(r"j[a-z]+|loop[a-z]*")


def matches(symbol, name):
    # Accept plain fixture names, Rust v0 and legacy Rust hash suffixes.
    return symbol == name or re.fullmatch(
        rf"_R\w*leech24_core\w*{len(name)}{name}|"
        rf"_ZN\w*leech24_core\w*{len(name)}{name}17h[0-9a-f]{{16}}E", symbol
    )


def scan(lines):
    seen = set()
    active = None
    divisions = 0
    for number, raw in enumerate(lines, 1):
        line = raw.partition("#")[0].strip()
        label = LABEL.fullmatch(line)
        if label:
            symbol = label[1]
            if symbol.startswith(".L"):
                continue
            if active:
                raise ValueError(f"missing .size for {active}")
            for name in TARGETS:
                if matches(symbol, name):
                    if name in seen:
                        raise ValueError(f"duplicate symbol {name}")
                    active = symbol
                    active_name = name
                    instructions = jumps = cmovs = 0
                    print(f"Symbol: {name}")
                    break
            continue
        if not active or not line:
            continue
        if re.match(r"^\.size\b", line):
            if not re.match(rf"^\.size\s+{re.escape(active)}\s*,\s*\S", line):
                raise ValueError(f"mismatched .size for {active}")
            if not instructions:
                raise ValueError(f"empty body for {active}")
            print(f"  jumps={jumps} cmovs={cmovs}")
            seen.add(active_name)
            active = None
            continue
        if line.startswith("."):
            continue
        for statement in line.lower().split(";"):
            words = statement.split()
            if not words:
                continue
            instructions += 1
            op = words[0]
            if DIV.fullmatch(op):
                divisions += 1
                print(f"  division at {number}: {line}")
            if JUMP.fullmatch(op):
                jumps += 1
                print(f"  jump at {number}: {line}")
            cmovs += op.startswith("cmov")
    if active:
        raise ValueError(f"missing .size for {active}")
    missing = sorted(set(TARGETS) - seen)
    if missing:
        raise ValueError("missing symbols: " + ", ".join(missing))
    if divisions:
        raise ValueError(f"{divisions} integer division instruction(s)")
    print("PASS: no div/idiv mnemonics in the three bodies. Review jumps manually.")


if __name__ == "__main__":
    try:
        with Path(sys.argv[1]).open() as source:
            scan(source)
    except (OSError, ValueError) as error:
        sys.exit(f"FAIL: {error}")
