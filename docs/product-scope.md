# Phạm vi sản phẩm Roko

## Quy mô được chọn

Roko được quy hoạch là ứng dụng desktop chuyên làm asset 2D cho game và sáng tác, có kiến trúc cho AI thao tác qua MCP từ đầu. Toàn bộ tầm nhìn gồm pixel art, animation, raster painting, VFX và rig là một sản phẩm quy mô lớn, cần nhiều giai đoạn. Bản đầu là phạm vi hẹp hơn: editor pixel/animation có thể dùng bằng tay và qua MCP trên cùng một project.

Đây là quyết định tổ chức sản phẩm, không phải ước lượng nhân lực hoặc cam kết thời gian. Codex triển khai theo milestone và bằng chứng kiểm chứng; người dùng đánh giá chất lượng trải nghiệm và mỹ thuật.

Codex đọc/sửa mã nguồn repository; đây là quyền riêng với MCP sản phẩm. MCP headless/attached và desktop pixel tối thiểu đã triển khai; raw MCP stdio đã sửa document đang hiển thị trên GUI thật. Native Codex attached còn bước nghiệm thu riêng. Quyền sửa repository tự nó không chứng minh client đã kết nối vào editor.

## Phạm vi theo năng lực

| Năng lực | Bản đầu | Các giai đoạn sau |
| --- | --- | --- |
| Document | RGBA8, layer, palette, selection, project versioned | Storage dạng tile, tài liệu lớn, quản lý màu rộng hơn |
| Vẽ pixel | Pencil, eraser, fill, vùng chọn, transform chính xác | Tilemap, brush nâng cao, workflow tileset |
| Animation | Frame/cel, timing, onion skin, tag và spritesheet | Workflow dài, công cụ chỉnh animation nâng cao |
| Làm việc cùng AI | Đọc cấu trúc, preview, batch chỉnh sửa, undo, revision, chống gọi trùng | Job dài, workflow AI nhiều bước, provider adapter |
| UI | Canvas, zoom/pan, panel layer, timeline, shortcut, hỗ trợ DPI/IME | Workspace tùy biến và công cụ chuyên ngành |
| Lưu và xuất | Project giữ cấu trúc, PNG, spritesheet + metadata, recovery | Định dạng/adapter game engine cụ thể |
| Vẽ tranh | Chỉ brush raster đơn giản nếu phục vụ bản đầu | Pressure, brush engine, canvas lớn và màu sắc chuyên sâu |
| VFX | Chưa thuộc bản đầu | Particle/curve có seed, preview, bake flipbook |
| Rig | Chưa thuộc bản đầu | Bone/attachment, animation; mesh/weight/IK theo giai đoạn |

Không đưa cloud collaboration, marketplace plugin, tài khoản/thanh toán, AI model training, trình sửa vector chuyên sâu hoặc runtime rig riêng trong game vào bản đầu. Thêm một mục cần cập nhật phạm vi và milestone tương ứng, không được tự suy diễn từ việc đã có thư mục.

## Quy mô dữ liệu và hiệu năng

Giới hạn M1 hiện tại là 1024×1024, 16 layer, 128 command/batch, 16 MiB pixel payload/batch và lịch sử có ngân sách 64 MiB. Đây là giới hạn bảo vệ bản lõi thử nghiệm, chưa phải đặc tả trần của sản phẩm đầy đủ.

Trước khi mở rộng canvas, animation nhiều frame hoặc vẽ tranh, cần đánh giá lại dense buffer, dirty region, tile storage, snapshot và ngân sách history. Không được chỉ nâng hằng số để nhận file lớn hơn. Mỗi thay đổi giới hạn phải kèm workload kiểm chứng và số liệu bộ nhớ/thời gian chạy trên môi trường được ghi lại.

Renderer CPU hiện tại là bản tham chiếu tính đúng màu/alpha. Tốc độ hoặc độ mượt GPU chưa được chứng minh. Không suy ra hiệu năng sản phẩm chỉ từ ngôn ngữ Rust.

## Tiêu chuẩn một tính năng hoàn thành

Một tính năng cần có module sở hữu, API/lỗi rõ ràng, kiểm tra phù hợp và luồng dùng thực tế. Thao tác AI phải quan sát được kết quả và hoàn tác được sửa đổi document. Adapter chưa được thử với client hoặc engine thật thì trạng thái vẫn là chưa kiểm chứng tích hợp.

Comment không được thêm vào code viết tay. Hợp đồng API, lý do kỹ thuật và quyết định kiến trúc nằm trong `docs/` hoặc README của module. Tài liệu phải phân biệt phần đã triển khai và phần dự kiến.
