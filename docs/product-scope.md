# Phạm vi sản phẩm Roko

## Quy mô được chọn

Roko được quy hoạch là ứng dụng desktop chuyên làm asset 2D cho game và sáng tác, có kiến trúc cho AI thao tác qua MCP từ đầu. Toàn bộ tầm nhìn gồm pixel art, animation, raster painting, VFX và rig là một sản phẩm quy mô lớn, cần nhiều giai đoạn. Bản đầu là phạm vi hẹp hơn: editor pixel/animation có thể dùng bằng tay và qua MCP trên cùng một project.

Đây là quyết định tổ chức sản phẩm, không phải ước lượng nhân lực hoặc cam kết thời gian. Codex triển khai theo milestone và bằng chứng kiểm chứng; người dùng đánh giá chất lượng trải nghiệm và mỹ thuật.

Codex đọc/sửa mã nguồn repository; đây là quyền riêng với MCP sản phẩm. MCP headless/attached và desktop pixel/animation đã triển khai; raw MCP stdio và native Codex attached đã sửa document đang hiển thị trên GUI thật, gồm resources và UI undo/native redo (0008). Quyền sửa repository tự nó không chứng minh client đã kết nối vào editor.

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

Đợt frame/cel M4 (0025) giữ các giới hạn đó, thêm tối đa 64 frame và tổng raster logic 64 MiB/document cho tất cả cel. Duplicate/snapshot dùng Arc/COW; đọc project vẫn bounded theo tổng raster, không tăng trần theo số frame. Workload và bằng chứng được ghi trong 0025. Palette tối đa 256 RGBA swatch dùng chung cho mọi frame.

Playback UI (0026) tải trước các preview với tổng cache RGBA tối đa 64 MiB; vượt trần báo lỗi Play. Giới hạn preview độc lập với cel raster, kể cả document không có layer. Playback theo thời lượng frame bằng đồng hồ monotonic; frame ngắn hơn chu kỳ màn hình có thể bị bỏ qua, không cam kết realtime.

Onion skin UI (0027) giữ tối đa hai neighbor preview RGBA/8 MiB ngoài ngân sách playback, cùng hai texture ghost và buffer chuyển đổi tạm bounded theo canvas. Bật/tắt/hướng/opacity là trạng thái client, không lưu project hoặc xuất PNG. Chỉ lấy frame liền trước/sau, không có nhiều mức ghost hoặc wrap.

Tag animation (0028): tối đa 64 đoạn có ID ổn định, tên UTF-8 tối đa 128 byte/duy nhất và hai frame mốc inclusive; chồng đoạn được phép. UI/MCP CRUD qua command/history, project v4 giữ tag và watermark; đọc v1–v3 vẫn hỗ trợ. Playback range có All frames hoặc một tag; chưa có reverse/ping-pong/loop count/event marker.

Spritesheet (0029) xuất toàn bộ frame theo grid full-canvas, Columns=0 Auto hoặc số cột tùy chọn; thư mục mới `.spritesheet` chứa sheet.png và sheet.json (schema roko.spritesheet v1) cùng frame rect/timing/tag metadata. Đích có sẵn bị từ chối. Giới hạn riêng 8192 pixels/cạnh, 64 MiB sheet RGBA và 64 KiB JSON; không nâng document/canvas budget. Workload 64 frame 1024×256 →8192×2048 đã kiểm chứng giới hạn. Format vẫn trung lập; công cụ Godot SpriteFrames theo 0031 nằm riêng ở tools/godot, không đổi export API. Chưa có xuất riêng tag, atlas trim/padding/rotation hoặc adapter cho engine khác.

Trước khi mở rộng canvas, animation nhiều frame hoặc vẽ tranh, cần đánh giá lại dense buffer, dirty region, tile storage, snapshot và ngân sách history. Không được chỉ nâng hằng số để nhận file lớn hơn. Mỗi thay đổi giới hạn phải kèm workload kiểm chứng và số liệu bộ nhớ/thời gian chạy trên môi trường được ghi lại.

Renderer CPU hiện tại là bản tham chiếu tính đúng màu/alpha. Tốc độ hoặc độ mượt GPU chưa được chứng minh. Không suy ra hiệu năng sản phẩm chỉ từ ngôn ngữ Rust.

## Tiêu chuẩn một tính năng hoàn thành

Một tính năng cần có module sở hữu, API/lỗi rõ ràng, kiểm tra phù hợp và luồng dùng thực tế. Thao tác AI phải quan sát được kết quả và hoàn tác được sửa đổi document. Adapter chưa được thử với client hoặc engine thật thì trạng thái vẫn là chưa kiểm chứng tích hợp.

Comment không được thêm vào code viết tay. Hợp đồng API, lý do kỹ thuật và quyết định kiến trúc nằm trong `docs/` hoặc README của module. Tài liệu phải phân biệt phần đã triển khai và phần dự kiến.
