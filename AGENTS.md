# Roko project guidance

## Product and current state
- Build a Rust desktop tool for editable 2D game assets, designed for human and AI collaboration through MCP.
- Initial scope: pixel art and frame animation. Painting, procedural VFX and rigging are later stages.
- Windows is the initial development platform. Keep the core portable.
- This repository has a document core, session gateway, CLI, authenticated IPC, MCP headless/attached server and a minimal desktop pixel editor. Native Codex headless was confirmed by the user; native attached, full IME/tablet and UI performance acceptance remain M3d work.
- Read `docs/phase-0.md` for milestones and current status; `docs/architecture.md` for technical boundaries.
- Read `docs/product-scope.md`, `docs/repository-layout.md` and `docs/roadmap.md` before starting or expanding a feature.
- Communicate with the user in Vietnamese. Use English identifiers in code.

## Implementation boundaries
- Follow package locations and dependency allowlists in `config/architecture.json`.
- Put executables in `apps/`, reusable product modules in `crates/`, and repository tooling in `tools/`.
- Activate planned modules only with a real implementation and tests; update their status and dependencies in the policy file as part of the change.
- UI, MCP and future automation must use the same validated command API.
- Keep document state independent of egui, GPU resources, MCP types and AI providers.
- Use stable entity IDs, document revisions and explicit coordinate/color conventions.
- Start with a small vertical slice; do not build speculative abstractions for every future mode.
- Raster edits must preserve exact pixels. Preview filtering must not change document pixels.
- Define atomic batches and undo grouping before exposing multi-step mutations to AI.
- Detect stale writes when AI and a human edit the same document.
- Keep image payloads out of large JSON arrays. Define bounded binary/image transfers.
- Use a single authoritative document owner. The MCP bridge must reach the same state as the editor.
- Product adapters depend on roko-session. Use its Request/Action and versioned results; do not call core/render/io directly from CLI/UI/MCP.
- Poll jobs on the owner to receive results and publish staged files. A completed worker alone does not commit; cancellation acknowledged before owner commit must prevent publication.
- Session request IDs are nonzero and strictly increasing in one namespace. Retries preserve the exact envelope; expired requests must never execute again. Future multi-source adapters must coordinate allocation.
- Long work must not block UI input. Separate jobs from document commits.
- Keep protocol stdout clean for MCP stdio; diagnostics go to stderr.
- MCP file operations stay within the configured root and format restrictions. Replay admitted requests before state-dependent filesystem authorization; never bypass session replay or re-execute expired requests.
- Do not add arbitrary shell/code execution as a default editing tool.

## Working method
- For native GUI automation and desktop UI verification, prefer the `cua-driver` skill and its CLI or MCP tools. Read the `cua-driver` skill before operating the GUI. If it is unavailable, blocked, or cannot perform the required interaction, explain the limitation and ask the user for permission to switch to `computer-use`; do not ask the user to perform the GUI steps manually as the fallback. After approval, use the `computer-use` skill to complete the task autonomously. Do not switch tools silently or request approval again when the user has already authorized the switch for the current workflow. Request manual assistance only when the user chooses it or the step requires human participation, such as authentication or a system permission prompt.
- Do not write comments in handwritten code, including Rust doc comments, inline/block comments and PowerShell comments. Put explanations and API contracts in Markdown documentation. Compiler attributes and generated files such as Cargo.lock are not comments written by the agent.
- Use explicit names and small modules to keep code understandable without comments. Do not compress code to evade file-size checks.
- Before implementing a feature, identify its owning module, public contract, failure behavior and milestone acceptance criteria in the relevant docs.
- Do not route document mutations around the shared command/session path or duplicate business rules in UI/MCP/CLI adapters.
- Do not return fabricated success, use placeholder implementations, disable checks, swallow errors or replace real integrations with mocks to mark a feature complete.
- Keep demo assets and fixture generators separate from production workflows. A demo does not complete an editor, engine integration or MCP milestone.
- Record changes to module boundaries, file formats, limits or storage strategy in `docs/decisions/` and update the architecture policy. Routine work within established contracts can proceed directly.
- Preserve milestone scope and acceptance criteria; report outstanding work instead of silently removing requirements.
- Inspect existing files and actual dependency APIs before changing code.
- Read the relevant project skill for core editing, MCP integration or graphics verification.
- Record material architecture decisions in `docs/architecture.md`; keep implementation status in `docs/phase-0.md` accurate.
- Prefer official crate documentation and minimal dependencies. Verify compatible versions before pinning.
- Once Rust builds successfully, pin its tested version in `rust-toolchain.toml` and commit the application `Cargo.lock`.
- Do not invent test results or claim visual verification from compilation alone.
- Never treat a mock MCP response as proof of a live client connection.
- Keep reviewable changes scoped to the current milestone.
- Do not introduce delegated agents merely because role names appear in project documentation.

