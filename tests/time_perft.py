"""Time warm UCI perft runs. See --help for positions and baseline comparisons."""

import argparse
import os
import shutil
import statistics
import subprocess
import sys
import threading
from contextlib import ExitStack, contextmanager
from pathlib import Path
from time import perf_counter_ns

from compare_perft import ROOT, parse, position_for


@contextmanager
def engine(binary):
    with subprocess.Popen(
        [binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True,
    ) as process:
        try:
            yield process
        finally:
            # Lasker loops on EOF, so always send an explicit quit.
            if process.poll() is None:
                try:
                    process.stdin.write("quit\n")
                    process.stdin.flush()
                    process.wait(timeout=5)
                except (BrokenPipeError, subprocess.TimeoutExpired):
                    process.kill()


def sample(process, position, depth, lasker):
    """Time the request through the total. Validate its divide outside the timer."""
    label = "total nodes searched:" if lasker else "Nodes searched:"
    request = f"position {position}\ngo perft {depth}\n"
    output = []
    timeout = threading.Timer(120, process.kill)
    timeout.start()
    try:
        start = perf_counter_ns()
        process.stdin.write(request)
        process.stdin.flush()
        for line in process.stdout:
            output.append(line)
            if line.startswith(label):
                elapsed = perf_counter_ns() - start
                break
        else:
            raise ValueError(f"{process.args[0]} exited or timed out before the total")
    finally:
        timeout.cancel()
    return elapsed / 1e6, parse("".join(output), position, depth, lasker)


def benchmark(engines, position, depth, runs):
    # Warm each process and establish its reference divide before timing.
    expected = {}
    samples = {name: [] for name in engines}
    for name, process in engines.items():
        _, expected[name] = sample(process, position, depth, name != "Stockfish")

    names = list(engines)
    for i in range(runs):
        offset = i % len(names)
        for name in names[offset:] + names[:offset]:
            ms, result = sample(engines[name], position, depth, name != "Stockfish")
            if result != expected[name]:
                raise ValueError(f"{name} returned inconsistent counts at depth {depth}")
            samples[name].append(ms)
    return expected, samples


def report(depth, expected, samples):
    medians = {name: statistics.median(times) for name, times in samples.items()}
    longest = max(medians.values())
    print(f"\nDepth {depth}   |   median wall time (shorter is faster)")
    print(f"{'Engine':<11} {'Nodes':>11} {'Median ms':>10} {'Min ms':>9} "
          f"{'Max ms':>9} {'Mn/s':>9}   {'Divide¹':<8} Time")
    for name, times in samples.items():
        nodes = expected[name][0]
        ms = medians[name]
        match = "ref" if name == "Stockfish" else (
            "match" if expected[name] == expected["Stockfish"] else "differs"
        )
        bar = "#" * round(24 * ms / longest) or "<"
        print(f"{name:<11} {nodes:>11,} {ms:10.3f} {min(times):9.3f} "
              f"{max(times):9.3f} {nodes / (ms * 1000):9.2f}   {match:<8} {bar}")
    if "Baseline" in samples:
        if expected["Baseline"] == expected["Lasker"]:
            change = 100 * (medians["Lasker"] / medians["Baseline"] - 1)
            print(f"Lasker vs baseline: {change:+.1f}% median time, identical divide")
        else:
            print("Baseline and Lasker returned different root counts.")
    if expected["Lasker"] == expected["Stockfish"]:
        print(f"Lasker took {medians['Lasker'] / medians['Stockfish']:.2f}x Stockfish's time.")
    else:
        print("Different trees. Run tests/compare_perft.py for the move differences.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--depth", type=int, action="append", help="repeatable, defaults to 4 and 5")
    parser.add_argument("--runs", type=int, default=9, help="timed runs per engine per depth")
    parser.add_argument("--fen", help="quoted six-field FEN, defaults to startpos")
    parser.add_argument("--baseline", type=Path, help="optional earlier Lasker release binary")
    args = parser.parse_args()
    depths = args.depth or [4, 5]
    if args.runs < 1 or min(depths) < 1:
        parser.error("depths and runs must be positive")
    try:
        position = position_for(args.fen) if args.fen is not None else "startpos"
    except ValueError as error:
        parser.error(str(error))
    stockfish = shutil.which(os.environ.get("STOCKFISH", "stockfish"))
    if not stockfish:
        parser.error("install Stockfish on PATH or set STOCKFISH to its executable path")
    binaries = {}
    if args.baseline:
        binaries["Baseline"] = args.baseline.resolve()
    target = ROOT / os.environ.get("CARGO_TARGET_DIR", "target")
    binaries["Lasker"] = target / "release" / "lasker"
    binaries["Stockfish"] = stockfish
    if binaries.get("Baseline") == binaries["Lasker"].resolve():
        parser.error("copy the baseline outside the current build output first")

    build = subprocess.run(
        ["cargo", "build", "--locked", "--release", "--bin", "lasker"],
        cwd=ROOT, stderr=subprocess.PIPE, text=True,
    )
    if build.returncode:
        sys.exit(build.stderr)
    print(f"{position}   |   {args.runs} timed runs after 1 warmup per depth", flush=True)
    with ExitStack() as stack:
        engines = {name: stack.enter_context(engine(path)) for name, path in binaries.items()}
        for depth in depths:
            report(depth, *benchmark(engines, position, depth, args.runs))
            sys.stdout.flush()
    print("\nMn/s = million leaf nodes per second. ¹ Root move counts vs Stockfish.")
    print("Timing includes UCI input and output. Bars scale per depth. < means under half a bar unit.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as error:
        sys.exit(str(error))
