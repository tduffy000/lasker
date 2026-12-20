# Missing promotion choices

Reproduced on [`09b696d`](https://github.com/tduffy000/lasker/commit/09b696d3657eb4dc4efbc985f6a6dce956ffcd0a) with Stockfish 18.

```sh
python3 tests/compare_perft.py --fen '4k3/P7/8/8/8/8/8/4K3 w - - 0 1' --depth 1
```

White has five king moves. The pawn on a7 can reach a8 in four ways.

| Engine | Moves from a7 | Total moves |
| --- | --- | ---: |
| Stockfish | `a7a8q`, `a7a8r`, `a7a8b`, `a7a8n` | 9 |
| Lasker | `a7a8q` | 6 |

[`generate_pawn_moves`](https://github.com/tduffy000/lasker/blob/09b696d3657eb4dc4efbc985f6a6dce956ffcd0a/src/play/move_gen.rs#L59) chooses a queen before
considering destinations. Both forward pushes and diagonal captures use that
single piece. The [quiet promotion test](https://github.com/tduffy000/lasker/blob/09b696d3657eb4dc4efbc985f6a6dce956ffcd0a/src/play/move_gen.rs#L449)
checks the exact move names.

## Separate bug when capturing a checking rook

```sh
python3 tests/compare_perft.py --fen 'r6k/1P6/8/8/8/8/8/K7 w - - 0 1' --depth 1
```

The rook on a8 checks the white king on a1. Both engines find two king moves.
Stockfish also finds four promotions from b7 to a8. Lasker emits `b7a8q`
and an illegal `b7a8` that leaves a pawn on the last rank.

[`Position::legal_moves`](https://github.com/tduffy000/lasker/blob/09b696d3657eb4dc4efbc985f6a6dce956ffcd0a/src/play/position/mod.rs#L85) runs a second
pass for [pawn captures of checking pieces](https://github.com/tduffy000/lasker/blob/09b696d3657eb4dc4efbc985f6a6dce956ffcd0a/src/play/move_gen.rs#L20).
That pass constructs a capture without a promotion. It counts as a distinct
move even when the pawn generator has already produced all four promotions.

The [shared legality filter](../specs/move-generation/2026-12-king-attack-info.md)
removed this second pass. That left only the queen promotion and two king moves.

## Resolution

[`push_pawn_move`](../src/play/move_gen.rs#L10) now generates all four choices
for both pushes and captures. Both reproductions match Stockfish at depth 1,
with nine moves in the first position and six in the second. The
[make/unmake cases](../tests/make_unmake_cases.txt) require all eight promotion
moves for each color, four quiet and four capturing a rook.
