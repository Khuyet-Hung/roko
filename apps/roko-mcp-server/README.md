# roko-mcp-server

Trạng thái: active tại M2b/M3b. Entry point stdio nối roko-mcp với session headless hoặc host IPC được chỉ định. Không có HTTP listener, GUI hoặc thực thi shell từ tool.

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

Attached tests cần host binary cùng target directory: chạy cargo build --locked -p roko-session-host trước khi test riêng package MCP. cargo test --workspace tự build cả hai binary. Trên Windows không ghi đè server EXE đang được client giữ mở; có thể đặt CARGO_TARGET_DIR=.local/target-m3a-check. Test DACL cần ngữ cảnh user ngoài sandbox tự thêm ACE, không cần quyền administrator.

```powershell
cargo test --locked -p roko-mcp-server
$env:ROKO_MCP_EVIDENCE = '1'
cargo test --locked -p roko-mcp-server --test workflow
```

Test SDK chạy executable riêng, discovery và tool call qua stdin/stdout; workflow kiểm tra pixel PNG, retry, undo, save/open/export và generation. Failure test kiểm tra schema/base64/batch/size/path/revision/cancel/expired và line quá lớn. Legacy test dùng client JSON-RPC stdio độc lập để kiểm tra initialize 2025-11-25 và stdout sạch. Không dùng mock handler để tuyên bố đạt transport.

Khi bật cờ evidence, workflow ghi transcript metadata cùng project/PNG vào .local/mcp-evidence. Test client SDK được cấu hình discovery protocol 2026-07-28; legacy kiểm tra 2025-11-25. Cấu hình native Codex đã chuẩn bị nhưng tool call native chưa kiểm chứng; desktop IPC và cùng document GUI là M3. Hosted CI/Linux chưa chạy trong kiểm chứng local Windows.

Nguồn cấu hình Codex: [MCP project configuration](https://learn.chatgpt.com/docs/extend/mcp?surface=app). Project MCP configuration chỉ áp dụng cho dự án được tin cậy; host cần nạp lại kết nối. Lệnh quản lý `codex mcp get roko --json` trong lần kiểm tra này báo chưa tìm thấy entry; không dùng kết quả SDK để tuyên bố native host đã kết nối.

## Attached M3b

Các ghi chú native chưa kiểm chứng ở phần M2b trên là lịch sử: người dùng sau đó xác nhận headless native và workflow thành công. Attached SDK/process đã kiểm chứng M3b; native Codex attached và GUI vẫn chưa kiểm chứng. Cấu hình native headless hiện tại không bị thay đổi.

Build cả host và sidecar trong cùng target directory:

```powershell
cargo build --locked -p roko-session-host -p roko-mcp-server
```

Launch roko-session-host --root <existing-directory>, giữ stdin mở. Host in đúng đường dẫn endpoint.json private, không in token. Client MCP launch roko-mcp-server --connect <đường-dẫn-đó>; --root và --connect loại trừ nhau. Root/owner do host giữ, sidecar không tạo Session dự phòng. Descriptor thay đổi theo mỗi lần launch host; không tự dò editor khác. Không copy nội dung descriptor vào chat hoặc config.

roko_session trả mode=attached, session_id, client_id, next_request_id theo client. Dùng client_id cho edit/preview/file và job cancel/forget. Request ID tăng riêng từng client; revision/history vẫn chung. Retry giữ nguyên session/client/request/action. OUTCOME_UNKNOWN không có nghĩa đã cancel; retry sau reconnect giữ credential cũ trong bộ nhớ sidecar. Restart sidecar mất credential thì cần đọc/hòa giải trạng thái, không tự gửi lại mutation đang nghi ngờ trên client mới.

91 test toàn workspace đạt Windows, gồm 3 attached SDK tests và 7 host subprocess transport tests; xem [0006](../../docs/decisions/0006-attached-bridge-implementation.md) để biết bằng chứng và giới hạn.