## Context efficiency
- Serena is mandatory for Rust symbol discovery, symbol bodies, references and symbol-scoped edits. At the start of every coding session, read Serena's initial instructions, activate this repository if needed and check onboarding before inspecting or changing Rust code. Use get_symbols_overview, find_symbol and find_referencing_symbols for the corresponding operations. Do not substitute whole-file reads or shell searches merely for convenience. Use scoped rg for text/configuration or searches Serena does not support. If Serena is unavailable or fails, report the specific blocker before using a scoped fallback. Keep memories concise and verify them against current source and Markdown contracts. Serena does not replace the required project checks or Roko's document-editing MCP.
- Search with scoped `rg -n` or `rg -l`, then read the relevant ranges; avoid dumping entire directories or repeatedly reading unchanged documents already available in this conversation.
- Prefer `./scripts/check-summary.ps1` for the full baseline with bounded console output and complete local logs. Inspect those logs when a failure needs more context.
- RTK is mandatory for supported read-only Git summaries and focused Cargo checks. At session start, verify `.local/tools/rtk/rtk.exe` is available; inspect its help when command support is unclear. Run supported commands through RTK rather than invoking Git/Cargo directly for convenience. Raw commands are allowed for exact diffs, missing diagnostics, unsupported operations and the required full baseline scripts. If RTK is unavailable or fails, report the specific blocker before using raw output. Never filter MCP stdio through RTK.
- Before finishing a coding task, verify that the applicable Serena and RTK rules were followed. Briefly report actual tool usage and any fallback or inapplicable scope in the final response. Do not make unrelated tool calls merely to claim usage.
- Load only relevant skills and decision records after the required contracts. See `docs/context-efficiency.md` for local tooling, MCP batching and handoffs; mandatory verification remains unchanged.

## Verification
- The baseline includes `roko-check`: Rust comments, package locations, dependency boundaries and source-size limits. PowerShell scripts are checked with the native parser in `scripts/check.ps1`.
- Source files are limited to 350 lines; integration test files to 600, as configured in the policy. Split by responsibility before reaching the limit. New exceptions require a documented architectural reason and a reviewable policy change.
- Run `./scripts/doctor.ps1` to inspect the Windows environment.
- Run `./scripts/check.ps1` for the workspace baseline on Windows (uses the default Cargo path if PATH is stale).
- Before a Cargo workspace exists, Cargo checks are unavailable; report that explicitly.
- After a workspace exists, use `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` as the baseline.
- Add meaningful tests for pixel results, coordinate conversion, history, failed batches, persistence and stale revisions when those features are implemented.
- Inspect rendered artifacts for canvas/compositing changes, including transparency and integer zoom.
- Verify MCP changes over the real transport against a launched server; check failure behavior as well as success.
- UI changes need a runnable application check where desktop access is available. Report unavailable checks.
- Update completion status only from evidence produced by the current implementation.
