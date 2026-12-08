# 0004 — MCP headless qua stdio

Trạng thái: áp dụng, đã kiểm chứng local Windows. Ngày: 2026-12-08.

roko-mcp là adapter vào đúng một roko-session; executable roko-mcp-server nối adapter với stdio. Dùng SDK Rust chính thức rmcp và schema typed. Không có HTTP listener, embedded LLM, shell tool hoặc document engine riêng. M3 sẽ bổ sung bridge tới desktop owner; server hiện tại là phiên headless độc lập.

Tool chia theo công việc: session/capability, document metadata, edit/history, preview, file và job. Mutation mang session ID, request ID có thứ tự và Version khi cần. ID u64, generation và revision dùng chuỗi decimal trong wire DTO để tránh mất chính xác ở client JavaScript. ID JSON-RPC của transport khác với request ID nghiệp vụ.

Pixel đầu vào dùng base64 RGBA8 hoặc một màu RGBA cho cả region thay vì JSON array cho từng pixel. Batch tối đa 128 command, decoded pixel tối đa 16 MiB/batch, một region tối đa 4 MiB theo canvas M1; kiểm tra độ dài encoded trước cấp phát decode. Line stdio đầu vào tối đa 24 MiB, dùng bounded reader của rmcp; line vượt giới hạn bị drain/reject mà không buffer phần còn lại, connection vẫn nhận request kế tiếp. Malformed schema/unknown fields bị từ chối. Lỗi nghiệp vụ trả code ổn định và chi tiết revision khi có.

Session giữ quyền quyết định replay. Adapter dùng replay peek trước khi kiểm tra trạng thái filesystem của request file đã được nhận, để retry vẫn trả JobRef gốc nếu file nguồn bị đổi/xóa. Path được chuẩn hóa lexical vào root trước admission; kiểm tra canonical filesystem chỉ áp dụng cho request mới. Dedupe so sánh Action đã decode, vì solid/base64 có thể biểu diễn cùng pixel.

Preview khởi động job session. Poll job trả metadata Version, kích thước/tỉ lệ và MCP image content PNG có MIME image/png. Encoder PNG thuộc IO và session worker; adapter chỉ đóng gói image content. Kết quả file là artifact có Version. Không quảng bá animation/rig/VFX chưa triển khai.

Server bắt buộc chỉ định thư mục root có thật. Open/save/export nhận path tương đối trong root, không nhận traversal hoặc đường dẫn tuyệt đối. Kiểm tra canonical target/parent để từ chối symlink đi ra ngoài root; output parent phải tồn tại. Định dạng đường dẫn portable, từ chối device/stream name của Windows; chỉ mở/lưu .roko và export .png. Đây là giới hạn của adapter local, không thay thế sandbox hệ điều hành trước một process khác cố ý thay đổi filesystem trong lúc kiểm tra.

Owner được serialize qua mutex; các thao tác adapter có filesystem/commit/encoding chạy trên blocking executor để không chặn runtime async. Không tự poll/commit job khi đang xử lý cancel; chỉ job poll tiếp nhận kết quả. Client phải poll job để hoàn tất và dùng cancel/forget đúng lifecycle M2a.

Nghiệm thu bằng client MCP SDK thật chạy executable riêng qua stdin/stdout: discovery/schema; create/edit/inspect/PNG preview/undo/save/export; retry/conflict/expired/stale revision; batch lỗi; payload/path không hợp lệ; cancelled job không publish. Decode PNG độc lập và kiểm tra pixel. Ghi rõ protocol/client đã dùng; test handler trực tiếp không đủ chứng minh interoperability. Kết nối native trong Codex desktop và IPC desktop là các kiểm chứng riêng, không suy ra từ test SDK.

Kết quả: 67 test toàn workspace đạt trên Windows; client rmcp 3.12.1 dùng discovery 2026-07-28, raw stdio client dùng initialize 2025-11-25. Test line 24 MiB chứng minh reject và phục hồi kết nối. Có một test symlink canonical dành cho Unix chưa chạy ở môi trường local này. Cấu hình Codex dự án đã chuẩn bị; native tool call và M3 desktop owner/IPC vẫn chưa kiểm chứng.
