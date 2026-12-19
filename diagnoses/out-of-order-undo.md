# Out-of-order undo

Reproduced at `5a1e9cc` by deliberately asking [`unmake_move`](../src/play/move/mod.rs#L120) to undo `g1f3` after `g1f3 d7d5`. Board reversal uses the supplied move while metadata comes from the newest history entries.

The [accepted decision](../specs/game-state/2026-12-move-history.md#caller-contract) leaves move order to the caller. This example documents an invalid call sequence. It establishes no cause for the current perft discrepancies.

## Reproduce an out-of-order undo

From the repository root, run this in a shell with Cargo installed. It copies the current sources into a temporary directory and appends a single test there. The original checkout stays untouched.

```sh
(
  set -e
  work=$(mktemp -d)
  cp -R Cargo.toml Cargo.lock src "$work/"
  cd "$work"
  cat >> src/play/move/mod.rs <<'EOF'

#[test]
fn undo_out_of_order() {
    let mut state = GameState::default();
    let first = Move::new(Square::G1, Square::F3, None, None, false, false, false);
    let second = Move::new(Square::D7, Square::D5, None, None, false, true, false);
    make_move(first, &mut state).unwrap();
    make_move(second, &mut state).unwrap();

    let before = state.clone();
    let result = unmake_move(first, &mut state);
    assert_eq!(state, before, "out-of-order undo returned {result:?}");
    assert!(result.is_err());
}
EOF
  cargo test --locked undo_out_of_order
)
```

After `1. Nf3 d5`, the latest move is `d7d5`. The test asks to undo `g1f3` instead. The test below deliberately asserts the stricter behavior considered in the original draft. Its failure demonstrates what happens when the caller violates the accepted contract.

| Field | Before the request | Observed after `Ok(())` |
| --- | --- | --- |
| White knight | f3 | g1 |
| Black pawn | d5 | d5 |
| Side to move | White | Black |
| Halfmove clock | 0 | 1 |
| En passant target | d6 | None |
| Entries in each history | 2 | 1 |

At the baseline revision, the first assertion fails with `out-of-order undo returned Ok(())`. For a control, run `cargo test --locked test_make_unmake_pawn_push_after_knight_move` in the original checkout. It plays the same two moves and correctly undoes `d7d5` first.
