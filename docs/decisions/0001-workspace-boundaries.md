# 0001 — Workspace desktop có module theo trách nhiệm

Trạng thái: áp dụng. Ngày: 2026-12-08.

Roko cần người và AI thao tác cùng document, đồng thời mở rộng tới animation, VFX và rig. Mã M1 tập trung trong các lib.rs và CLI đặt cùng thư viện; nếu tiếp tục thêm tính năng vào đó sẽ làm mờ quyền sở hữu dữ liệu.

Tách executable vào apps, reusable module vào crates, repository tooling vào tools. Core không phụ thuộc GUI/MCP/IO. Session sắp tới là owner duy nhất của document. UI/MCP gọi session; công cụ tạo command thuần và renderer chỉ đọc dữ liệu.

Đăng ký cả module active và planned bằng config/architecture.json. Module planned có README trách nhiệm, chưa có manifest/stub API. roko-check kiểm tra chiều phụ thuộc và vị trí package; không đưa checker vào executable sản phẩm.

Người dùng yêu cầu không comment trong code. Mọi comment viết tay trong source được loại bỏ; nội dung giải thích nằm trong tài liệu. Dùng lexer để kiểm tra Rust, parser cho PowerShell. Giới hạn 350 dòng source, 600 dòng integration test giúp nhận diện file gom quá nhiều trách nhiệm; không rút gọn cú pháp để vượt check.

Hệ quả: thêm dependency hoặc thay ranh giới cần sửa policy và ghi quyết định; các thay đổi này vẫn có thể thực hiện trong một tác vụ đã được cho phép. Số thư mục không phản ánh số tính năng hoàn thành. CLI còn dùng core/io trực tiếp ở M1 và phải chuyển sang session tại M2a.
