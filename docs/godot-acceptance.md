# Gate Roko → Godot SpriteFrames

Ngày 2026-12-12. Người dùng chọn Godot. Đã tìm thấy `tongmonmanager/game/project.godot` dùng 4.7/.NET/GL Compatibility, Godot 4.7.2 .NET và SDK portable trong `.tools` của project đó. Chỉ đọc cấu hình/dùng executable; không sửa hoặc mở project game hiện có. Toàn bộ fixture/cache/output nằm trong `.local/godot-evidence` của Roko.

## Hợp đồng đã triển khai

Addon ở `tools/godot/addons/roko_importer`, quyết định [0031](decisions/0031-godot-spriteframes-import.md). Metadata neutral v1 được copy nguyên byte từ `sheet.json` sang `sheet.rokosheet` cạnh PNG trong Godot project. EditorImportPlugin tạo SpriteFrames native với atlas RGBA8 embedded; animation `all_frames` và `tag_<id>`, FPS=1000 và relative duration bằng integer milliseconds. Engine test biên phát hiện min relative duration=0,01; ánh xạ cũ FPS=1 làm 1 ms thành 10 ms nên đã sửa, thêm test serialize/load cả 1 ms và 60000 ms cùng one-shot option. Import format version=1 invalidates cache ánh xạ cũ. Label tag/source IDs/revision giữ metadata; không chuyển u64 string sang float. Loop là import option của Godot. Không đổi `.roko` v4, sáu tool MCP, session/export contract hoặc dependency Rust.

Copy cả PNG/manifest khi editor đóng rồi explicit Reimport trên cùng resource path. Đã quan sát copy giữ mtime khiến scan tự động giữ cache v1; harness và hướng dẫn dùng EditorFileSystem.reimport_files/Reimport thật, không xóa cache hoặc giả rằng mở lại editor luôn đủ. Tag đổi tên/phạm vi vẫn dùng `tag_5`, scene reference không đổi path.

## Bằng chứng dữ liệu và transport

Fixture tạo qua Roko MCP executable/process stdio thật, initialize 2025-11-25/discovery sáu tool, request IDs tăng, Save/Export/Preview/Poll/Forget qua session. Canvas 16×16/two layers/three sparse frame IDs [1,4,9], durations [100,250,50], tag walk ID 5/range 4–9; gồm alpha 0/128/255 và overlap. V2 đổi frame 4 green→yellow, duration 250→180 ms, tag label `bước` và range 1–9. Có `.roko` nguồn, bundle, PNG preview và transcript cho mỗi revision.

Godot 4.7.2 .NET build `ed1daf0bf001b61586d9930840f2f1394092c079`, console executable SHA256 `2445d009a5e0474fc7064b9767100e9d2c09521890ac5625476bfb81cf03f2d4`. Đặt DOTNET_ROOT/PATH riêng cho process và cache vào workspace, không thay PATH toàn máy hoặc build game C#.

Godot 4.7.2 standard cũng chạy cùng kiểm tra thành công. Portable tải từ godotengine/godot-builds, kiểm SHA512 archive theo SHA512-SUMS chính thức: `83decd58fdf67b9d657958a1ae6bf1929c20785315a81effe245874cdc57acb709bf868e00778a96984338c1b29dafdb453c6847747694621c6ecf5da2259993`; executable SHA256 `ab1824f85bfd8e0e4128182c000c4003a3e042245b2967848d089b2a04b22424`. Bản standard là runtime CI, không thêm Godot binary vào Git.

Hai vòng Godot editor import/reimport + resource deserialize kiểm tổng 1536 pixel exact, atlas rect/order, duration, stable IDs/tag range/label/source revision và loop. Oracle RGBA được Python PNG CRC/zlib/unfilter độc lập giải mã từ Roko preview, không lấy từ Godot importer. Failure paths gồm schema/version/path/duplicate ID/fractional rect/duration/range/endpoint/type/u64 overflow/corrupt PNG, ERR_FILE_CORRUPT trước publication giữ resource bytes cũ. Negative test chạy trong editor context thật; các ERROR `Roko import:` trong log đó là expected rejection, không phải success giả. Harness vẫn thất bại khi gặp GDScript error dù engine exit 0.

Reports ban đầu `.local/godot-evidence/e2e-final/report.json` (.NET) và `standard-4.7.2/report.json`; sau sửa timebase, báo cáo cuối ở `dotnet-millisecond/report.json` và `millisecond-timebase/report.json` đều đạt cả revision 1/2 và test serialize/load biên duration. Import/verify logs, source projects/bundles/transcripts được giữ cùng thư mục. Lượt đầu chạy negative test ngoài editor bị engine từ chối, và một lượt wrapper bị cp1252 khi in dấu mũi tên; cả hai trả failure và đã sửa đúng ngữ cảnh/output ASCII trước lần đạt.

## Render và playback

