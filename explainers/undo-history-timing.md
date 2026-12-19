# How much does undo storage cost?

The original experiment for the [move history decision](../specs/game-state/2026-12-move-history.md) compared three ways to keep the old en passant target, castling rights, halfmove clock and key. The [benchmark](../examples/undo_history.rs) walks one synthetic line to depths 6, 64 and 255, then restores records in reverse order. It checks the restored values outside the timer. This isolates storage and recursion from board changes, move generation, hashing and repetition detection.

Run from the repository root.

```sh
cargo run --locked --release --example undo_history
```

For stack stress, add `-- --stack`. This deliberately runs small stacks in child processes. Some children will abort with stack overflow.

## A 255-ply path

Measured on Apple Silicon macOS with Rust 1.93.0 in release mode, using Lasker [5a1e9cc](https://github.com/tduffy000/lasker/commit/5a1e9ccce84925fc811815bb3a86f18b75bd3cac) types. Each of five timing runs used 30 warmup rounds and 501 samples per case, rotating the order. The table reports the median of the five medians, the highest of the five 99th percentiles and the slowest observation. All times below are nanoseconds.

| History | Median per save + restore | Median whole path | Highest whole-path p99 | Slowest whole path |
| --- | ---: | ---: | ---: | ---: |
| Caller-owned | 5.01 | 1,250 | 1,750 | 1,875 |
| Reserved Vec | 5.67 | 1,458 | 2,000 | 8,458 |
| Fixed ring | 6.79 | 1,709 | 2,416 | 7,083 |

The first column averages 32 paths per sample at depth 255. The last three columns time individual descents and unwinds in a separate pass. A whole path includes 255 saves and 255 restores. These wall-clock maxima include any scheduling delays and cannot establish an upper bound. The largest Vec outlier happened with spare capacity reserved in advance. The harness checks that capacity stayed at 256.

## What happens at capacity?

Start with one protected record from before the root. Make 255 moves. Both containers now hold 256 records. The ring starts at index 253 so even a short path crosses slot zero. Unmaking the last move frees one slot for a sibling in either container.

The separate boundary test prepares 64 independent containers before each timed batch and performs one push attempt per container. Filling the last slot took a median 1.31 ns for Vec and 1.95 ns for the ring while wrapping. A further push into a full Vec averaged 107.42 ns at the median. The full ring rejected the push in 1.30 ns. Rejection does less work and cannot advance the search.

The extra push tests storage independently of the search depth limit. A 255-ply search can encounter the same situation with two protected records before the root. If a worker needs to keep 100 earlier records throughout the search, it needs space for 355 undo records. That example assumes the live position is stored separately. A Vec can reserve that space once on the worker. A ring needs a rule for when it can overwrite old entries.

## How much stack does the caller need?

An undo record occupied 16 bytes. Keeping 255 records amounts to 4,080 bytes of payload. A single [MoveList](../src/play/move/mod.rs#L320) occupied 2,044 bytes, and [perft](../src/perft/mod.rs#L34) keeps its move iterator across a recursive call. A list per ply adds 521,220 bytes before other locals and call overhead.

| Extra storage kept alive per frame | Requested thread stacks | Outcome for all three designs |
| --- | --- | --- |
| None | 16, 32, 64 KiB | Completed |
| 2,044 bytes | 512 KiB | Overflowed |
| 2,044 bytes | 544, 640 KiB | Completed |

The probe holds a byte buffer sized to one MoveList, avoiding constructor temporaries. The optimized arm64 assembly reserved 2,144 bytes per frame for those probes. The OS may round stack requests up. Real search frames can also contain other locals, so these results cannot certify a safe worker stack size for Lasker.

The current [ply counter](../src/play/mod.rs#L32) fits 255 from a starting value of zero. The benchmark uses that as a test limit. Enforcing a search limit and deciding how many pre-root records to retain are separate engine decisions.
