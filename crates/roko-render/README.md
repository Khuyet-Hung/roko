# roko-render

Trạng thái: active với CPU reference compositor. composite.rs phối layer; color.rs chuyển sRGB/linear. Chỉ đọc core, không commit document. GPU/dirty-region/cache là các việc chưa triển khai; bổ sung cần so sánh reference và ghi dung sai theo backend.

Decode sRGB dùng bảng 256 f64 khởi tạo bằng công thức gốc, alpha 0 không đóng góp vào composite. Encode và rounding giữ nguyên. Test đối chiếu byte với công thức trước tối ưu; phép đo và giới hạn trong [0011](../../docs/decisions/0011-preview-compositing-performance.md).
