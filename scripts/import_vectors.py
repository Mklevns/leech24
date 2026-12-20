"""Extract NIST ACVP FIPS 203 ML-KEM-768 sample cases from pinned JSON files."""
import hashlib
import json
from pathlib import Path

sources = {
    "keyGen": "1708c2d54d17a53577cd56694c002ef7a6687baaf05d567a077fee770a56d713",
    "encapDecap": "42d4cf0816c9998fd43259ffd28773944be096a94dff2140346fa3f6de75f055",
}
fields = {
    "keyGen": "d z ek dk",
    "encapsulation": "ek m c k",
    "decapsulation": "dk c k",
    "decapsulationKeyCheck": "dk testPassed",
    "encapsulationKeyCheck": "ek testPassed",
}
rows = []
for kind, digest in sources.items():
    data = Path(kind + ".json").read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"Unexpected {kind} projection hash")
    for group in json.loads(data)["testGroups"]:
        if group["parameterSet"] != "ML-KEM-768":
            continue
        op = group.get("function", kind)
        for case in group["tests"]:
            values = [str(case[k]).lower() for k in fields[op].split()]
            rows.append(" ".join([op, str(case["tcId"]), *values]))
Path("crates/leech24-kem/tests/vectors/acvp.txt").write_text("\n".join(rows) + "\n")
