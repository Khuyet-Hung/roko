# Cấu trúc repository và quyền sở hữu module

## Cấu trúc vật lý

```text
roko/
  apps/
    roko-cli/             executable headless qua session
    roko-desktop/         cửa sổ eframe + owner/IPC cùng process
    roko-mcp-server/      executable MCP stdio headless hoặc attached
    roko-session-host/    process owner/IPC thật, chưa có GUI
  crates/
    roko-core/            model và command/history
    roko-render/          compositing và render preview
    roko-io/              project format và codec/export
    roko-session/         document owner, clipboard phiên, jobs, revision/request lifecycle
    roko-bridge/          IPC authenticated và schema/convert/output dùng chung
    roko-tools/           stroke, masked fill, flip/rotate/resize và transfer rectangle tạo command
    roko-ui/              canvas/panel/input và timeline frame/cel
    roko-mcp/             adapter MCP và schema
    roko-vfx/             thuật toán VFX giai đoạn sau
    roko-rig/             thuật toán rig giai đoạn sau
  tools/
    roko-check/           kiểm tra comment và ranh giới repository
    godot/               addon import SpriteFrames và harness engine thật
  config/
    architecture.json    package registry, trạng thái và dependency allowlist
  docs/
    product-scope.md
    repository-layout.md
    architecture.md
    roadmap.md
    decisions/
  tests/
    fixtures/            dữ liệu tham chiếu dùng chung có nguồn gốc
    scenarios/           tiêu chí end-to-end qua nhiều ứng dụng
  assets/                tài nguyên được phân phối cùng ứng dụng
  scripts/               lệnh setup/kiểm chứng của developer
  .agents/skills/         workflow dành cho Codex
  .github/workflows/     CI
```

Mười ba package active: core, render, io, session, bridge, mcp, tools, ui, cli, mcp-server, session-host, desktop và roko-check. VFX/rig là hai module planned, chỉ có README, chưa có manifest/src giả. Không đưa module dự kiến vào workspace trước implementation/test.

Bridge active theo [0006](decisions/0006-attached-bridge-implementation.md), phụ thuộc session; sở hữu transport và schema automation dùng chung, không nhận quyền sở hữu document hoặc kiểu MCP/GUI. Session-host là executable owner/IPC, không phải editor GUI.

## Chiều phụ thuộc

| Module | Được phụ thuộc module nội bộ nào | Trách nhiệm không được nhận |
| --- | --- | --- |
| core | Không có | UI, MCP, filesystem, GPU hoặc provider AI |
| render | core | Sở hữu mutable document, lệnh chỉnh sửa |
| io | core, render | Session lifecycle, UI hoặc transport |
| session | core, render, io, tools | Giao diện UI hoặc định dạng protocol MCP |
| tools | core | Document owner, file IO hoặc transport |
| ui | session, tools | Tự sửa document storage hoặc tự lưu project |
| bridge | session | Mutable document riêng hoặc kiểu MCP/GUI |
| mcp | session, bridge | Thực thi command trên bản document riêng |
| vfx, rig | core | Phụ thuộc desktop/UI/MCP |
| desktop | ui, session, bridge | Tự triển khai business logic chỉnh sửa |
| session-host | session, bridge | Tự triển khai engine hoặc giả làm GUI |
| mcp-server | mcp | Tạo document owner thứ hai cho cùng phiên editor |
| cli | session | Gọi trực tiếp core/render/io hoặc có engine chỉnh sửa riêng |
| roko-check | Không có product crate | Được liên kết vào sản phẩm phát hành |

CLI đã chuyển qua session tại M2a; allowlist cũ core/render/io đã loại bỏ. Các adapter UI/MCP tiếp tục dùng owner và public contract đó.

Dependency bên ngoài cũng nằm trong allowlist. Khi kích hoạt một module, chọn dependency thực tế, ghi quyết định và cập nhật policy; không cài toàn bộ GUI/AI ecosystem trong lúc chỉ scaffold thư mục.

## Bên trong các crate hiện có

- core: `document.rs`, `command.rs`, `history.rs`, `layer.rs`, `palette.rs`, `geometry.rs`, `limits.rs`, `error.rs`; `lib.rs` là entry point/re-export. Palette RGBA thuộc document; UI `palette_panel.rs` chỉ gửi batch qua session.
- render: `composite.rs` và `color.rs`.
- io: `project.rs`, `png.rs`, `atomic.rs`, `error.rs`.
- session: `owner.rs`, `cache.rs`, `request.rs`, `jobs.rs`, `worker.rs`, `identity.rs`, `model.rs`, `limits.rs`, `error.rs`.
- session M3a: `gateway.rs` quản lý logical client/replay và gọi Session; `gateway_host.rs` sở hữu bounded mailbox/thread; `file_root.rs` là path policy dùng chung với MCP headless.
- session M3c: `changes.rs` event ring metadata/cursor; gateway phát event sau commit, expose Snapshot/Changes cho UI.
- tools: `stroke.rs` gom các sample thành exact pixel runs; tests trong tests/strokes.rs.
- ui: `controller.rs`/`requests.rs` điều phối không blocking; `editor.rs`/`panels.rs` controls; `canvas.rs`/`canvas/paint.rs` gesture/render; `viewport.rs` coordinate/DPI mapping.
- bridge: `protocol.rs`, `frame.rs`, `security.rs`, `endpoint.rs`, `host.rs`, `client.rs`, `service.rs`; `schema.rs`, `convert.rs`, `output.rs`, `error.rs` phục vụ automation dùng chung, không chứa rmcp.
- mcp: `server.rs`, `owner.rs`, `schema.rs`, `convert.rs`, `output.rs`, `paths.rs`, `fault.rs`; executable chỉ nối stdio.
- cli: `main.rs` định tuyến lệnh; `client.rs` điều phối request/poll; `demo.rs` tạo fixture; `preview.rs` tạo fixture preview qua session.

