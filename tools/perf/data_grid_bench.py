#!/usr/bin/env python3
"""Repeatable full-chain 100k-row data grid benchmark runner and baseline comparator.

Usage:
  python tools/perf/data_grid_bench.py                 # compare current run vs baseline
  python tools/perf/data_grid_bench.py --save-baseline # capture/update baseline JSON
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import time
from pathlib import Path
from typing import Dict, List, Tuple

ROOT = Path(__file__).resolve().parents[2]
BASELINE_PATH = Path(__file__).with_name("data_grid_baseline.json")
BASE_CMD = [
    "cargo",
    "test",
    "--profile",
    "test-quick",
    "-p",
    "antd-desktop",
    "data_grid::tests::benchmarks",
    "--",
    "--ignored",
    "--nocapture",
    "--test-threads=1",
]

PATTERNS: List[Tuple[str, str]] = [
    ("mount_ms", r"100k grid mount\+3frames = ([0-9.]+) ms"),
    ("scroll_ms_per_frame", r"100k scroll = ([0-9.]+) ms/frame"),
    ("sort_ms", r"100k sort by QPS = ([0-9.]+) ms"),
    ("quick_filter_cold_ms", r"100k quick-filter cold = ([0-9.]+) ms"),
    ("quick_filter_warm_ms", r"quick-filter cold = [0-9.]+ ms, warm = ([0-9.]+) ms"),
    ("find_cold_ms", r"100k find cold = ([0-9.]+) ms"),
    ("find_warm_ms", r"find cold = [0-9.]+ ms, warm = ([0-9.]+) ms"),
    ("grouped_mount_ms", r"100k grouped grid mount .*= ([0-9.]+) ms"),
    ("grouped_resort_ms", r"100k grouped grid re-sort = ([0-9.]+) ms"),
    ("grouping_naive_ms", r"grouping buckets: naive=([0-9.]+)ms"),
    ("grouping_hash_ms", r"grouping buckets: naive=[0-9.]+ms hash=([0-9.]+)ms"),
    ("grouping_speedup_x", r"grouping buckets: .*speedup=([0-9.]+)x"),
    ("selection_sweep_ms", r"selection union: .*sweep=([0-9.]+)ms"),
    ("selection_speedup_x", r"selection union: .*speedup=([0-9.]+)x"),
    ("ci_filter_speedup_x", r"case-insensitive filter: .*speedup=([0-9.]+)x"),
    ("infinite_scroll_ms", r"infinite model: .*scroll=([0-9.]+)ms"),
    ("infinite_find_ms", r"infinite loaded-only find r50000 = ([0-9.]+) ms"),
    ("export_tsv_ms", r"100k export TSV\(copy\) = ([0-9.]+) ms"),
    ("export_csv_ms", r"100k export CSV\(rows\) = ([0-9.]+) ms"),
    ("export_xlsx_ms", r"100k export XLSX = ([0-9.]+) ms"),
    ("export_pdf_ms", r"100k export PDF = ([0-9.]+) ms"),
]

# Metrics where higher values are better (derived speedup ratios).
SPEEDUP_METRICS = {
    "grouping_speedup_x",
    "selection_speedup_x",
    "ci_filter_speedup_x",
}
# Ignore relative jitter below this absolute duration (milliseconds) for lower-is-better timings.
ABS_TIMING_FLOOR_MS = 0.05

# Historical measurements recorded before search-cache/rendering optimizations.
PRE_OPTIMIZATION_REFERENCE: Dict[str, float] = {
    "mount_ms": 67.840,
    "scroll_ms_per_frame": 2.946,
    "sort_ms": 84.800,
    "quick_filter_warm_ms": 60.140,
    "find_warm_ms": 111.610,
    "grouped_mount_ms": 207.290,
    "grouped_resort_ms": 222.510,
}


def run_benchmarks() -> Tuple[int, str]:
    proc = subprocess.run(
        BASE_CMD,
        cwd=ROOT,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    return proc.returncode, proc.stdout


def parse_metrics(output: str) -> Dict[str, float]:
    metrics: Dict[str, float] = {}
    for key, pattern in PATTERNS:
        m = re.search(pattern, output)
        if m:
            metrics[key] = float(m.group(1))
    return metrics


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--save-baseline", action="store_true")
    parser.add_argument("--threshold", type=float, default=0.25)
    args = parser.parse_args()

    code, output = run_benchmarks()
    for line in output.splitlines():
        if "[bench]" in line or "FAILED" in line or "error[" in line:
            print(line)
    if code != 0:
        print(f"benchmark command failed with exit code {code}", file=sys.stderr)
        print(output[-4000:], file=sys.stderr)
        return code

    metrics = parse_metrics(output)
    if not metrics:
        print("no [bench] metrics parsed", file=sys.stderr)
        return 2

    if args.save_baseline:
        payload = {
            "profile": "test-quick",
            "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "metrics": metrics,
        }
        BASELINE_PATH.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(f"saved baseline -> {BASELINE_PATH.relative_to(ROOT)} ({len(metrics)} metrics)")
        return 0

    if not BASELINE_PATH.exists():
        print(f"no baseline at {BASELINE_PATH}; run with --save-baseline", file=sys.stderr)
        return 2
    baseline = json.loads(BASELINE_PATH.read_text(encoding="utf-8")).get("metrics", {})
    print(f"\n{'metric':<26} {'baseline':>12} {'current':>12} {'delta':>10}")
    regressions = []
    for key in [k for k, _ in PATTERNS if k in metrics]:
        base = baseline.get(key)
        cur = metrics[key]
        if base is None:
            print(f"{key:<26} {'-':>12} {cur:>12.3f} {'new':>10}")
            continue
        delta = (cur - base) / base * 100.0 if base else 0.0
        mark = ""
        if base > 0:
            if key in SPEEDUP_METRICS:
                regression = cur < base * (1.0 - args.threshold)
            else:
                regression = (
                    cur > base * (1.0 + args.threshold)
                    and (cur - base) > ABS_TIMING_FLOOR_MS
                )
            if regression:
                mark = " REGRESS"
                regressions.append(key)
        print(f"{key:<26} {base:>12.3f} {cur:>12.3f} {delta:>+9.1f}%{mark}")
    print(f"\n{'metric':<26} {'reference':>12} {'current':>12} {'speedup':>10}")
    for key, ref in PRE_OPTIMIZATION_REFERENCE.items():
        cur = metrics.get(key)
        if cur is None:
            continue
        speedup = ref / cur if cur > 0 else 0.0
        print(f"{key:<26} {ref:>12.3f} {cur:>12.3f} {speedup:>9.2f}x")
    if regressions:
        print(f"\nperformance regression threshold exceeded: {', '.join(regressions)}", file=sys.stderr)
        return 1
    print("\nfull-chain benchmark comparison ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
