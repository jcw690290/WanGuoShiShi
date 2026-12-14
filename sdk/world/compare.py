"""Locate the first differing boundary of two wgss-plugin replay reports."""
import json
from itertools import zip_longest
from pathlib import Path
import sys


def same_json(left, right):
    # Python equates True with 1 even inside nested lists and dictionaries.
    return json.dumps(left, sort_keys=True) == json.dumps(right, sort_keys=True)


def difference(left, right):
    a = [left["initial"], *left["trace"]]
    b = [right["initial"], *right["trace"]]
    for step, (x, y) in enumerate(zip_longest(a, b)):
        if x is None or y is None:
            return f"step {step}: run length"
        if not same_json(x, y):
            ids = sorted(x["modules"].keys() | y["modules"].keys())
            changed = [key for key in ids if key not in x["modules"] or key not in y["modules"]
                       or not same_json(x["modules"][key], y["modules"][key])]
            if changed:
                return f"step {step}: modules {', '.join(changed)}"
            if not same_json(x["digest"], y["digest"]):
                return f"step {step}: session metadata or queue order"
            return f"step {step}: command results or query views"
        if step and not same_json(left["input"]["frames"][step-1], right["input"]["frames"][step-1]):
            return f"step {step}: input commands"
    if not same_json(left["input"], right["input"]):
        return "log configuration"


if __name__ == "__main__":
    before, after = sys.argv[1:]
    mismatch = difference(json.loads(Path(before).read_text()), json.loads(Path(after).read_text()))
    if mismatch:
        sys.exit(mismatch)
    print("Identical inputs and step reports")
