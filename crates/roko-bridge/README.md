# roko-bridge

Trạng thái: active tại M3b, đã kiểm chứng local Windows.

Sở hữu IPC authenticated loopback, schema/convert/output automation dùng chung, framing, private endpoint, client resume và host service. Chỉ phụ thuộc session; không có kiểu MCP/GUI hoặc mutable document riêng.

BridgeHost::start nhận GatewayHandle và asset root, tạo descriptor trong thư mục runtime ngoài root. BridgeClient::connect nhận đường dẫn descriptor rõ ràng, kiểm tra quyền file rồi handshake. Không tự tìm editor hoặc fallback session. Descriptor/token và resume credential không được ghi log hay đưa vào tool result; chỉ client_id được công bố cho caller.

BridgeClient::execute nhận Operation typed và trả Response gồm metadata JSON, PNG bytes riêng nếu có. Client giữ credential trong bộ nhớ. Mất response trả OUTCOME_UNKNOWN và ngắt socket; lần gọi tiếp theo resume cùng client. Caller retry nguyên mutation envelope, không tự đổi ID/revision. disconnect chỉ đóng transport, không cancel job. Restart host/sidecar không phục hồi credential hoặc request journal.

Giới hạn: frame 24 MiB, PNG 8 MiB, handshake 4 KiB/5 giây tổng, 8 connection, 16 logical client/session. Host I/O dùng thread riêng với deadline và kiểm tra shutdown mỗi khoảng chờ tối đa 100 ms. Core/queue/job giữ giới hạn M3a. PNG là binary frame, không phải array JSON hoặc base64 trong IPC; MCP adapter mới encode image content.

Windows endpoint có owner user hiện tại và DACL chỉ user/SYSTEM, được kiểm tra trước đọc token. Không chấp nhận reparse/symlink hoặc World read. ACL theo tài khoản không cách ly process độc hại cùng tài khoản hoặc administrator. Unix có implementation mode/uid nhưng chưa chạy kiểm chứng trong lần này. Trong Codex sandbox tự thêm ACE, host fail closed; test ACL cần chạy trong ngữ cảnh user thông thường ngoài sandbox đó, không cần administrator.

GatewayOperation::PollState lấy status và settled atomically trong một lượt owner dispatch. Chỉ poll explicit mới tiếp nhận kết quả/publish file; không poll tự động từ event hoặc disconnect.

Baseline 91 test toàn workspace đạt, gồm subprocess host + sidecar SDK, pixel preview/export, replay sau commit/mất response, auth/version/frame/limits/deadline, shutdown/crash và DACL sai. Chưa có native Codex attached, event ring, GUI hoặc benchmark UI.

Hợp đồng: [0005](../../docs/decisions/0005-desktop-session-bridge.md), [0006](../../docs/decisions/0006-attached-bridge-implementation.md).
