# Cấu trúc repository và quyền sở hữu module

## Cấu trúc vật lý

```text
roko/
  apps/
    roko-cli/             executable headless qua session
    roko-desktop/         vị trí dành cho ứng dụng desktop
    roko-mcp-server/      executable MCP stdio headless
  crates/
    roko-core/            model và command/history
    roko-render/          compositing và render preview
    roko-io/              project format và codec/export
    roko-session/         document owner, jobs, revision/request lifecycle
    roko-tools/           thuật toán pencil/fill/selection tạo command
    roko-ui/              canvas/panel/input/timeline UI
    roko-mcp/             adapter MCP và schema
    roko-vfx/             thuật toán VFX giai đoạn sau
    roko-rig/             thuật toán rig giai đoạn sau
  tools/
    roko-check/           kiểm tra comment và ranh giới repository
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

Thư mục dự kiến được lưu bằng README mô tả trách nhiệm, không có Cargo.toml hoặc `src` giả. Tám package active: core, render, io, session, mcp, cli, mcp-server và công cụ kiểm tra. Năm vị trí còn lại đã được đăng ký trong policy nhưng chưa triển khai. Không đưa tất cả thư mục dự kiến vào Cargo workspace ngay.

## Chiều phụ thuộc

| Module | Được phụ thuộc module nội bộ nào | Trách nhiệm không được nhận |
| --- | --- | --- |
| core | Không có | UI, MCP, filesystem, GPU hoặc provider AI |
| render | core | Sở hữu mutable document, lệnh chỉnh sửa |
| io | core, render | Session lifecycle, UI hoặc transport |
| session | core, render, io | Giao diện UI hoặc định dạng protocol MCP |
| tools | core | Document owner, file IO hoặc transport |
| ui | session, tools | Tự sửa document storage hoặc tự lưu project |
| mcp | session | Thực thi command trên bản document riêng |
| vfx, rig | core | Phụ thuộc desktop/UI/MCP |
| desktop | ui, session, mcp | Tự triển khai business logic chỉnh sửa |
| mcp-server | mcp | Tạo document owner thứ hai cho cùng phiên editor |
| cli | session | Gọi trực tiếp core/render/io hoặc có engine chỉnh sửa riêng |
| roko-check | Không có product crate | Được liên kết vào sản phẩm phát hành |

CLI đã chuyển qua session tại M2a; allowlist cũ core/render/io đã loại bỏ. Các adapter UI/MCP tiếp tục dùng owner và public contract đó.

Dependency bên ngoài cũng nằm trong allowlist. Khi kích hoạt một module, chọn dependency thực tế, ghi quyết định và cập nhật policy; không cài toàn bộ GUI/AI ecosystem trong lúc chỉ scaffold thư mục.

## Bên trong các crate hiện có

- core: `document.rs`, `command.rs`, `history.rs`, `layer.rs`, `geometry.rs`, `limits.rs`, `error.rs`; `lib.rs` là entry point/re-export.
- render: `composite.rs` và `color.rs`.
- io: `project.rs`, `png.rs`, `atomic.rs`, `error.rs`.
- session: `owner.rs`, `cache.rs`, `request.rs`, `jobs.rs`, `worker.rs`, `identity.rs`, `model.rs`, `limits.rs`, `error.rs`.
- mcp: `server.rs`, `owner.rs`, `schema.rs`, `convert.rs`, `output.rs`, `paths.rs`, `fault.rs`; executable chỉ nối stdio.
- cli: `main.rs` định tuyến lệnh; `client.rs` điều phối request/poll; `demo.rs` tạo fixture; `preview.rs` tạo fixture preview qua session.

Timeline/frame/cel sẽ là phần model trong core; thuật toán thao tác nằm ở tools/session. Nếu cần tách thêm crate vì trách nhiệm hoặc dependency khác nhau, cập nhật quyết định kiến trúc trước khi đổi registry. Tránh các module `utils`/`common` gom chức năng không có chủ sở hữu.

## Kiểm tra cấu trúc

`cargo run --locked -p roko-check` kiểm tra module đã đăng ký, vị trí manifest, package active/planned, dependency nội bộ/bên ngoài, comment Rust và giới hạn số dòng. Dùng Rust lexer để phân biệt comment với chuỗi ký tự chứa URL hoặc dấu comment.

`scripts/check.ps1` bổ sung parser PowerShell để phát hiện comment/syntax lỗi trong script, sau đó chạy format, Clippy và test. Generated Cargo.lock và tài liệu Markdown không thuộc mã viết tay bị cấm comment. Kiểm tra dependency không chứng minh được ngữ nghĩa mọi lệnh; vẫn cần review luồng mutation và test tích hợp.
