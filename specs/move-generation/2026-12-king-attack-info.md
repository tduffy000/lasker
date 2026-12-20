# King safety during move generation

**Implemented** · Baseline on `main` [`09b696d`](https://github.com/tduffy000/lasker/commit/09b696d3657eb4dc4efbc985f6a6dce956ffcd0a)

## Problem

After `1. d4 e5 2. c3 Bb4`, the pawn on c3 shields the king on e1.
The old generator skipped the pawn entirely. That lost a legal reply.

```text
4  · ♝ · · ·      c3c4   exposes the king
3  · · ♙ · ·      c3b4   captures the bishop
2  · · · · ·
1  · · · · ♔
   a b c d e
```

## Decision

Compute one `KingAttackInfo` for the side to move in each call to
[`Position::legal_moves`](../../src/play/position/mod.rs#L75). Generate candidates
and filter them in place. Discard the information when the call returns.
This keeps make, undo and leaf nodes free of work to maintain a cache.

Scanning outwards from the king identifies checking pieces, the squares
where a move can block or capture a checker, and friendly pieces pinned by
sliders. Check knight attacks separately.

| Candidate | How the filter decides |
| --- | --- |
| Castling | The generator checks the rights, rook, path and attacked transit and destination squares. Reject if already in check. |
| King move, pinned piece or en passant | Play the piece changes on a board copy and test the king. En passant removes the pawn beside the source. |
| Other move, no check | Accept. |
| Other move, single check | Require a block or capture on the attack line. |
| Other move, double check | Reject. |

Caching this information in the position would let search reuse it, but
would also require updating or restoring it when the position changes.
Revisit caching if repeated use in search warrants it.

## Checks

Run `cargo test --locked --lib play::position` for pin and check cases and
`python3 tests/compare_perft.py --depth 5` for the opening tree. The
[comparison cases](../../tests/perft_cases.txt) include the pinned pawn and
the four [en passant regressions](../../diagnoses/en_passant.md).

## References

- [Leela's legality filter](https://github.com/LeelaChessZero/lc0/blob/master/src/chess/board.cc#L834-L908) computes king attack information once per generated list.
- [Stockfish 18's state](https://github.com/official-stockfish/Stockfish/blob/sf_18/src/position.h#L38-L59) illustrates the alternative of keeping information for each position.
- [Lasker's implementation](../../src/play/position/king_attack_info.rs) contains the scan, legality checks and bitboard tests.
