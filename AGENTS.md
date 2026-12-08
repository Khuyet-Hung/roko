# Roko project guidance

## Product and current state
- Build a Rust desktop tool for editable 2D game assets, designed for human and AI collaboration through MCP.
- Initial scope: pixel art and frame animation. Painting, procedural VFX and rigging are later stages.
- Windows is the initial development platform. Keep the core portable.
- This repository has a headless document core and CLI demo; desktop UI and MCP are not implemented yet.
- Read `docs/phase-0.md` for milestones and current status; `docs/architecture.md` for technical boundaries.
- Communicate with the user in Vietnamese. Use English identifiers in code.

## Implementation boundaries
- UI, MCP and future automation must use the same validated command API.
- Keep document state independent of egui, GPU resources, MCP types and AI providers.
- Use stable entity IDs, document revisions and explicit coordinate/color conventions.
- Start with a small vertical slice; do not build speculative abstractions for every future mode.
- Raster edits must preserve exact pixels. Preview filtering must not change document pixels.
- Define atomic batches and undo grouping before exposing multi-step mutations to AI.
- Detect stale writes when AI and a human edit the same document.
- Keep image payloads out of large JSON arrays. Define bounded binary/image transfers.
- Use a single authoritative document owner. The MCP bridge must reach the same state as the editor.
- Long work must not block UI input. Separate jobs from document commits.
- Keep protocol stdout clean for MCP stdio; diagnostics go to stderr.
- Do not add arbitrary shell/code execution as a default editing tool.

## Working method
- Inspect existing files and actual dependency APIs before changing code.
- Read the relevant project skill for core editing, MCP integration or graphics verification.
- Record material architecture decisions in `docs/architecture.md`; keep implementation status in `docs/phase-0.md` accurate.
- Prefer official crate documentation and minimal dependencies. Verify compatible versions before pinning.
- Once Rust builds successfully, pin its tested version in `rust-toolchain.toml` and commit the application `Cargo.lock`.
- Do not invent test results or claim visual verification from compilation alone.
- Never treat a mock MCP response as proof of a live client connection.
- Keep reviewable changes scoped to the current milestone.
- Do not introduce delegated agents merely because role names appear in project documentation.

## Verification
- Run `./scripts/doctor.ps1` to inspect the Windows environment.
- Run `./scripts/check.ps1` for the workspace baseline on Windows (uses the default Cargo path if PATH is stale).
- Before a Cargo workspace exists, Cargo checks are unavailable; report that explicitly.
- After a workspace exists, use `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` as the baseline.
- Add meaningful tests for pixel results, coordinate conversion, history, failed batches, persistence and stale revisions when those features are implemented.
- Inspect rendered artifacts for canvas/compositing changes, including transparency and integer zoom.
- Verify MCP changes over the real transport against a launched server; check failure behavior as well as success.
- UI changes need a runnable application check where desktop access is available. Report unavailable checks.
- Update completion status only from evidence produced by the current implementation.
