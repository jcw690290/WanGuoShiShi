"""Linux release measurements in independent processes. Run after sdk/build.sh."""
from pathlib import Path
import argparse
import json
import os
import subprocess
import tempfile

parser = argparse.ArgumentParser()
parser.add_argument("host", type=Path)
parser.add_argument("workload", choices=("year", "burst", "century"))
parser.add_argument("--runs", type=int, default=3)
args = parser.parse_args()
if not 1 <= args.runs <= 20:
    parser.error("runs must be in 1..20")
dist = Path(__file__).resolve().parents[1] / "dist"
days = {"year":365,"burst":28,"century":36500}[args.workload]
pattern = "world-*.wgss-plugin" if args.workload=="century" else "load.*.wgss-plugin"
records = []
with tempfile.TemporaryDirectory() as root:
    for pkg in sorted(dist.glob(pattern)):
        subprocess.run([args.host,"install",root,pkg],stdout=subprocess.DEVNULL,check=True)
    for iteration in range(args.runs):
        with tempfile.TemporaryFile() as out:
            with subprocess.Popen([args.host,"bench",root,dist/(args.workload+".json"),str(days)],stdout=out) as proc:
                _, status, usage = os.wait4(proc.pid,0)
                proc.returncode = os.waitstatus_to_exitcode(status)
                if proc.returncode:
                    raise SystemExit(proc.returncode)
            out.seek(0)
            result = json.load(out)
        result["max_rss_kib"] = usage.ru_maxrss
        if records and result["checkpoints"] != records[0]["checkpoints"]:
            raise RuntimeError(f"divergence on run {iteration+1}")
        records.append(result)
print(json.dumps(records,indent=2))
