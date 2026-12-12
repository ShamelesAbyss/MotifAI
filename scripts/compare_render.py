"""Compare locked, optimized binaries on the same validated local scores."""
import argparse
import hashlib
import json
import math
import pathlib
import platform
import statistics
import subprocess
import tempfile
import time

def command(binary, *args):
    return subprocess.check_output([binary, *args], timeout=30)

def stats(samples):
    return dict(median_ms=round(statistics.median(samples), 2),
                p95_ms=round(sorted(samples)[math.ceil(.95 * len(samples)) - 1], 2))

def compare(before, after, fixtures, count):
    result = {}
    bins = {"before": before.resolve(strict=True), "after": after.resolve(strict=True)}
    with tempfile.TemporaryDirectory(prefix="motif-render-benchmark-") as tmp:
        scratch = pathlib.Path(tmp)
        for score in fixtures:
            rows = {}
            for name, binary in bins.items():
                file = scratch / f"{name}-warm.wav"
                command(binary, "render-score", score, file)
                rows[name] = {"wav_sha256": hashlib.sha256(file.read_bytes()).hexdigest(),
                              "render_ms": [], "analysis_ms": []}
                file.unlink()
            if rows["before"]["wav_sha256"] != rows["after"]["wav_sha256"]:
                raise ValueError(f"{score.name}: outputs differ; not a like-for-like comparison")
            for index in range(count):
                order = list(bins) if index % 2 == 0 else list(reversed(bins))
                for name in order:
                    file = scratch / f"{name}-{index}.wav"
                    start = time.perf_counter()
                    command(bins[name], "render-score", score, file)
                    rows[name]["render_ms"].append((time.perf_counter() - start) * 1000)
                    start = time.perf_counter()
                    command(bins[name], "analyze", file)
                    rows[name]["analysis_ms"].append((time.perf_counter() - start) * 1000)
                    file.unlink()
            for row in rows.values():
                row["render"] = stats(row.pop("render_ms"))
                row["analysis"] = stats(row.pop("analysis_ms"))
            result[score.stem] = rows
    return result

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=pathlib.Path)
    parser.add_argument("after", type=pathlib.Path)
    parser.add_argument("scores", nargs="+", type=pathlib.Path)
    parser.add_argument("--iterations", type=int, default=12, choices=range(2, 101), metavar="2–100")
    args = parser.parse_args()
    result = compare(args.before, args.after, args.scores, args.iterations)
    print(json.dumps({"system": platform.platform(), "warmups": 1,
                      "samples_per_binary_score": args.iterations, "results": result}, indent=2))

if __name__ == "__main__":
    main()
