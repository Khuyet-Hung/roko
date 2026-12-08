---
name: roko-graphics-verification
description: Verify Roko canvas rendering, coordinate mapping, compositing, animation or exported image artifacts after graphics-related changes. Use for visual and pixel correctness, not unrelated code changes.
---

# Roko graphics verification

Choose small fixtures that isolate the changed behavior. See `docs/environment.md` for initial fixture ideas and `docs/architecture.md` for coordinate/color contracts.

Compare exported pixel data with independently specified expected results. Include edge coordinates and semi-transparent overlap when relevant. Inspect visible output over a transparency checkerboard; a successful encode or matching dimensions does not establish image correctness.

For canvas/input changes, check screen-to-document coordinates at changed zoom/pan/DPI settings. Integer pixel zoom should stay crisp. For animation, inspect contact sheets and playback timing; a contact sheet alone cannot prove timing.

Keep renderer-specific tolerances separate from exact core raster expectations. Capture the document revision, renderer/settings and fixture that produced evidence. Never replace a golden image solely to make a failing test pass; establish why the intended output changed.

For UI changes launch and exercise the affected interaction when desktop access is available. Record build, data tests, rendered inspection and live UI checks separately so an unavailable check is visible.
