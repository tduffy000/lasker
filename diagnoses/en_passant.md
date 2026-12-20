# En passant in Lasker

Lasker already records the square a pawn passes over on a double push and restores it on undo. The main problems are in move generation and king safety. **An en passant capture lands on an empty diagonal square and removes a pawn from a different square.** Both changes matter when deciding whether the moving side's king is safe.

## Verification

All four [regression cases](../tests/perft_cases.txt) now match Stockfish at depth 1.
The [king safety filter](../specs/move-generation/2026-12-king-attack-info.md)
simulates both pawn changes. Starting position totals and the counts under
each root move also match at depths 5 and 6.

## Reproducing the discrepancies before the fix

Each row compares the legal moves from one FEN at depth 1. The counts come from running Lasker and Stockfish on the same positions. The move column identifies the exact difference.

| Case | Stockfish | Lasker | Move in Lasker |
| --- | ---: | ---: | --- |
| 1. Sideways capture | 4 | 5 | Extra `e6d6` |
| 2. Exposed rook attack | 16 | 17 | Extra `f4e3` |
| 3. Capturing a checking pawn | 8 | 7 | Missing `e5d6` |
| 4. Moving along a pin | 7 | 6 | Missing `e5d6` |

Run this at the [baseline](https://github.com/tduffy000/lasker/commit/09b696d3657eb4dc4efbc985f6a6dce956ffcd0a) with Stockfish on your path. Compare the individual moves as well as the totals. Equal counts can hide a missing move and an extra move.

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

[The en passant branch in `generate_pawn_moves`](https://github.com/tduffy000/lasker/blob/09b696d3657eb4dc4efbc985f6a6dce956ffcd0a/src/play/move_gen.rs#L137) accepts a diagonal square one rank north or south of the en passant target. In case 1, the white pawn on e6 attacks d7. The extra southward adjustment matches d6 and produces the sideways move `e6d6`.

The diagonal loop already accounts for pawn color and direction. Require `position.en_passant == Some(diag_sq)`, an empty destination, and an opposing pawn on the capture square. For a white capture the target must be on rank 6. For Black it must be on rank 3.

### 2. En passant exposes a rook attack

In case 2, Black's king on h4 and White's rook on b4 share a rank. The white pawn on e4 and the black pawn on f4 both block the rook.

```text
                         a b c d e f g h
Before                   . R . . P p . k
Remove f4 alone          . R . . P . . k
After f4e3 en passant    . R . . . . . k
```

[`is_square_pinned`](https://github.com/tduffy000/lasker/blob/09b696d3657eb4dc4efbc985f6a6dce956ffcd0a/src/play/board/mod.rs#L248) removes only the moving pawn. The pawn on e4 still shields the king, so the pin test passes. Since Black starts outside check, [the generator](https://github.com/tduffy000/lasker/blob/09b696d3657eb4dc4efbc985f6a6dce956ffcd0a/src/play/move_gen.rs#L158) accepts the move without testing the resulting board.

After the capture, both e4 and f4 are empty. The rook attacks h4, making `f4e3` illegal. **Every en passant candidate needs a king safety check**, even when the moving side starts outside check.

### 3. En passant can resolve check

In case 3, the black pawn on d5 checks the white king on e4. White can escape by playing `e5d6` en passant.

[`move_alleviates_check`](https://github.com/tduffy000/lasker/blob/09b696d3657eb4dc4efbc985f6a6dce956ffcd0a/src/play/move_gen.rs#L10) clones the board and removes an enemy piece only if it occupies the destination. The destination d6 is empty, so the simulated board still has a black pawn on d5 attacking e4. Lasker rejects a legal escape.

The simulation must remove the pawn from d5, move the white pawn from e5 to d6, and then test the white king.

### 4. A pinned pawn can move along the pin

In case 4, the bishop on c7 attacks along the diagonal c7–d6–e5–f4. The white pawn on e5 shields the king on f4. After `e5d6` the pawn still blocks the same diagonal.

[The early return for pinned pawns](https://github.com/tduffy000/lasker/blob/09b696d3657eb4dc4efbc985f6a6dce956ffcd0a/src/play/move_gen.rs#L66) discards the pawn before the generator considers this capture. Let the candidate reach the king safety check. If the early return is removed for all pawn moves, check the resulting board for ordinary pawn moves too.

## Capture square

[`Move::capture_sq()`](../src/play/move/mod.rs#L265) returns the square used
by move simulation, make and undo. For en passant it combines the destination
file with the source rank.

| Capture | Destination | Captured piece |
| --- | --- | --- |
| `e5d6` en passant | d6 | d5 |
| `f4e3` en passant | e3 | e4 |
| `h5g6` en passant | g6 | g5 |
| `e4d5` ordinary capture | d5 | d5 |
