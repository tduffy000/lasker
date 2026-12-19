# En passant in Lasker

Lasker already records the square a pawn passes over on a double push and restores it on undo. The main problems are in move generation and king safety. **An en passant capture lands on an empty diagonal square and removes a pawn from a different square.** Both changes matter when deciding whether the moving side's king is safe.

## Reproducing the discrepancies

Each row compares the legal moves from one FEN at depth 1. The counts come from running Lasker and Stockfish on the same positions. The move column identifies the exact difference.

| Case | Stockfish | Lasker | Move in Lasker |
| --- | ---: | ---: | --- |
| 1. Sideways capture | 4 | 5 | Extra `e6d6` |
| 2. Exposed rook attack | 16 | 17 | Extra `f4e3` |
| 3. Capturing a checking pawn | 8 | 7 | Missing `e5d6` |
| 4. Moving along a pin | 7 | 6 | Missing `e5d6` |

Run this from the repository root with Stockfish on your path. Compare the individual moves as well as the totals. Equal counts can hide a missing move and an extra move.

```sh
cargo build --locked
for fen in \
  '7k/8/4P3/3p4/8/8/8/K7 w - d6 0 2' \
  '8/2p5/3p4/KP5r/1R2Pp1k/8/6P1/8 b - e3 0 1' \
  '7k/8/8/3pP3/4K3/8/8/8 w - d6 0 2' \
  '7k/2b5/8/3pP3/5K2/8/8/8 w - d6 0 2'
do
  for engine in stockfish ./target/debug/lasker
  do
    printf '\n%s  %s\n' "$engine" "$fen"
    printf 'position fen %s\ngo perft 1\nquit\n' "$fen" | "$engine"
  done
done
```

### 1. A pawn can capture sideways

[The en passant branch in `generate_pawn_moves`](../src/play/move_gen.rs#L137) accepts a diagonal square one rank north or south of the en passant target. In case 1, the white pawn on e6 attacks d7. The extra southward adjustment matches d6 and produces the sideways move `e6d6`.

The diagonal loop already accounts for pawn color and direction. Require `position.en_passant == Some(diag_sq)`, an empty destination, and an opposing pawn on the capture square. For a white capture the target must be on rank 6. For Black it must be on rank 3.

### 2. En passant exposes a rook attack

In case 2, Black's king on h4 and White's rook on b4 share a rank. The white pawn on e4 and the black pawn on f4 both block the rook.

```text
                         a b c d e f g h
Before                   . R . . P p . k
Remove f4 alone          . R . . P . . k
After f4e3 en passant    . R . . . . . k
```

[`is_square_pinned`](../src/play/board/mod.rs#L248) removes only the moving pawn. The pawn on e4 still shields the king, so the pin test passes. Since Black starts outside check, [the generator](../src/play/move_gen.rs#L158) accepts the move without testing the resulting board.

After the capture, both e4 and f4 are empty. The rook attacks h4, making `f4e3` illegal. **Every en passant candidate needs a king safety check**, even when the moving side starts outside check.

### 3. En passant can resolve check

In case 3, the black pawn on d5 checks the white king on e4. White can escape by playing `e5d6` en passant.

[`move_alleviates_check`](../src/play/move_gen.rs#L10) clones the board and removes an enemy piece only if it occupies the destination. The destination d6 is empty, so the simulated board still has a black pawn on d5 attacking e4. Lasker rejects a legal escape.

The simulation must remove the pawn from d5, move the white pawn from e5 to d6, and then test the white king.

### 4. A pinned pawn can move along the pin

In case 4, the bishop on c7 attacks along the diagonal c7–d6–e5–f4. The white pawn on e5 shields the king on f4. After `e5d6` the pawn still blocks the same diagonal.

[The early return for pinned pawns](../src/play/move_gen.rs#L66) discards the pawn before the generator considers this capture. Let the candidate reach the king safety check. If the early return is removed for all pawn moves, check the resulting board for ordinary pawn moves too.

## Make, unmake, and the failing test

[`make_move`](../src/play/move/mod.rs#L96) saves the previous target, sets the passed-over square on a double push, and clears it otherwise. [`unmake_move`](../src/play/move/mod.rs#L177) restores the previous target. The existing `test_make_unmake_move_en_passant` passes for `e2e4` followed by `f4e3`.

[`test_make_unmake_en_passant_h5g6`](../src/play/move/mod.rs#L651) fails **before it calls `make_move`**. Its FEN puts a white pawn on f5, a black pawn on g5, and no pawn on h5. The assertions expect a white pawn on g5 and a black pawn on h5. The move `h5g6` goes north, so White must be the capturing side.

Use this minimal position after Black plays `g7g5` to test `h5g6`.

```text
7k/8/8/6pP/8/8/8/K7 w - g6 0 2
```

Both engines generate five legal moves here, including `h5g6`. The move should store `Some(Piece::BlackPawn)` as the captured piece.

| State | h5 | g5 | g6 | Target | Side to move |
| --- | --- | --- | --- | --- | --- |
| Before | White pawn | Black pawn | Empty | g6 | White |
| After `h5g6` | Empty | Empty | White pawn | None | Black |
| After undo | White pawn | Black pawn | Empty | g6 | White |

## Suggested implementation

Keep the current move encoding and en passant history. Give `Move` one way to find the captured piece. For en passant, the captured pawn sits on the destination file and the starting rank.

```rust
pub fn capture_sq(&self) -> Square {
    if self.en_passant() {
        Square::new(self.to_sq().file(), self.from_sq().rank())
    } else {
        self.to_sq()
    }
}
```

| Capture | Destination | Captured piece |
| --- | --- | --- |
| `e5d6` en passant | d6 | d5 |
| `f4e3` en passant | e3 | e4 |
| `h5g6` en passant | g6 | g5 |
| `e4d5` ordinary capture | d5 | d5 |

1. Use `capture_sq()` consistently in [`make_move`](../src/play/move/mod.rs#L38), [`unmake_move`](../src/play/move/mod.rs#L137), and [`move_alleviates_check`](../src/play/move_gen.rs#L10). For en passant, verify that the move lands on the current target and the expected pawn exists before changing the board.
2. Generate only exact diagonal matches. For each candidate, remove the captured pawn on a cloned board, move the capturing pawn, and reject the move if its own king is attacked.
3. Turn the four positions above into regression tests. [The current pawn generation test](../src/play/move_gen.rs#L491) has an empty body. Assert both the move's presence or absence and the total legal move count.
4. Correct the `h5g6` fixture and assertions, then run `cargo test --locked en_passant` and `cargo test --locked perft_startpos_known_depths`.

The starting position produced 4,865,541 nodes at depth 5, 68 fewer than Stockfish. These examples establish individual move generation errors. How much of that deficit they explain remains unverified. Run `python3 tests/compare_perft.py --depth 5` to compare the totals and counts under each opening move.
