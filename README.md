# `lasker`
An attempt to build a UCI-compliant chess engine from the ground up in pure Rust. The primary goal here is to learn how chess engines are written, and not necessarily to optimize performance (maybe one day that goal will change). As such, there is a lot of fluff in here that _should increase_ comprehension.

## Preview a move

Run `cargo run --quiet` and enter these commands at the engine prompt.

```text
position startpos
show g1f3
show e2e4
position fen 7k/8/8/6pP/8/8/8/K7 w - g6 0 2
show h5g6
quit
```

`show` previews a move from the current move list without playing it. The
bracketed piece and arrows appear in green. A captured piece stays on its
square in red, including during en passant. Use `show e1g1` for kingside
castling or `show a7a8q` for a queen promotion in positions that allow them.
Redirected output and terminals with `NO_COLOR` set use plain text.

## Make and unmake integration tests

[The Rust harness](tests/make_unmake.rs) walks every move Lasker generates from
positions covering the opening, castling, rook captures, en passant for
both colors, and promotions with and without captures. After every undo it
compares the entire `GameState`, including the private history, with a snapshot
of the parent. A failure shows the starting FEN and the moves leading to it.

Add positions to [tests/make_unmake_cases.txt](tests/make_unmake_cases.txt)
using `name | six-field FEN | required moves`. List one or more space-separated
moves that must appear at the root. The harness ignores blank lines and text
after `#`. Cargo embeds the file when it compiles the test.

```sh
# Quick run at depth 3
cargo test --locked --test make_unmake

# Both depths (3 and 5), with counts for each position
cargo test --locked --release --test make_unmake -- --include-ignored --show-output
```

The [GitHub Actions workflow](.github/workflows/rust.yml) runs both depths
in a separate job on pushes and pull requests to `main`. Each pair counts
once, including moves above the leaves. A missing move can leave the undo
checks green, so the Stockfish comparison checks move generation separately.

## perft testing
In order to perform [`perft`](https://www.chessprogramming.org/Perft) testing which counts the number of engine-valid moves from a given FEN string to a specified depth, `lasker` uses the same mechanism as [Stockfish](https://github.com/official-stockfish/Stockfish/blob/df0fb8471e5015bb4ba0b398c203b7faad45840e/src/uci.cpp#L146) which appends it to the `go` uci command. 

So, in order to run `perft`, build the binary or do
```bash
cargo run
```
and then `lasker` will receive the command via `stdin`. The first step is to use the `position` command to tell the engine what to set the current position as. E.g.
```bash
position fen rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1
```
then, running `perft` a specified `depth` uses the `go` command. 
```bash
go perft 2
```
This will print the number of valid moves from the starting position to a `depth` of 2.

### Compare with Stockfish

Install Python 3.9+ and [Stockfish](https://github.com/official-stockfish/Stockfish). Put `stockfish` on your PATH or set `STOCKFISH` to its executable path (for example, `/usr/games/stockfish`).
The script builds Lasker in release mode and runs both engines on the same positions.

```sh
# Starting position at depths 1–5 plus targeted rule checks
python3 tests/compare_perft.py

# Just one position
python3 tests/compare_perft.py --depth 4
python3 tests/compare_perft.py --fen '8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1' --depth 3
```

Edit [tests/perft_cases.txt](tests/perft_cases.txt) to change the local and CI suite.
Each line contains a positive depth followed by `startpos` or a six-field FEN.
Blank lines and text after `#` are ignored.

The report compares the node total and the count under each first move (perft divide).
A difference, engine error, invalid result or 120-second timeout per engine and position
exits nonzero. The [GitHub Actions workflow](.github/workflows/rust.yml) runs the same
suite independently of `cargo test --locked` on pushes and pull requests to `main`.

### Time perft

Run [the timing script](tests/time_perft.py) with the same Stockfish setup. It builds
Lasker in release mode, warms each engine once per depth and rotates the run order.
The default is nine samples at depths 4 and 5 from the starting position.

```sh
python3 tests/time_perft.py
python3 tests/time_perft.py --depth 3 --depth 4 --runs 12
python3 tests/time_perft.py --fen '8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1' --depth 3
```

To compare a change, save a release binary **before** editing, then pass its path
to the timing script after editing.

```sh
cargo build --locked --release --bin lasker
cp target/release/lasker target/lasker-before
# After editing
python3 tests/time_perft.py --baseline target/lasker-before
```

The bars show median elapsed time within each depth. Timing starts when Python
sends the position and ends when it reads the total. This includes UCI traffic
and excludes startup and compilation. A differing divide means at least one
root move count differs. Use `compare_perft.py` to investigate those cases.

## Resources
### Forums
- [Talkchess](talkchess.com)
- http://www.tckerrigan.com/Chess/TSCP/

### Wikis
- [Chess Programming Wiki](https://www.chessprogramming.org/)

### YouTube
- [Chess Engine in C](https://www.youtube.com/playlist?list=PLZ1QII7yudbc-Ky058TEaOstZHVbT-2hg)

### Other Rust Engines
- [List](https://www.chessprogramming.org/Category:Rust)
- [Chess Programming Rust Overview](https://www.chessprogramming.org/Rust)

### Helpful
- [Chess FEN Viewer](https://www.dailychess.com/chess/chess-fen-viewer.php)
