"""Run one isolated synthetic process per size on Linux. Emits JSON Lines."""
import argparse
import json
import resource
import subprocess
import time

parser = argparse.ArgumentParser()
parser.add_argument("--binary", default="target/release/examples/measure")
parser.add_argument("sizes", nargs="*", type=int, default=[1000, 10000, 100000, 1000000])
args = parser.parse_args()
for size in args.sizes:
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    start = time.monotonic()
    row = json.loads(subprocess.check_output([args.binary, str(size)]))
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    row.update(
        elapsed_s=round(time.monotonic() - start, 3),
        cpu_user_s=round(after.ru_utime - before.ru_utime, 3),
        cpu_system_s=round(after.ru_stime - before.ru_stime, 3),
    )
    print(json.dumps(row, sort_keys=True), flush=True)
