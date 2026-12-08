# roko-cli

Trạng thái: active, harness headless qua roko-session tại M2a. main.rs định tuyến; client.rs cấp request ID tuần tự và chờ job; demo/preview là fixture kỹ thuật riêng. Chỉ phụ thuộc roko-session. Tạo/sửa/đóng/mở/render/lưu/xuất đều đi qua session, không gọi trực tiếp core/render/io.
