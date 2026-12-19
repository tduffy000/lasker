# Move history and undo

**Implemented** · Baseline on `main` [`5a1e9cc`](https://github.com/tduffy000/lasker/commit/5a1e9ccce84925fc811815bb3a86f18b75bd3cac)

## Problem

[Perft](../../src/perft/mod.rs) must restore the parent position before exploring the next reply. At the baseline, [`Position`](../../src/play/position/mod.rs) kept two histories for en passant and castling rights, while [`GameState`](../../src/play/mod.rs) kept a third for the halfmove clock. All three had to stay in sync. Repetition detection will also need earlier position keys.

| Operation | Halfmove clock | En passant | Active moves, oldest first |
| --- | ---: | --- | --- |
| Start | 0 | — | empty |
| Make g1f3 | 1 | — | g1f3 |
| Make d7d5 | 0 | d6 | g1f3, d7d5 |
| Undo d7d5 | 1 | — | g1f3 |
| Make g8f6 | 2 | — | g1f3, g8f6 |

Both Black replies occupy the same search depth. If the second reply inherits d6 or starts with a clock of zero, undo leaked state between branches.

## Decision

**Keep one private, preallocated `history: Vec<UndoState>` on `GameState`.** Each successful move saves one record. The vector replaces the three history vectors, and its length replaces the unused `history_ply` field.

**Direct indexing is worth the small measured cost.** At 255 plies, the [four-way benchmark](../../explainers/undo-history.html#timing) measured a median of 5.67 ns per save and restore for the reserved vector versus 5.01 ns for caller-owned records. We consider the 0.66 ns difference negligible for this decision. The benchmark isolates storage and recursion. Full search performance remains unmeasured.

For example, after `1. Nf3 Nf6 2. Ng1 Ng8`, the starting position is four plies back. With at least four saved records, `history[history.len() - 4].position_key` retrieves its key directly. With one local record per recursive call, the current call would need links to older frames or a separate collection of keys. A repetition scan still has to compare candidate keys in either design.

## Caller contract

Keep both signatures unchanged.

```rust
pub fn make_move(mv: Move, state: &mut GameState) -> Result<(), MoveError>;
pub fn unmake_move(mv: Move, state: &mut GameState) -> Result<(), MoveError>;
```

A recursive caller continues to use the same move on both sides of the child search.

```rust
make_move(mv, state)?;
let nodes = perft_count(state, depth - 1);
unmake_move(mv, state)?;
```

The caller must undo the most recent successful move first. This internal API trusts that ordering. The record omits the move and the engine performs no move identity check. The [out-of-order example](../../diagnoses/out-of-order-undo.md) documents what can happen if the caller breaks that contract.

## State changes

```rust
struct UndoState {
    en_passant: Option<Square>,
    castling_permissions: CastlingRights,
    fifty_move_counter: u8,
    position_key: u64,
}
```

1. Capture the four parent values before changing them. Append one record for each successful make.
2. Before undoing, check that a record exists. Reverse the piece changes using `Move`, flip the side, decrement the ply and restore the saved values. Pop the record only on success.
3. Reuse the freed slot for the next sibling. Restore the saved key verbatim. [Incremental key updates](../../TODO.md#phase-5--incremental-zobrist-hashing) remain separate work.

This decision covers history storage. Where to group the live fields remains open.

## Capacity

Reserve space for **255 additional records** on each search worker after cloning the state and before searching. With 100 earlier records, the target capacity is at least 355. A clone can lose spare capacity, which matters because [`run_perft`](../../src/perft/mod.rs) clones the state for each root move.

The reservation is a starting budget. The vector can grow if needed. Search depth limits and the policy for discarding old game history remain separate decisions.

## Alternatives

| Layout | Median per save and restore at 255 plies | Access to earlier keys |
| --- | ---: | --- |
| Caller-owned records | 5.01 ns | Link records or keep a separate key collection |
| **Preallocated vector** | **5.67 ns** | Index the active records directly |
| Fixed array | 6.34 ns | Direct indexing with a fixed capacity and an overflow policy |
| Ring buffer | 6.84 ns | Translate logical offsets to wrapped indices and protect records still needed |

Revisit fixed storage if profiling shows a material cost from growth or if workers need a hard memory bound. Keeping the vector private lets us change the storage without changing the move API.

## Acceptance checks

- Keep the [move tests](../../src/play/move/mod.rs) green, including full equality after each undo in the eight-ply castling sequence.
- Exercise both replies above and unwind to the original state. Seed a nonzero position key and verify exact restoration.
- Verify one record per successful move, no record for a failed make and no mutation on empty-history undo.
- Start with existing game history, clone a worker and check that it has at least 255 free slots after reservation. Exercise growth past the reservation and verify earlier records survive.
- Run `cargo test --locked` and `python3 tests/compare_perft.py` before and after implementation. Compare failing test names and per-move counts because the baseline has known discrepancies.

## Verification

All 24 move tests passed, including [the two replies and key restoration](../../src/play/move/mod.rs#L565) and [worker reservation and growth](../../src/play/move/mod.rs#L632). The growth test starts with one slot so it can force reallocation within the current `u8` ply range.

The full Rust suite went from 82 to 85 passing tests with the same seven failures. All ten perft cases retained identical totals and root move counts. Four still differ from Stockfish.

## References

- [Visual guide](../../explainers/undo-history.html) compares key access, timing and storage limits for all four layouts.
- [Undo benchmark](../../examples/undo_history.rs) measures storage and recursion in isolation. The [original three-way measurements](../../explainers/undo-history-timing.md) document the first experiment.
- Lasker [`5a1e9cc`](https://github.com/tduffy000/lasker/commit/5a1e9ccce84925fc811815bb3a86f18b75bd3cac) was the tip of `main` when the out-of-order undo was reproduced.
- [Lasker move implementation](../../src/play/move/mod.rs#L120) and [the sibling-branch test](../../src/play/move/mod.rs#L565) show the current undo order and the valid sequence. [Reproduction notes](../../diagnoses/out-of-order-undo.md) record the failure.
- [Lasker perft](../../src/perft/mod.rs) shows where callers reuse a mutable position across sibling branches.
- Stockfish 17.1's [search function](https://github.com/official-stockfish/Stockfish/blob/sf_17.1/src/search.cpp#L574) allocates a local state record. [Move handling](https://github.com/official-stockfish/Stockfish/blob/sf_17.1/src/position.cpp#L639) links it to the prior position for history access.
- [Stockfish PR #7307](https://github.com/official-stockfish/Stockfish/pull/7307) and [commit 436a73c](https://github.com/official-stockfish/Stockfish/commit/436a73c9f1715f101d547312ed927f8165016561) document the move from caller-allocated state records to a ring inside each position.
- [Stockfish history bounds](https://github.com/official-stockfish/Stockfish/blob/master/src/types.h#L103-L105) show how its search depth and repetition lookback inform capacity.
- [Rust `Vec` guarantees](https://doc.rust-lang.org/std/vec/struct.Vec.html#guarantees) explain when pushing a record can trigger a reallocation.
- [Linux `io_uring(7)`](https://man7.org/linux/man-pages/man7/io_uring.7.html) describes the shared submission and completion rings we discussed. Lasker's worker would reuse slots while unwinding its own search path.
