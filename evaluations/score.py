"""Score synthetic output against reviewed exact alternatives without logging text."""
import argparse
import hashlib
import json
from pathlib import Path

fixture = Path(__file__).with_name("cases.jsonl").read_bytes()
cases = {case["id"]: case for case in map(json.loads, fixture.splitlines())}


def score(outputs):
    return [key for key, case in cases.items()
            if outputs.get(key) not in [case["expected"], *case.get("accepted", [])]]


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("outputs", type=Path)
    parser.add_argument("--model", required=True)
    args = parser.parse_args()
    failed = score(json.loads(args.outputs.read_text()))
    print(json.dumps({"model": args.model, "fixture_sha256": hashlib.sha256(fixture).hexdigest(),
                      "total": len(cases), "failed": failed}))
    raise SystemExit(bool(failed))
