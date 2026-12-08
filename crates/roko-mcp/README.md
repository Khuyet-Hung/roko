# roko-mcp

Trạng thái: active M2b/M3b. Adapter rmcp cho headless hoặc attached. Backend headless giữ Session; attached dùng BridgeClient tới owner đã chạy. Không có GUI hoặc document engine riêng trong adapter.

## Tool contract

| Tool | Input và kết quả |
| --- | --- |
| roko_session | {} → mode, session ID, next request ID, limits; attached thêm client_id/protocol_version |
| roko_document | session_id, document tùy chọn → danh sách/metadata |
| roko_edit | session_id, request_id, action → create/batch/undo/redo/close |
| roko_preview | session_id, request_id, target → JobRef |
| roko_file | session_id, request_id, action → open/save .roko hoặc export .png JobRef |
| roko_job | session_id, action → poll/cancel/forget; preview poll trả image/png content |

Attached yêu cầu client_id từ roko_session trên edit/preview/file và job cancel/forget. Headless không nhận client_id. ID/generation/revision/layer/job/request là chuỗi decimal canonical. Headless request_id tăng theo session; attached tăng theo client. Retry giữ nguyên envelope, kể cả expected revision. JSON-RPC ID độc lập với request ID nghiệp vụ.

Batch gồm create_layer/write_pixels với solid RGBA hoặc base64 raw RGBA8. Validation và history ở core/session. Schema/convert/output/error automation dùng chung trong bridge; roko-mcp chỉ re-export kiểu, định tuyến backend và đóng gói MCP image content. Bridge không phụ thuộc rmcp.

Poll tới settled để nhận output/commit; worker hoàn thành chưa tự publish. Cancel/forget cần request ID mới, không tự cancel khi mất response. Lỗi domain trả isError và structuredContent error.code/message/details. OUTCOME_UNKNOWN giữ nguyên request để retry trên cùng session/client; OWNER_UNAVAILABLE không tạo owner dự phòng. Schema sai bị SDK từ chối trước mutation.

Owner headless dùng FileRoot của session; attached host gateway tự kiểm tra file policy. Chỉ path relative trong root, .roko/.png và parent có thật. Không có arbitrary shell/code, animation/VFX/rig hoặc API model.

Chi tiết và evidence: [0004](../../docs/decisions/0004-headless-mcp.md), [0005](../../docs/decisions/0005-desktop-session-bridge.md), [0006](../../docs/decisions/0006-attached-bridge-implementation.md). Headless và attached đã kiểm chứng SDK/process stdio thật trên Windows; native attached và GUI chưa kiểm chứng.
