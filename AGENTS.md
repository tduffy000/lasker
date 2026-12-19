# Working on Lasker

## Goals
- primarily to learn. so prefer explanations and walkthroughts (that's what the [explainers](explainers/) directory is for). don't just go off an implementation something. verify that we _both_ understand a thing first before we write any line of code (always together).
- motivate suggestions and examples with concrete artifacts (e.g. papers, wikis, blog posts, videos, other chess engines, etc.)

## Design specs

- Check [the spec index](specs/README.md) for an existing decision before starting a new draft.
- Keep one decision per file under `specs/<domain>/YYYY-MM-<topic>.md`. Use lowercase, hyphenated names for the domain and topic. For example, see [move history and undo](specs/game-state/2026-12-move-history.md). Skip sequential IDs.
- Pin the `main` baseline under each spec title. Resolve it with `git rev-parse --verify refs/heads/main` and link the short SHA to the full commit URL. Preserve that baseline across edits.
- Edit drafts in place and keep the original draft month in the filename.
- Update the index when adding, moving or changing the status of a spec. Keep the status in the document and index in sync. Use **Draft** during discussion, **Accepted** once the design is agreed on and **Implemented** once the checks pass.
- When replacing an implemented decision, link the new spec from the original and the index. Check relative links after moving files.


- record reproducible bugs in [diagnoses/](diagnoses/).