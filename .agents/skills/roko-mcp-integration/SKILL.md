---
name: roko-mcp-integration
description: Implement or verify Roko MCP tools, resources, image previews, transport and editor-session bridging. Use when connecting AI clients to the editor or changing its automation contract.
---

# Roko MCP integration

Read `docs/architecture.md` and inspect the installed rmcp version/API. Distinguish this application's MCP server from any future embedded AI client.

Map tools to existing validated core commands. For mutations specify document ID, expected revision and request identity. Return current revision, affected entity IDs and actionable structured failures. Do not expose tools for unimplemented features.

Route calls to the authoritative session; a separate process must not silently maintain a divergent document copy. Preserve stdio for protocol traffic and route logs to stderr.

Provide bounded structured context plus visual preview. Preview output identifies document revision and rendering parameters. Large image data should use supported image/binary transfer rather than per-pixel JSON. Confirm the chosen client can actually consume it.

For editing workflows, group related writes into an atomic batch within the reported limits and use solid encoding for uniform rectangles. Base64 is a binary representation, not a token compression strategy. Request previews at meaningful verification points rather than after every command; retain exact pixel verification where required.

In attached mode, use the snapshot cursor and bounded changes for incremental metadata reads. On RESYNC_REQUIRED, read a fresh snapshot. Change feeds do not commit jobs or replace revision validation. Keep explicit job polling for commits and images, and avoid tight repeated polling while work is still running.

Verify discovery and calls through a launched server over the real transport. Exercise create, edit, preview, undo and export, stale revision, retry deduplication and malformed/oversized input as applicable. A mocked handler test does not establish client interoperability. Report the exact client/transport used and any pending live checks.
