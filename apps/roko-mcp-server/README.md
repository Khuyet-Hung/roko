# roko-mcp-server

Trạng thái: active tại M2b. Entry point stdio nối roko-mcp với một session headless. Server không mở HTTP port, không tự liên kết với GUI và không thực thi shell từ tool.

## Chạy từ client MCP

Build trước khi cấu hình client:

```powershell
cargo build --locked -p roko-mcp-server
New-Item -ItemType Directory -Path .local/mcp-workspace -Force
```

Client cần launch executable bằng command và args tương ứng:

```text
command: D:/Projects/MyProjects/roko/target/debug/roko-mcp-server.exe
args: --root D:/Projects/MyProjects/roko/.local/mcp-workspace
```

[mcp-launch.example.json](../../config/mcp-launch.example.json) là descriptor command/args cho workspace hiện tại; đổi đường dẫn nếu di chuyển checkout. `.codex/config.toml` đã được tạo để cấu hình server ở phạm vi dự án này, không thay cấu hình toàn cục hoặc chính sách phê duyệt. File TOML đã parse thành công, executable/root có thật. Cần Codex nạp lại kết nối và tin cậy cấu hình dự án trước khi kiểm chứng gọi tool native; chưa xác nhận bằng phiên AI hiện tại. Mỗi lần launch tạo một phiên headless mới; cache/document đang mở không tồn tại xuyên restart.

Root phải tồn tại. Tool chỉ nhận đường dẫn tương đối forward-slash trong root, parent phải tồn tại; .roko dành cho open/save, .png cho export. File startup root là cấu hình tin cậy của client; canonical path policy không thay sandbox hệ điều hành trước thay đổi filesystem có chủ ý từ process khác.

Stdout chỉ chứa protocol; lỗi startup ghi stderr. Client bắt đầu bằng roko_session, lấy session_id/next_request_id, đọc metadata rồi gửi mutation theo thứ tự. Poll job để commit và nhận ảnh; trước khi poll có thể cancel để tránh publish.

## Kiểm chứng

```powershell
cargo test --locked -p roko-mcp-server
$env:ROKO_MCP_EVIDENCE = '1'
cargo test --locked -p roko-mcp-server --test workflow
```

Test SDK chạy executable riêng, discovery và tool call qua stdin/stdout; workflow kiểm tra pixel PNG, retry, undo, save/open/export và generation. Failure test kiểm tra schema/base64/batch/size/path/revision/cancel/expired và line quá lớn. Legacy test dùng client JSON-RPC stdio độc lập để kiểm tra initialize 2025-11-25 và stdout sạch. Không dùng mock handler để tuyên bố đạt transport.

Khi bật cờ evidence, workflow ghi transcript metadata cùng project/PNG vào .local/mcp-evidence. Test client SDK được cấu hình discovery protocol 2026-07-28; legacy kiểm tra 2025-11-25. Cấu hình native Codex đã chuẩn bị nhưng tool call native chưa kiểm chứng; desktop IPC và cùng document GUI là M3. Hosted CI/Linux chưa chạy trong kiểm chứng local Windows.

Nguồn cấu hình Codex: [MCP project configuration](https://learn.chatgpt.com/docs/extend/mcp?surface=app). Project MCP configuration chỉ áp dụng cho dự án được tin cậy; host cần nạp lại kết nối. Lệnh quản lý `codex mcp get roko --json` trong lần kiểm tra này báo chưa tìm thấy entry; không dùng kết quả SDK để tuyên bố native host đã kết nối.
