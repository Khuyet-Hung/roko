# 0031 — Import spritesheet Roko vào Godot

Ngày 2026-12-11–12. Người dùng chọn Godot cho gate import engine trước khi mở rộng VFX. Đã tự tìm project hiện có dùng Godot 4.7/.NET/GL Compatibility và executable 4.7.2 trong `.tools`; không sửa project game đó. Phạm vi đầu: Godot 4.7.2, SpriteFrames/AnimatedSprite2D, export neutral `roko.spritesheet` v1 theo 0029, timing/tag/transparency và cập nhật asset. Không triển khai VFX, rig, engine runtime riêng hoặc sửa format project.

## Quyền sở hữu và hợp đồng

`tools/godot/addons/roko_importer/` là công cụ tích hợp phía Godot, không là Rust package hoặc dependency sản phẩm Roko. EditorImportPlugin nhận `.rokosheet`, là bản sao nguyên byte của `sheet.json` nằm cạnh `sheet.png`; không chiếm importer của mọi `.json`. Đổi extension chỉ ở phía Godot; Roko tiếp tục xuất đúng hai file qua session/worker/owner poll hiện có.

Import tạo SpriteFrames native: animation `all_frames` chứa toàn timeline; tag dùng tên `tag_<tag_id>` ổn định để tránh xung đột tên hoặc đổi reference khi tag đổi tên. Display tag name/ID/frame IDs/source document/revision giữ trong Resource metadata. Mỗi animation FPS=1000, relative duration=duration_ms nguyên, nên thời lượng tuyệt đối đúng cả dải 1–60000 ms khi AnimatedSprite2D speed_scale=1. Kiểm engine thật phát hiện relative duration dưới 0,01 bị clamp; FPS=1/relative seconds làm 1 ms thành 10 ms và đã bị test từ chối. Import format version=1 buộc cache cũ dùng ánh xạ mới khi cập nhật addon. Loop mặc định true, có import option để tắt. AtlasTexture dùng rect full-canvas của từng frame; nearest filtering được đặt trên CanvasItem/project, không đổi PNG pixel. Timebase 1000 không là cam kết render FPS.

Importer validate schema/version/field types, decimal u64 strings không chuyển qua số float, layout/grid/rect/IDs/duration/tag endpoints và giới hạn 64 frame/64 tag, 8192/cạnh/64 MiB RGBA/64 KiB metadata trước allocation hoặc publication. Chỉ nhận image `sheet.png` cạnh manifest trong `res://`; không nhận path tùy ý, script hoặc resource từ JSON. Đọc PNG header và giới hạn encoded bytes 128 MiB trước decoder; Image RGBA8 được nhúng vào ImageTexture trong SpriteFrames native, không dùng PNG importer defaults nên không mipmaps/alpha border fix/premultiply/3D compression. JSON revision luôn đổi khi Roko sửa pixel; phải copy cả manifest và PNG rồi reimport, PNG-only edits ngoài Roko không tự invalidation resource. Lỗi validation/decode trả ERR_FILE_CORRUPT trước ResourceSaver nên giữ resource cũ; lỗi IO thuộc pipeline cache Godot, không giả cam kết atomic filesystem riêng. ResourceLoader không mở đường dẫn do metadata tùy ý chỉ định.

## Workflow và cập nhật

Cài addon vào `res://addons/roko_importer`, bật plugin. Xuất bundle mới từ Roko vào staging riêng; copy PNG và manifest (đổi extension) vào thư mục asset trong Godot. Reimport dùng cùng path `.rokosheet` nên scene tiếp tục reference resource đó. Khi cập nhật thay cả PNG và manifest lúc editor đóng, mở lại rồi chọn resource/click Reimport; harness gọi EditorFileSystem.reimport_files thật. File copy giữ timestamp đã từng khiến scan tự động giữ cache cũ, nên explicit Reimport là bước hợp đồng, không suy mở editor là đã cập nhật. Không quảng bá hai file copy độc lập là atomic. Bundle staging export của Roko vẫn atomic theo 0029. Không sửa đè bundle đích đã tồn tại trong Roko để vượt policy.

## Tiêu chí nghiệm thu

- Tạo animation fixture qua MCP process stdio thật, lưu project và xuất bundle; sửa pixel/duration/tag rồi xuất bundle mới, không gọi IO/core ngoài session trong adapter Roko.
- Godot thật import/serialize/load SpriteFrames; so frame order/atlas rect/duration/tag/metadata và exact RGBA sau texture import. Headless không thay bằng chứng render/playback.
- Chạy AnimatedSprite2D trong cửa sổ thật: timing bằng frame_changed/clock, tag range/loop, transparency checkerboard/integer zoom và reimport thay pixel/timing nhưng giữ resource path. GPU screenshot có tolerance riêng, source/texture pixels vẫn exact.
- Failure tests: schema/version/type/layout/oversized/path/duplicate IDs/tags/corrupt PNG, giữ output cũ khi importer validation fail. Không coi demo hoặc JSON parse đơn thuần là engine integration.
- Baseline Rust/PowerShell vẫn chạy; Godot tests chạy bằng engine thật, ghi version/hash/command/artifact. Chỉ đóng gate từ bằng chứng hiện tại, không suy mọi phiên bản engine hoặc export platform đã đạt.

Nguồn API: [EditorImportPlugin](https://docs.godotengine.org/en/stable/classes/class_editorimportplugin.html), [SpriteFrames duration](https://docs.godotengine.org/en/stable/classes/class_spriteframes.html). Godot version dùng nghiệm thu được pin trong hồ sơ kết quả, không thêm engine binary vào Git.
