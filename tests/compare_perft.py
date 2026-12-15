"""Compare Lasker and Stockfish perft totals and root moves over UCI."""

import argparse
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CASES_FILE = ROOT / "tests" / "perft_cases.txt"


def position_for(fen):
    fields = fen.split()
    if len(fields) != 6 or fields[1] not in ("w", "b"):
        raise ValueError("expected a six-field FEN with side w or b")
    return "fen " + " ".join(fields)


def load_cases(path):
    cases = []
    for number, line in enumerate(path.read_text().splitlines(), 1):
        line = line.partition("#")[0].strip()
        if not line:
            continue
        try:
            depth, board = line.split(maxsplit=1)
            depth = int(depth)
            if depth < 1:
                raise ValueError("depth must be positive")
            position = board if board == "startpos" else position_for(board)
        except ValueError as error:
            raise ValueError(f"{path}:{number}: {error}") from error
        cases.append((position, depth))
    if not cases:
        raise ValueError(f"{path}: no perft cases")
    return cases


def parse(output, position, depth, lasker):
    # Lasker prints algebraic castling, Stockfish uses UCI king coordinates.
    rank = "1" if position == "startpos" or position.split()[2] == "w" else "8"
    castles = {"0-0": f"e{rank}g{rank}", "0-0-0": f"e{rank}c{rank}"}
    prefix = f"depth {depth}: " if lasker else ""
    label = "total nodes searched: " if lasker else "Nodes searched: "
    moves = {}
    total = None
    for line in output.splitlines():
        line = line.strip()
        if line.startswith("error "):
            raise ValueError(line)
        if line.startswith(label):
            if total is not None:
                raise ValueError("duplicate total")
            total = int(line[len(label):])
            continue
        match = re.fullmatch(prefix + r"([a-h][1-8][a-h][1-8][qrbn]?|0-0(?:-0)?): ([0-9]+)", line)
        if match:
            move, count = match.groups()
            move = castles.get(move, move)
            if move in moves:
                raise ValueError(f"duplicate move {move}")
            moves[move] = int(count)
        elif line.startswith("depth "):
            raise ValueError(f"unexpected divide line {line}")
    if total is None or sum(moves.values()) != total:
        raise ValueError(f"missing or inconsistent total {total}, moves sum to {sum(moves.values())}")
    return total, moves


def run(engine, position, depth, lasker=False):
    result = subprocess.run(
        [engine], input=f"position {position}\ngo perft {depth}\nquit\n",
        capture_output=True, text=True, timeout=120,
    )
    if result.returncode:
        raise ValueError(f"{engine} exited {result.returncode}: {(result.stderr or result.stdout)[-500:]}")
    try:
        return parse(result.stdout, position, depth, lasker)
    except ValueError as error:
        raise ValueError(f"{engine}: {error} {result.stderr.strip()}") from error


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fen", help="quoted six-field FEN (defaults to startpos)")
    parser.add_argument("--depth", type=int, help="one positive depth instead of the suite")
    args = parser.parse_args()
    if args.depth is not None and args.depth < 1:
        parser.error("depth must be positive")
    try:
        if args.fen is not None:
            cases = [(position_for(args.fen), args.depth or 1)]
        elif args.depth:
            cases = [("startpos", args.depth)]
        else:
            cases = load_cases(CASES_FILE)
    except (OSError, ValueError) as error:
        parser.error(str(error))

    stockfish = shutil.which(os.environ.get("STOCKFISH", "stockfish"))
    if not stockfish:
        parser.error("install Stockfish on PATH or set STOCKFISH to its executable path")

    try:
        subprocess.run(
            ["cargo", "build", "--locked", "--release", "--bin", "lasker"],
            cwd=ROOT, check=True,
        )
    except (OSError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
    lasker = ROOT / os.environ.get("CARGO_TARGET_DIR", "target") / "release" / "lasker"

    failures = 0
    for position, depth in cases:
        print(f"{position} depth {depth}", flush=True)
        try:
            expected = run(stockfish, position, depth)
            actual = run(lasker, position, depth, lasker=True)
        except (OSError, subprocess.TimeoutExpired, ValueError) as error:
            print(f"  ERROR {error}")
            failures += 1
            continue
        if actual == expected:
            print(f"  PASS {actual[0]} nodes")
            continue
        failures += 1
        print(f"  FAIL Stockfish {expected[0]}, Lasker {actual[0]}")
        for move in sorted(expected[1].keys() | actual[1].keys()):
            want, got = expected[1].get(move), actual[1].get(move)
            if want != got:
                print(f"    {move}: Stockfish {want if want is not None else 'missing'}, "
                      f"Lasker {got if got is not None else 'missing'}")
    print(f"{failures} of {len(cases)} comparisons failed")
    return int(failures != 0)


if __name__ == "__main__":
    sys.exit(main())
