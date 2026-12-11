# Gate Roko → Godot SpriteFrames

Ngày 2026-12-12. Người dùng chọn Godot. Đã tìm thấy `tongmonmanager/game/project.godot` dùng 4.7/.NET/GL Compatibility, Godot 4.7.2 .NET và SDK portable trong `.tools` của project đó. Chỉ đọc cấu hình/dùng executable; không sửa hoặc mở project game hiện có. Toàn bộ fixture/cache/output nằm trong `.local/godot-evidence` của Roko.

## Hợp đồng đã triển khai

Addon ở `tools/godot/addons/roko_importer`, quyết định [0031](decisions/0031-godot-spriteframes-import.md). Metadata neutral v1 được copy nguyên byte từ `sheet.json` sang `sheet.rokosheet` cạnh PNG trong Godot project. EditorImportPlugin tạo SpriteFrames native với atlas RGBA8 embedded; animation `all_frames` và `tag_<id>`, FPS=1 và duration theo milliseconds/1000. Label tag/source IDs/revision giữ metadata; không chuyển u64 string sang float. Loop là import option của Godot. Không đổi `.roko` v4, sáu tool MCP, session/export contract hoặc dependency Rust.

Copy cả PNG/manifest khi editor đóng rồi explicit Reimport trên cùng resource path. Đã quan sát copy giữ mtime khiến scan tự động giữ cache v1; harness và hướng dẫn dùng EditorFileSystem.reimport_files/Reimport thật, không xóa cache hoặc giả rằng mở lại editor luôn đủ. Tag đổi tên/phạm vi vẫn dùng `tag_5`, scene reference không đổi path.

## Bằng chứng dữ liệu và transport

Fixture tạo qua Roko MCP executable/process stdio thật, initialize 2025-11-25/discovery sáu tool, request IDs tăng, Save/Export/Preview/Poll/Forget qua session. Canvas 16×16/two layers/three sparse frame IDs [1,4,9], durations [100,250,50], tag walk ID 5/range 4–9; gồm alpha 0/128/255 và overlap. V2 đổi frame 4 green→yellow, duration 250→180 ms, tag label `bước` và range 1–9. Có `.roko` nguồn, bundle, PNG preview và transcript cho mỗi revision.

Godot 4.7.2 .NET build `ed1daf0bf001b61586d9930840f2f1394092c079`, console executable SHA256 `2445d009a5e0474fc7064b9767100e9d2c09521890ac5625476bfb81cf03f2d4`. Đặt DOTNET_ROOT/PATH riêng cho process và cache vào workspace, không thay PATH toàn máy hoặc build game C#.

Godot 4.7.2 standard cũng chạy cùng kiểm tra thành công. Portable tải từ godotengine/godot-builds, kiểm SHA512 archive theo SHA512-SUMS chính thức: `83decd58fdf67b9d657958a1ae6bf1929c20785315a81effe245874cdc57acb709bf868e00778a96984338c1b29dafdb453c6847747694621c6ecf5da2259993`; executable SHA256 `ab1824f85bfd8e0e4128182c000c4003a3e042245b2967848d089b2a04b22424`. Bản standard là runtime CI, không thêm Godot binary vào Git.

Hai vòng Godot editor import/reimport + resource deserialize kiểm tổng 1536 pixel exact, atlas rect/order, duration, stable IDs/tag range/label/source revision và loop. Oracle RGBA được Python PNG CRC/zlib/unfilter độc lập giải mã từ Roko preview, không lấy từ Godot importer. Failure paths gồm schema/version/path/duplicate ID/fractional rect/duration/range/endpoint/type/u64 overflow/corrupt PNG, ERR_FILE_CORRUPT trước publication giữ resource bytes cũ. Negative test chạy trong editor context thật; các ERROR `Roko import:` trong log đó là expected rejection, không phải success giả. Harness vẫn thất bại khi gặp GDScript error dù engine exit 0.

Reports `.local/godot-evidence/e2e-final/report.json` (.NET) và `standard-4.7.2/report.json`; import/verify logs, source projects/bundles/transcripts được giữ cùng thư mục. Lượt đầu chạy negative test ngoài editor bị engine từ chối, và một lượt wrapper bị cp1252 khi in dấu mũi tên; cả hai trả failure và đã sửa đúng ngữ cảnh/output ASCII trước lần đạt.

## Render và playback

Godot 4.7.2 chạy scene AnimatedSprite2D bằng OpenGL 3.3 Compatibility trên Intel UHD Graphics driver 30.0.100.9864. Engine chụp viewport 960×640, all_frames và tag_5 trên checkerboard, nearest zoom 16×, pause tại source frame 4. Python so đủ 131072 render pixels hai sprite với oracle straight-alpha source-over/checkerboard: sai số kênh tối đa 0, tolerance cho GPU là 1. Source/texture pixels vẫn yêu cầu exact.

12 frame_changed transitions, bỏ ba warm-up, clock tolerance cố định 50 ms; lượt report hiện tại đạt với max error 39,368 ms. Đây là phần mềm/quantization scheduling, không phải FPS hay optical timing SLA. Có một lượt background không đạt: expected 100 ms, observed 48,628 ms (vượt ngưỡng 50 ms bởi 1,372 ms). Không đổi duration dữ liệu hoặc nới tolerance để che lượt đó; không kết luận độ trễ playback ổn định trên mọi máy từ mẫu nhỏ. Pixel oracle và metadata không bị ảnh hưởng.

Evidence render ở `.local/godot-evidence/e2e-final/project/{runtime-report.json,runtime-capture.png,render-verification.json}`. Viewport PNG đã được xem và đối chiếu bằng byte. Cua-driver có thể khởi động/đọc window nhưng capture background hiện còn black/stale; nghiệm thu hiển thị desktop native riêng đang được kiểm tra, không lấy khung đen làm bằng chứng hình đã hiển thị đúng. Engine viewport render không thay thế khẳng định đã thao tác Import dock bằng tay.

## Baseline, package và CI

Doctor đạt Rust 1.100.1/MSVC/SDK/fmt/Clippy. Baseline đầy đủ ngoài sandbox: 269 pass/0 fail/1 ignored, policy 215 Rust file/comment/size/dependency, PowerShell parser/fmt/Clippy đạt; `.local/checks/096fd565cc494168ada0a7e9ba98ca51/{stdout,stderr}.log`. Policy Godot ghi path/status/tested version và checker từ chối module sai vị trí hoặc không có implementation/test entry points. Package riêng chỉ gồm addon + README/manifest, không đưa fixture/test plugin vào game.

CI thêm Godot 4.7.2 thật trên Windows/Ubuntu: verify checksum runtime, build MCP executable, chạy import/reimport và upload evidence. Hosted run cho thay đổi này còn cần kết quả; cấu hình job chưa phải kết quả CI. Rust baseline/M5 portable smoke hiện có được giữ nguyên.

Serena: initial/config/memories, overview/body/references và sửa symbol-scoped Rust policy; GDScript/Python được đọc/sửa theo file vì language server là Rust. RTK dùng Git/Cargo/rg; `rtk ls` không chạy vì thiếu `ls` trên PATH Windows, fallback liệt kê Get-ChildItem có phạm vi. Godot CLI/raw logs không có filter RTK phù hợp. Không đổi quyền filesystem, không tắt check hoặc coi viewport/JSON/mock đơn thuần là toàn bộ nghiệm thu engine.
