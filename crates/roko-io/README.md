# roko-io

Trạng thái: active. project.rs sở hữu writer v4 và reader tương thích v1–v4; png.rs xuất PNG; spritesheet.rs xuất sheet/metadata; atomic.rs thay file qua tempfile; error.rs mô tả lỗi. Chỉ nhận document hợp lệ từ core, không sở hữu session. Thay format phải có fixture và kiểm tra tương thích/migration trước khi cập nhật version.

prepare_project/prepare_png trả PreparedFile sau khi ghi, flush và sync file tạm; commit mới thay file đích. Drop trước commit dọn tempfile. Session dùng hai giai đoạn này để cancel không publish muộn; API save_project/export_png đồng bộ vẫn phục vụ IO test và các caller có quyền sở hữu phù hợp.

encode_png trả byte PNG từ RGBA8 với validation kích thước/độ dài và metadata sRGB. Preview worker dùng cùng encoder với export, adapter MCP không tự cài codec.
