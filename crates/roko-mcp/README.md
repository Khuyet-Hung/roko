# roko-mcp

Trạng thái: active tại M2b. Adapter MCP headless vào một roko-session, dùng rmcp. Không có document engine riêng, GUI hoặc kết nối desktop owner. Executable nằm ở apps/roko-mcp-server.

## Tool contract

| Tool | Input và kết quả |
| --- | --- |
| roko_session | `{}` → session ID, next request ID và giới hạn đã triển khai |
| roko_document | session_id, document tùy chọn → danh sách hoặc metadata hiện tại |
| roko_edit | session_id, request_id, action → create/batch/undo/redo/close receipt |
| roko_preview | session_id, request_id, target → JobRef |
| roko_file | session_id, request_id, action → open/save .roko hoặc export .png JobRef |
| roko_job | session_id, action → poll/cancel/forget; poll preview trả image/png content |

Mutation ID/generation/revision/layer ID/job ID là chuỗi decimal canonical, không dùng số floating-point. Request ID tăng dần trong một namespace session; retry dùng ID và Action cũ. ID JSON-RPC khác ID nghiệp vụ. Target lấy từ version của kết quả create/edit/metadata; session_id trong target có thể được giữ nguyên và được kiểm tra nếu có.

Batch command gồm create_layer và write_pixels. PixelInput có encoding solid với rgba bốn byte hoặc base64 với data RGBA8 thô. Solid là biểu diễn dữ liệu của cả region, không phải brush engine riêng trong adapter. Validation pixel/layer/revision và undo vẫn ở core/session.

Poll job cho tới settled. Status là queued/running/succeeded/failed/cancelled; output preview có Version, width/height, scale 1 và PNG image content, không chứa JSON pixel array. File job có artifact Version/path. Job failed là kết quả query trạng thái, có chi tiết lỗi trong output; không được coi là export thành công. Cancel/forget cần request_id mới trong action; poll là query không cấp request_id.

Lỗi nghiệp vụ trả MCP isError cùng structuredContent chứa error.code/message/details. Các code gồm STALE_REVISION, REQUEST_CONFLICT, REQUEST_EXPIRED, PATH_DENIED, PAYLOAD_LIMIT và lỗi core/session khác. Lỗi schema do SDK trả tool error với nội dung giải thích, không chạy mutation; transport line quá lớn được SDK reject/drain và tiếp tục kết nối.

## Tổ chức

server.rs đăng ký tool và blocking dispatch; owner.rs ánh xạ request vào session; schema.rs/convert.rs mô tả/decode wire DTO; output.rs đóng gói metadata/image; paths.rs giới hạn filesystem; fault.rs ánh xạ lỗi. JSON Schema được sinh từ type; không tự cài protocol JSON-RPC.

Giới hạn, root policy, semantics replay file và tiêu chí nghiệm thu nằm ở [quyết định 0004](../../docs/decisions/0004-headless-mcp.md). Tool metadata chỉ quảng bá raster hiện có; chưa có animation/VFX/rig, remote auth hoặc IPC desktop.
