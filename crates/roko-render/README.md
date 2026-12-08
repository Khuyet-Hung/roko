# roko-render

Trạng thái: active với CPU reference compositor. composite.rs phối layer; color.rs chuyển sRGB/linear. Chỉ đọc core, không commit document. GPU/dirty-region/cache là các việc chưa triển khai; bổ sung cần so sánh reference và ghi dung sai theo backend.
