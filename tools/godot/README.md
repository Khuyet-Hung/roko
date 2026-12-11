# Godot SpriteFrames importer

Owner: Roko engine-integration tooling. Copy `addons/roko_importer` into the Godot project's `addons` folder and enable **Roko SpriteFrames** in Project Settings → Plugins. The verification project and generators in `tests/` are separate from the addon; do not install the test plugin in a game.

The tested target is Godot 4.7.2, matching the existing game project's `config/features` 4.7. GDScript works in the .NET editor too; this addon does not compile or depend on C#. Engine binaries and generated projects remain outside Git. Roko Rust packages, dependencies, `.roko` v4 and neutral spritesheet v1 stay unchanged.

## Import an animation

1. In Roko, Save the project, then Export sheet into a **new** `.spritesheet` folder. Exports use the shared session and owner job publication.
2. With the Godot editor closed, copy `sheet.png` and `sheet.json` into a folder under the game's `res://assets/`. Rename only the copied JSON to `sheet.rokosheet`. Keep it next to `sheet.png`.
3. Open Godot. The addon imports `.rokosheet` as native `SpriteFrames`, embedding an exact RGBA8 atlas. Assign that resource to `AnimatedSprite2D.sprite_frames` and set **Texture → Filter = Nearest** on the node or project.
4. Play `all_frames`, or `tag_<id>` for a tagged range. Tag display names are in resource metadata `roko_tags`; IDs and animation names remain stable when a tag is renamed. FPS is 1000 with relative durations equal to integer milliseconds, so the full 1–60000 ms range remains exact at speed_scale 1. Godot clamps relative durations below 0.01; using FPS=1 would turn 1 ms into 10 ms. The 1000 timebase is not a rendering FPS promise.

Loop defaults on and can be changed in the resource's Import dock under `animation/loop`. This is a Godot setting; Roko tags do not store loop mode. Metadata also retains `roko_source` and `roko_frames` with decimal-string IDs/revision.

## Update without changing scene references

Export an updated bundle to a new staging folder. Close Godot, replace both `sheet.png` and `sheet.rokosheet` in the existing asset folder, then reopen, select the `.rokosheet` resource and click **Reimport** in the Import dock. Keep that resource path and its Godot-generated `.import` file. Explicit reimport also handles file copies that preserve timestamps. Scenes continue using that resource path; pixel, timing and tag edits update on import. Manual PNG-only edits do not trigger this embedded atlas pipeline; copy the manifest too. Two independent copies are not an atomic asset update while an editor is scanning, so do not sync half a bundle into an active scan.

The importer handles only `.rokosheet`, leaving other JSON importers alone. It rejects unknown schema/version, malformed/oversized metadata, invalid grid/IDs/durations/tags, path substitutions and corrupt/mismatched PNG before saving. It cannot execute code from metadata or follow an arbitrary image path. Bounds match Roko: 64 frames/tags, 8192 px sheet edge, 64 MiB decoded RGBA and 64 KiB JSON; encoded PNG is capped at 128 MiB.

## Repeat the real integration check

Build `roko-mcp-server`, then run with Python 3.13+ and a Godot executable:

```powershell
python tools/godot/tests/run.py --godot <godot-console.exe> --dotnet <optional-dotnet-directory> --server <roko-mcp-server.exe> --output .local/godot-check-new
```

Omit `--dotnet` for a standard Godot build. The output directory must be new. The harness creates assets through a launched Roko MCP stdio process, polls real jobs, imports v1, edits/export v2, reimports the same resource path and checks 1536 texture pixels plus order/timing/tag/failure paths in the actual Godot editor context. Expected raw RGBA is decoded from Roko PNG previews by an independent Python decoder. Test failure must be reported even if Godot exits zero after a GDScript error.

For rendered playback, run the generated project normally. It records 12 `frame_changed` transitions, ignores three warm-up intervals, saves `runtime-report.json` and `runtime-capture.png`, then pauses on source frame 4. Add `-- --auto-exit` for a bounded runtime check. The 50 ms clock tolerance is for software scheduling, not a promise about input-to-photon timing. Inspect the screenshot over the checkerboard at integer zoom; headless data checks alone do not prove rendered playback.

On the verified Windows Intel UHD driver 30.0.100.9864, native OpenGL could render the viewport but present a black desktop window. `--rendering-driver opengl3_angle` uses ANGLE/Direct3D11 within Compatibility mode and produced the correct native window. This is a per-launch verification option; the addon does not change a game's renderer configuration.

After rendering, `python tools/godot/tests/verify_render.py <generated-project>` compares 131072 actual render pixels against the independently decoded source frame blended over the checkerboard, with a one-byte GPU tolerance. It also checks the recorded timing result. `scripts/package-godot.ps1` creates an addon-only ZIP without the fixture generator or verification plugin.

Contracts: [0031](../../docs/decisions/0031-godot-spriteframes-import.md). APIs: [EditorImportPlugin](https://docs.godotengine.org/en/4.7/classes/class_editorimportplugin.html), [SpriteFrames](https://docs.godotengine.org/en/4.7/classes/class_spriteframes.html).
