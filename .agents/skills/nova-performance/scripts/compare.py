#!/usr/bin/env python3
"""Compare sequenced frame times. Only Python's standard library is required."""
import argparse
import csv
import json
import math
import re
import statistics
from pathlib import Path

INVALID = re.compile(
    r"uncaptured wgpu|validation error|shader error|script error|checksum\s+0\b|^error:",
    re.I | re.M,
)


def number(value, name, allow_zero=False):
    x = float(value)
    if not math.isfinite(x) or x < 0 or (not allow_zero and x == 0):
        raise ValueError(f"invalid {name}: {value}")
    return x


def read_run(path):
    log = path.with_suffix(".log")
    if log.exists() and INVALID.search(log.read_text(errors="replace")):
        raise ValueError(f"invalid render in {log}")
    frames = []
    times = []
    with path.open(encoding="utf-8-sig", newline="") as stream:
        for row in csv.DictReader(stream):
            frame = row["frame"].strip()
            if not frame:
                raise ValueError(f"empty frame ID in {path}")
            frames.append(frame)
            times.append(number(row["total_us"], "frame time"))
    if not frames or len(frames) != len(set(frames)):
        raise ValueError(f"empty or duplicate frame IDs in {path}")
    meta = path.with_suffix(".json")
    stats = json.loads(meta.read_text(encoding="utf-8")) if meta.exists() else {}
    if stats.get("frames", len(times)) != len(times):
        raise ValueError(f"unexpected frame count in {path}")
    return frames, times, stats


def summarize(runs):
    ms = sorted(t / 1000 for _, times, _ in runs for t in times)
    fps = [len(ts) * 1e6 / sum(ts) for _, ts, _ in runs]
    out = {
        "frames": len(ms),
        "round_fps": fps,
        "fps": len(ms) * 1000 / sum(ms),
        "low_1pct": 1000 / statistics.mean(ms[-math.ceil(len(ms) / 100):]),
        "p95_ms": ms[math.ceil(len(ms) * 0.95) - 1],
    }
    stats = [r[2] for r in runs]
    if all("cpu" in s and "seconds_sampled" in s for s in stats):
        secs = [number(s["seconds_sampled"], "sample window") for s in stats]
        out["cpu_pct"] = sum(
            number(s["cpu"], "cpu", True) * t for s, t in zip(stats, secs)
        ) / sum(secs)
    for field in ("footprint", "rss"):
        if all(field in s for s in stats):
            out[f"peak_{field}_mib"] = max(number(s[field], field) for s in stats)
    return out


def compare(before, after):
    if not before or len(before) != len(after):
        raise ValueError("both builds must have the same nonzero round count")
    paths = [p.resolve() for p in before + after]
    if len(set(paths)) != len(paths):
        raise ValueError("each round needs a separate input file")
    runs = [read_run(p) for p in paths]
    if any(r[0] != runs[0][0] for r in runs):
        raise ValueError("frame IDs or playback order differ between runs")
    a = summarize(runs[:len(before)])
    b = summarize(runs[len(before):])
    changes = {
        key: 100 * (b[key] / value - 1) for key, value in a.items()
        if key in b and key not in ("frames", "round_fps") and value
    }
    return {"before": a, "after": b, "change_pct": changes}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("--before", "--after"):
        parser.add_argument(option, type=Path, nargs="+", required=True)
    args = parser.parse_args()
    try:
        print(json.dumps(compare(args.before, args.after), indent=2, allow_nan=False))
    except (OSError, ValueError, KeyError, TypeError, AttributeError, csv.Error) as exc:
        parser.error(str(exc))
