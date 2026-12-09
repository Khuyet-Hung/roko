---
name: roko-core-editing
description: Implement or change Roko document data, pixel operations, command validation, undo/redo or project persistence. Use for core behavior rather than UI-only layout edits.
---

# Roko core editing

Read `AGENTS.md` and the relevant contracts in `docs/architecture.md` from the repository root.

Trace the affected document state and its command entry point before editing. UI and MCP must exercise that same entry point. Keep GPU objects and transport types out of persisted document data.

For a new mutation, define its target IDs, pixel/region convention, validation, expected revision, history delta and batch behavior. Validation failure leaves document state and history unchanged. Undo/redo restores content but advances the current revision.

Use pixel fixtures with independent expected results: canvas edges, clipping, alpha, empty selections or invalid references as relevant. Check multi-command atomic failure and recovery when changing batches/history. Test save/load against actual content, not only successful parsing.

Run the narrow relevant tests, then the repository baseline when executable. Record unavailable checks explicitly. Update architecture contracts only when actual behavior or a deliberate design decision changes.

Use `scripts/check-summary.ps1` for bounded baseline output with complete logs. For a failure, inspect the referenced logs around the first relevant diagnostic before rerunning checks. Keep exact pixel assertions and failed-batch tests intact when reducing output.