Godot 4.7.2 chạy scene AnimatedSprite2D bằng OpenGL 3.3 Compatibility trên Intel UHD Graphics driver 30.0.100.9864. Engine chụp viewport 960×640, all_frames và tag_5 trên checkerboard, nearest zoom 16×, pause tại source frame 4. Python so đủ 131072 render pixels hai sprite với oracle straight-alpha source-over/checkerboard: sai số kênh tối đa 0, tolerance cho GPU là 1. Source/texture pixels vẫn yêu cầu exact.

12 frame_changed transitions, bỏ ba warm-up, clock tolerance cố định 50 ms; lượt report hiện tại đạt với max error 39,368 ms. Đây là phần mềm/quantization scheduling, không phải FPS hay optical timing SLA. Có một lượt background không đạt: expected 100 ms, observed 48,628 ms (vượt ngưỡng 50 ms bởi 1,372 ms). Không đổi duration dữ liệu hoặc nới tolerance để che lượt đó; không kết luận độ trễ playback ổn định trên mọi máy từ mẫu nhỏ. Pixel oracle và metadata không bị ảnh hưởng.

Evidence render ban đầu ở `.local/godot-evidence/e2e-final/project/{runtime-report.json,runtime-capture.png,render-verification.json}`. Viewport PNG đã được xem và đối chiếu bằng byte. Native OpenGL window còn black cả khi foreground, trong khi viewport capture có pixel đúng; không dùng khung đen làm bằng chứng hiển thị. Người dùng cho phép foreground Godot, Cua-driver xác nhận cửa sổ backend `opengl3_angle` đã hiển thị đúng, dùng ANGLE/OpenGL ES 3.0 → Direct3D11 trên cùng Intel UHD. Không đổi cấu hình renderer của project game.

Lượt native cuối sau sửa timebase 1 ms: `.local/godot-evidence/millisecond-timebase/project/{runtime-report.json,runtime-capture.png,render-verification.json,native-angle.png}`. Hai sprite native, tag `bước`, timing PASS, checkerboard và nearest 16× đã được xem qua cửa sổ thật. So 131072 pixels: max error 0/tolerance 1. 12 transitions, bỏ ba warm-up, max clock error 13,696 ms trong ngưỡng cố định 50 ms. Đây là evidence riêng cho backend ANGLE, không nâng thành cam kết OpenGL direct hoặc mọi driver đã đạt. Không tuyên bố đã thao tác Import dock bằng tay từ headless tests.

## Baseline, package và CI

Doctor đạt Rust 1.100.1/MSVC/SDK/fmt/Clippy. Baseline đầy đủ ngoài sandbox: 269 pass/0 fail/1 ignored, policy 215 Rust file/comment/size/dependency, PowerShell parser/fmt/Clippy đạt; `.local/checks/096fd565cc494168ada0a7e9ba98ca51/{stdout,stderr}.log`. Policy Godot ghi path/status/tested version và checker từ chối module sai vị trí hoặc không có implementation/test entry points. Package riêng chỉ gồm addon + README/manifest, không đưa fixture/test plugin vào game.

CI thêm Godot 4.7.2 thật trên Windows/Ubuntu: verify checksum runtime, build MCP executable, chạy import/reimport và upload evidence. [Run 48838519713](https://github.com/Khuyet-Hung/roko/actions/runs/48838519713) cho source `6035224db0d93e7e2036c07e456066a0f0505dbe`: cả năm job đều success. Godot Windows job 150171755125 và Ubuntu job 150171755248 đạt, gồm cả test 1 ms/60000 ms sau sửa; workspace Windows 150171755172, Ubuntu 150171754649 và portable-smoke 150178625199 cũng đạt. Evidence artifacts: `godot-integration-windows-latest` 16552735629, `godot-integration-ubuntu-latest` 16552695614; portable artifact `roko-windows-x64` 16552482405. Run 48836337232 trước đó kiểm bản đầu; không dùng kết quả cũ để chứng minh bản sửa boundary.

Addon ZIP v0.1.1: `.local/godot-package-0.1.1/roko-godot-importer.zip`, SHA256 `cde3574879e484ead4df5f89eea7d6a6ec4b10ad7c26dee1572b9d9968acc898`. Đã đối chiếu checksum manifest từng payload, chỉ có addon/README/manifest, không chứa test plugin hoặc engine binary.

Serena: initial/config/memories, overview/body/references và sửa symbol-scoped Rust policy; GDScript/Python được đọc/sửa theo file vì language server là Rust. RTK dùng Git/Cargo/rg; `rtk ls` không chạy vì thiếu `ls` trên PATH Windows, fallback liệt kê Get-ChildItem có phạm vi. Godot CLI/raw logs không có filter RTK phù hợp. Không đổi quyền filesystem, không tắt check hoặc coi viewport/JSON/mock đơn thuần là toàn bộ nghiệm thu engine.
