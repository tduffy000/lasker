# Lasker design specs

Browse by domain or filter filenames by month. Use `specs/<domain>/YYYY-MM-<topic>.md` and keep the original draft month when revising a spec.

| Domain | Month | Spec | Status |
| --- | --- | --- | --- |
| [Game state](game-state/) | 2026-12 | [Move history and undo](game-state/2026-12-move-history.md) | Implemented |
| [Move generation](move-generation/) | 2026-12 | [King safety during move generation](move-generation/2026-12-king-attack-info.md) | Implemented |

## Find a spec

```sh
rg --files specs/game-state
rg --files specs -g '2026-12-*.md'
rg -n 'UndoState' specs
```

## Writing a spec

Under the title, include the spec status and a link to the commit at the tip of `main` when the draft was written. Run `git rev-parse --verify refs/heads/main` even when working on a feature branch. Use the short SHA as the label and the full SHA in the commit URL. See [Move history and undo](game-state/2026-12-move-history.md) for an example.

Keep the original baseline when revising a draft. If you repeat an experiment on a newer commit, cite that revision alongside the new results.

Keep one file per decision. Start with the problem and a concrete example. For a reproducible failure, include the steps, expected behavior and observed result. Follow with the proposed API and a caller example. Then describe the state changes, alternatives, tests and open questions. A small decision may only need a few paragraphs.

Edit a **Draft** in place as we discuss it. Mark it **Accepted** when we agree on the design and **Implemented** when the checks pass. If we revisit an implemented design, link the replacement spec here and in the original file.

Use [TODO.md](../TODO.md) for work items and [diagnoses/](../diagnoses/) for reproducible bugs.

## References

Always end each spec with a `## References` section. Link the concrete artifacts cited or discussed while developing the design, including relevant code, tests, diagnoses, commits, pull requests, papers or documentation. Add a short note explaining what each link contributes. Prefer a pinned revision when the exact implementation matters. Keep this list current as the draft evolves.
