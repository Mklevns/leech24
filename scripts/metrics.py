"""Record release benchmark latencies and compare like-for-like runs."""
import argparse
import json
import math
import os
import platform
import re
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

FEATURES = ("default", "avx512")
# Stable name prefixes; the parenthesised parameters may change between records.
VARIANTS = ("FIPS 203 ML-KEM-768", "LEECH-24-768-A", "LEECH-24-768-B")
FIELDS = ("scalar_i64", "scalar_u32", "dispatch", "keygen.median", "keygen.p95", "keygen.p99")
KEM_FIELDS = ("encaps.median", "decaps.median", "decaps.p99")


def one(pattern, text):
    matches = re.findall(pattern, text, re.M)
    if len(matches) != 1:
        raise ValueError(f"expected one match for {pattern}, got {len(matches)}")
    return matches[0]


def parse(directory, feature):
    simd = (directory / f"bench_simd-{feature}.txt").read_text()
    kem = (directory / f"bench_pareto-{feature}.txt").read_text()
    backend = one(r"^Backend: (Scalar|Avx2|Avx512)$", simd)
    if backend != one(r"^Backend: (Scalar|Avx2|Avx512)$", kem):
        raise ValueError("inconsistent runtime backends")
    one(r"\b1000 iters\)", simd)
    one(r"\b300 iters\)", kem)
    values = [one(re.escape(label) + r"\s*:\s*([\d.]+) us/block", simd)
              for label in ("(CT1 i64 scalar)", "(u32 scalar)", "(AVX2/AVX-512)")]
    # Older records print "Shared KeyGen"; per-variant key generation prints "KeyGen".
    keygen = one(r"^(?:Shared )?KeyGen .*", kem)
    values.extend(one(label + r" =\s*([\d.]+) us", keygen) for label in ("median", "P95", "P99"))
    metrics = dict(zip(FIELDS, map(float, values)))
    for name, variant in zip(("baseline", "a", "b"), VARIANTS):
        row = one("^" + re.escape(variant) + r"\b[^|]*\|.*", kem)
        fields = row.split("|")
        if len(fields) != 6:
            raise ValueError("unexpected KEM columns")
        for key, cell in zip(KEM_FIELDS, fields[3:]):
            metrics[f"{name}.{key}"] = float(one(r"^\s*([\d.]+) us\s*$", cell))
    return backend, metrics


def validate(run):
    expected = set(FIELDS) | {f"{v}.{k}" for v in ("baseline", "a", "b") for k in KEM_FIELDS}
    if run["schema"] != 1 or set(run["us"]) != set(FEATURES):
        raise ValueError("unexpected schema or feature set")
    for feature in FEATURES:
        data = run["us"][feature]
        if set(data) != expected or any(not math.isfinite(v) or v <= 0 for v in data.values()):
            raise ValueError(f"invalid or missing measurements for {feature}")


def record(directory):
    cpu = one(r"^model name\s*:\s*(.+)$", Path("/proc/cpuinfo").read_text().split("\n\n")[0])
    run = dict(schema=1, utc=datetime.now(timezone.utc).isoformat(), cpu=cpu,
               arch=platform.machine(), os=platform.system(), core=int(os.environ["CPU"]),
               rustc=subprocess.check_output(["rustc", "-V"], text=True).strip(),
               revision=os.getenv("GITHUB_SHA", "local"), backend={}, us={})
    for feature in FEATURES:
        run["backend"][feature], run["us"][feature] = parse(directory, feature)
    validate(run)
    return run


def compare(old, new, threshold):
    if not math.isfinite(threshold) or threshold < 0:
        raise ValueError("threshold must be finite and nonnegative")
    validate(old)
    validate(new)
    for key in ("cpu", "arch", "os", "core", "rustc", "backend"):
        if old[key] != new[key]:
            raise ValueError(f"incompatible {key}: {old[key]} vs {new[key]}")
    lines = ["| Build | Metric | Previous µs | Current µs | Change | Flag |",
             "| --- | --- | ---: | ---: | ---: | --- |"]
    failures = 0
    for feature in FEATURES:
        for key, value in sorted(new["us"][feature].items()):
            prev = old["us"][feature][key]
            change = 100 * (value - prev) / prev
            flag = change > threshold + 1e-9
            failures += flag
            lines.append(f"| {feature} | {key} | {prev:.2f} | {value:.2f} | {change:+.2f}% | "
                         f"{'review' if flag else ''} |")
    return f"{failures} increases above {threshold:g}%.\n\n" + "\n".join(lines) + "\n", failures


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", type=Path)
    parser.add_argument("--baseline", type=Path, default=os.getenv("BASELINE"))
    parser.add_argument("--threshold", type=float, default=os.getenv("THRESHOLD", "10"))
    parser.add_argument("--strict", action="store_true", default=os.getenv("STRICT") == "1")
    args = parser.parse_args()
    if args.strict and not args.baseline:
        parser.error("--strict requires a baseline")
    output = args.directory / "metrics.json"
    if args.baseline and args.baseline.resolve() == output.resolve():
        parser.error("choose a separate output directory")
    run = record(args.directory)
    output.write_text(json.dumps(run, indent=2, sort_keys=True) + "\n")
    if args.baseline:
        report, flags = compare(json.loads(args.baseline.read_text()), run, args.threshold)
        (args.directory / "changes.md").write_text(report)
        print(report)
        if flags and args.strict:
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
