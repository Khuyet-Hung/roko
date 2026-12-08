# 0008 — Change feed cho AI trong phiên desktop

Trạng thái: change feed/resources và native Codex attached đã kiểm chứng local Windows; M3d còn IME/tablet/hiệu năng. Ngày: 2026-12-08.

Giữ sáu MCP tools hiện có. Attached mode thêm resources đọc metadata: `roko://session/snapshot` trả session_id, cursor và documents atomically; template `roko://session/changes{?cursor}` trả changes sau cursor. Cursor là chuỗi u64 thập phân canonical, không phải request ID. Resource không chứa pixels, không cấp mutation ID, không poll/commit job và không thay revision.

Bridge thêm operation snapshot/changes với session_id bắt buộc, dùng GatewayOperation hiện có. Authentication, session identity và giới hạn frame giữ nguyên. Event ring 256 entries dùng chung với UI, không tạo owner thứ hai. Commit cập nhật metadata hoặc đóng document phát một event; replay và lỗi không phát thêm. Cursor cũ trả RESYNC_REQUIRED qua error.data.error.code; đọc snapshot mới rồi tiếp tục từ cursor đó. Cursor vượt hiện tại trả INVALID_CURSOR. Không tự replay mutation để phục hồi feed.

Resource response có application/json, TTL 0 và cache scope private. Cùng URI phải đọc lại owner để thấy commit mới. Headless không quảng bá resources; chỉ attached có capability snapshot/changes. Chưa có resource subscription hoặc push notification; client chủ động đọc theo nhu cầu. Feed không thay preview PNG hoặc command API.

Native Codex dùng cấu hình riêng roko_editor với --connect vào descriptor của cửa sổ đang chạy. Giữ roko headless hiện có. Descriptor private chứa credential, chỉ ghi đường dẫn vào cấu hình; không log nội dung/token. Descriptor gắn với lifetime phiên desktop; sau khi desktop khởi động lại cần cập nhật đường dẫn và restart MCP. Không tự fallback sang headless khi mất owner.

Kiểm chứng bằng subprocess bridge và rmcp client thật: resource discovery, snapshot atomic, UI/AI cùng metadata, replay không nhân event, close event, cursor sai/hết hạn, recovery và freshness. Native chỉ được ghi đạt sau tool call trực tiếp từ client Codex; stdio test không thay bằng chứng native. IME composition, tablet và workload hiệu năng vẫn có tiêu chí riêng trong M3d.

Baseline: 108 test toàn workspace đạt; 4 integration test mới qua subprocess. Format, Clippy warnings-as-errors, policy 93 Rust files và PowerShell syntax/no-comment đạt. Không thêm dependency hoặc exception file-size. Build target riêng .local/target-m3a-check tránh ghi đè server headless đang chạy.

Đã build desktop/sidecar và đăng ký global MCP alias roko_editor bằng codex mcp add, giữ roko enabled. Desktop đang mở với root riêng .local/native-acceptance; chưa có document kiểm thử được tạo. Đã launch đúng command/args từ cấu hình và kiểm tra initialize legacy 2025-11-25, roko_session mode attached, resource/template discovery, snapshot và changes cùng session. Report .local/desktop-evidence/native-registration-preflight.json đánh dấu native_tool_call_verified=false. Đây là kiểm tra cấu hình bằng stdio, chưa phải tool call của chính phiên Codex. Client cần restart MCP trước bước nghiệm thu native; không hạ tiêu chí này thành kiểm tra CLI.

## Nghiệm thu native Codex sau restart

Phiên Codex hiện tại đã nhận namespace roko_editor và gọi trực tiếp cả sáu tool. roko_session trả mode=attached; session_id trùng desktop đang chạy. Native tạo document native-mcp-check 32×32, thêm layer Native MCP và hai region cyan/green trong một batch revision 1; đã xem hình L trên cửa sổ Roko thật ở DPI 125%. Preview tool trả PNG image content đúng hình.

Bấm Undo trên desktop tạo revision 2, hình/layer biến mất; native roko_document đọc đúng revision 2 và layers rỗng. Native redo phục hồi revision 3, đã xem lại canvas. Native save .roko và export .png chỉ báo succeeded sau poll; file có thật trong .local/native-acceptance. Preview revision 1 và export revision 3 có cùng pixel/hình sau redo và cùng SHA256 B738B4333E733B1FC0BE162816F84555C33D1CD7BC080FDD146C326B270CFCF2. Đã forget ba job do client kiểm thử tạo.

Native resources/list và resources/templates/list tìm đúng snapshot/template. read_resource snapshot trả cursor 4, document revision 3; changes?cursor=0 có bốn event create/batch/UI undo/native redo, TTL 0/private. Không có event phát sinh từ preview/save/export/query. Transcript metadata ở .local/desktop-evidence/native-codex-acceptance.json và ảnh native-codex-preview.png. Report preflight trước đó vẫn giữ native_tool_call_verified=false như bằng chứng lịch sử; report mới là true.

Lượt roko_session đầu tiên trả OUTCOME_UNKNOWN với IO_ERROR/OS 10053; retry nguyên read request reconnect/resume thành công cùng session, không fallback hoặc đổi owner. Chưa xác định nguyên nhân OS cụ thể từ lỗi này; không dùng nó làm bằng chứng cho mọi tình huống mất kết nối. Desktop ở lượt trước đã dừng dù descriptor còn, nên kiểm tra file tồn tại không chứng minh owner còn sống. Đã mở lại desktop bằng Start-Process trả về ngay, không giữ WaitForExit trong command session; process sống qua các lượt chat và dùng được cho nghiệm thu native.

Native attached và IPC resources đã đạt; không đánh dấu toàn M3 hoàn tất. IME composition, tablet/pressure và workload UI latency/peak RSS vẫn chưa kiểm chứng. Không sửa code trong lượt nghiệm thu này; baseline 108 test của bản hiện tại giữ nguyên, không chạy lại toàn bộ chỉ vì cập nhật bằng chứng/docs.
