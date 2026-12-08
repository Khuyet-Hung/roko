# 0006 — Triển khai bridge attached M3b

Trạng thái: đã triển khai và kiểm chứng local Windows. Ngày: 2026-12-08.

Giữ các gate của 0005. Kích hoạt roko-bridge: schema/convert/output và lỗi automation dùng chung, TCP framing, endpoint private, client reconnect và server. roko-mcp phụ thuộc bridge và session, chỉ đóng gói MCP. Schema không mang mutable core hoặc kiểu MCP vào session. Không có lệnh shell/code hay HTTP endpoint trong protocol.

Thêm executable apps/roko-session-host để chạy owner/IPC như process thật trước khi có GUI; đây là host session có chức năng thật, không coi là desktop đã hoàn thành. Host nhận --root, in đường dẫn descriptor không chứa token, giữ sống đến EOF/newline stdin. Desktop M3c sẽ tái sử dụng GatewayHost và BridgeHost trong process cửa sổ. Sidecar --connect chỉ đọc descriptor rõ ràng; không fallback sang headless.

Wire operation là sáu thao tác automation typed dùng chung schema với MCP. Mỗi frame control có correlation ID decimal string; response là JSON metadata cùng PNG binary frame nếu có. Host convert Action rồi gọi GatewayHandle; root được giữ trên owner. Token 32 byte từ getrandom, constant-time comparison bằng subtle. Credentials không đi qua MCP tool result. Connection bind với client ID sau handshake, mỗi mutation phải xác nhận client_id khớp. Resume dùng credential khác token endpoint, lưu trong bộ nhớ sidecar, còn host giữ tối đa 16 registration cùng owner. Mất sidecar state không tự khôi phục pending mutation trên client mới.

Endpoint nằm trong thư mục tempfile ngoài asset root. Trên Windows, thư mục ban đầu chưa chứa secret; windows-permissions 0.2.4 áp protected DACL user hiện tại + SYSTEM với inheritance trước khi tạo descriptor. Descriptor được tạo create_new bên trong, kiểm tra owner/DACL của thư mục và file trước khi đọc token. Không cho phép reparse/symlink endpoint. Thư mục tạm được xóa khi host đóng bình thường. Trên Unix dùng mode và kiểm tra uid qua rustix; kiểm chứng Unix ghi riêng, không suy ra từ Windows.

Không đổi namespace headless. Schema bổ sung client_id optional để dùng chung: attached yêu cầu ở mutation, headless từ chối client_id. Read metadata kiểm tra session; poll/cancel/forget qua owner. Sáu tên tool giữ nguyên và roko_session công bố mode/protocol/client_id. Truyền pixel vẫn solid/base64 có giới hạn, PNG IPC binary, MCP image base64 ở adapter cuối.

Framing/connection/handshake/queue/PNG limits và lỗi/replay giữ theo 0005. Unknown fields/version/type và frame sai đóng connection; invalid domain/schema sau handshake trả lỗi rõ ràng, không vào owner nếu decode lỗi. Client không tự gửi lại mutation khi mất response; caller nhận OUTCOME_UNKNOWN, retry cùng envelope mới được reconnect/resume. IO trước khi gửi trả OWNER_UNAVAILABLE; restart host/identity mismatch trả SESSION_CHANGED. Timeout không tự cancel.

Nghiệm thu bắt buộc: subprocess host + sidecar SDK; sửa/preview/undo/file chung state, pixel PNG; hai client xen kẽ, stale và replay; đóng TCP sau submit trước đọc response rồi resume không chạy hai lần; sai auth/resume/version/client identity; frame quá lớn/loại sai/unknown field/timeout/connection limit; host restart từ chối identity cũ; descriptor quyền sai bị từ chối; headless transport regression. Chưa dùng các kiểm chứng này để công bố native Codex attached/GUI hoặc UI performance.

Nguồn dependency/API: [windows-permissions](https://docs.rs/windows-permissions/0.2.4/windows_permissions/), [Tokio TCP](https://docs.rs/tokio/latest/tokio/net/struct.TcpListener.html). Bridge dùng std::net blocking trên thread riêng, không chặn UI hoặc async MCP executor.

## Bằng chứng và giới hạn

Baseline hiện tại: 91 test toàn workspace; fmt, Clippy warnings-as-errors, parser PowerShell và policy 76 Rust file đều đạt. Có 12 test mới M3b, ba test convert chuyển từ MCP sang bridge không tính là test mới. Host subprocess và sidecar SDK cùng client IPC độc lập dùng một session, kiểm tra PNG pixel/undo/redo/save/export/cancel và replay open khi source bị xóa. Host transport kiểm tra raw frame/auth/resume/version/session, quota 8 connection/16 logical client, unknown fields, absolute handshake deadline trước slow input, crash/stale descriptor và shutdown bình thường. Test mất response đợi observer xác nhận commit trước khi đóng socket, rồi resume cùng credential và nhận đúng kết quả cũ; đổi nội dung vẫn báo conflict.

PollState lấy status và settled trong một lượt dispatch owner để không xen forget giữa hai query. Read/write phía host kiểm tra shutdown theo khoảng tối đa 100 ms ở I/O chờ, giữ deadline tổng cho frame. Test đóng host với connection còn mở yêu cầu hoàn tất dưới 3 giây; đây không phải benchmark UI hoặc cam kết trước filesystem bị treo. Windows accepted socket được đặt blocking rõ ràng trên worker; listener vẫn nonblocking.

Windows security dùng GetNamedSecurityInfo với SE_FILE_OBJECT rõ ràng; không dùng trait mặc định SE_UNKNOWN_OBJECT_TYPE cho file. Cả thư mục và descriptor đều được áp owner/DACL trước khi ghi token. Test DACL cố tình thêm World read bị từ chối. Sandbox của phiên phát triển tự thêm ACE ngoài user/SYSTEM, nên test security ban đầu fail closed; baseline cuối chạy ngoài sandbox, không nới allowlist. Dùng CARGO_TARGET_DIR=.local/target-m3a-check để tránh EXE headless đang được native Codex giữ mở. Kiểm chứng ngoài sandbox không cần sản phẩm chạy với quyền administrator.

Chưa kiểm chứng native Codex attached, GUI/event ring, Linux/Unix hoặc hosted CI, peak RSS và độ phản hồi UI. Native Codex headless đã được người dùng xác nhận ở M2b, không thay bằng bằng chứng attached SDK. Descriptor đổi mỗi host launch; không tự chuyển config Codex sang endpoint mới, không phục hồi request xuyên crash hoặc mất credential của sidecar.