Frame/cel nằm trong core/frame.rs và document/{validation,mutation}.rs; thuật toán pixel ở tools, scope/job/clipboard ở session/frame_scope.rs. UI timeline.rs giữ frame đang xem của client. Bridge convert/command_input.rs chuyển command bounded dùng chung cho MCP headless/attached. Nếu cần tách thêm crate vì trách nhiệm hoặc dependency khác nhau, cập nhật quyết định kiến trúc trước khi đổi registry. Tránh các module `utils`/`common` gom chức năng không có chủ sở hữu.

Playback clock/cache thuộc UI `playback.rs`; `controller/playback.rs` yêu cầu preview qua session và điều phối frame. `requests.rs` gửi request, `responses.rs` xử lý owner response để mỗi file giữ giới hạn 350 dòng.

Onion skin thuộc UI `onion.rs` (settings/adjacency/cache/tint), `controller/onion.rs` (preview scheduling qua session) và `canvas/onion.rs` (nearest texture/overlay). Không thêm command hoặc kiểu UI vào core/session.

Tags thuộc core `tag.rs` và `document/tags.rs` (validated metadata/history), IO `project/tags.rs` (v4 metadata), UI `tag_panel.rs` (draft/CRUD/scope). Bridge schema/command_input/output dùng command chung; không thêm crate hoặc dependency. `Document::with_tags` là builder phục hồi có validation và xóa history, chỉ IO dùng để khôi phục dữ liệu; UI/MCP sửa bằng command.

Spritesheet thuộc IO `spritesheet.rs` (layout/composite/metadata/staged directory), session `spritesheet.rs` (snapshot/job/publication). `job_status.rs` giữ JobOutput/JobStatus, `owner/metadata.rs` dựng metadata để giữ file <=350 dòng. Encoder PNG chung có bước kiểm tra riêng cho canvas và sheet; không nới giới hạn canvas. UI toolbar/requests, bridge/MCP file action chỉ gọi session; dependency/package không đổi.

Recovery thuộc session `recovery.rs` (service/coordinator), `recovery/client.rs` (internal gateway client) và `recovery/store.rs` (bounded inventory/quota). UI `recovery_panel.rs` chỉ đọc status clone và gửi Open qua controller. Desktop giữ service trước owner trong drop order. Golden project nằm `tests/fixtures/projects/`; example `roko-session/examples/animation-workload.rs` và `scripts/measure-animation.ps1` là harness verification, không đi vào executable sản phẩm. `scripts/package-windows.ps1` tạo ZIP/checksum/build manifest; `smoke-package.ps1` kiểm tra binary đã giải nén, không gọi Cargo.

## Kiểm tra cấu trúc

`cargo run --locked -p roko-check` kiểm tra module đã đăng ký, vị trí manifest, package active/planned, dependency nội bộ/bên ngoài, comment Rust và giới hạn số dòng. Dùng Rust lexer để phân biệt comment với chuỗi ký tự chứa URL hoặc dấu comment.

`scripts/check.ps1` bổ sung parser PowerShell để phát hiện comment/syntax lỗi trong script, sau đó chạy format, Clippy và test. Generated Cargo.lock và tài liệu Markdown không thuộc mã viết tay bị cấm comment. Kiểm tra dependency không chứng minh được ngữ nghĩa mọi lệnh; vẫn cần review luồng mutation và test tích hợp.

M3d: bridge/service/feed.rs chuyển atomic Snapshot/Changes thành metadata JSON có session identity và cursor. mcp/resources.rs sở hữu discovery, URI validation, cache policy và resource errors; không thực thi mutation hay chứa gateway/storage mới. Sáu tool hiện có giữ nguyên.

M3d workload/input: scripts/measure-desktop.ps1 là harness verification độc lập; ui/editor/tests.rs kiểm tra text focus/IME events, controller/tests.rs kiểm tra preview race qua owner thật. Không đưa process metrics hoặc benchmark logic vào core/session hay giao diện người dùng.

M3d profiling: ui/observation.rs chỉ tham chiếu Version của metadata và preview được enqueue; desktop/profiling.rs giữ capture bounded và ghi JSON ở on_exit/Drop. scripts/summarize-ui-profile.ps1 sở hữu thống kê report, không đưa profiling/file I/O vào core/session hoặc callback từng frame.

M3d presentation: scripts/measure-desktop.ps1 ghi QPC window từng workload; summarize-presentation.ps1 đọc CSV PresentMon process riêng và phân nhóm theo window. test-presentation-summary.ps1 kiểm tra parser bằng fixture tách biệt; chỉ capture ETW thật mới là bằng chứng GPU. Không thêm PresentMon hoặc ETW vào dependency sản phẩm.
