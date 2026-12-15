# `lasker`
An attempt to build a UCI-compliant chess engine from the ground up in pure Rust. The primary goal here is to learn how chess engines are written, and not necessarily to optimize performance (maybe one day that goal will change). As such, there is a lot of fluff in here that _should increase_ comprehension.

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
