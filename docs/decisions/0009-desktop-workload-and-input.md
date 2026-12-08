# 0009 — Workload desktop và nhập liệu M3d

Ngày: 2026-12-08. Trạng thái: baseline debug/release và nhập liệu đã kiểm chứng. M3 còn tiêu chí thiết bị và độ trễ hiển thị.

## Phương pháp đo

scripts/measure-desktop.ps1 dùng MCP stdio thật, sidecar --connect tới một cửa sổ desktop riêng có session rỗng. Không dùng phiên native đang giữ document kiểm thử hoặc đổi cấu hình roko_editor. Script kiểm tra mode attached và documents rỗng trước khi tạo dữ liệu; cần cung cấp đúng PID desktop cùng descriptor. Không đọc/log token. ArgumentList truyền đường dẫn nguyên dạng, không thực thi chuỗi command do MCP cung cấp.

Bốn workload theo thứ tự: 32×32/1 layer, 256×256/8 layer, 1024×1024/1 layer, 1024×1024/16 layer. Layer được fill màu khác nhau với alpha 96 để composite phải đọc đủ stack. Mỗi case có một preview warmup, 12 atomic one-pixel edits cách nhau 25 ms, ba preview PNG. Số đo edit ack là từ serialize request đến parse response trong PowerShell, bao gồm stdio/IPC/owner. Preview-ready gồm start job, poll mỗi 20 ms, CPU render, encode PNG và JSON/image transport. Cleanup forget job và close document chạy sau cửa sổ đo; DOCUMENT_BUSY được thử lại bằng request ID mới sau lỗi xác định, không replay mutation có outcome chưa rõ.

Working set được lấy từ process desktop sau mỗi RPC; sampled peak có thể bỏ lỡ spike giữa các sample. PeakWorkingSet64 là high-water của toàn lifetime process Windows, tích lũy qua các case; không coi là peak riêng từng case hoặc Linux RSS. Private bytes và CPU time của desktop cũng được lưu. Report chứa raw samples, binary SHA256, profile do caller chỉ định, logical processors và lỗi/target/job chưa cleanup nếu có. P95 dùng nearest rank với sample nhỏ, chưa phải SLA. Script không đo GPU FPS, frame CPU hoặc input-to-photon latency.

Report nằm ở .local/performance-evidence, không commit file runtime. Chạy ./scripts/check-scripts.ps1 trước khi đo. Không đặt ngưỡng pass/fail theo con số tự chọn để coi milestone hoàn thành.

## Debug baseline trước sửa trạng thái preview

Windows, 4 logical processors, DX12, display 125%; desktop/sidecar debug. Cửa sổ 1024×1024/16 layer đã được quan sát thật. Các chương trình người dùng khác vẫn mở; đây là phép đo local, không phải máy benchmark cô lập. Report debug/desktop-benchmark.json lưu hash binary đã đo.

| Canvas / layers | Edit ack median ms | Edit ack p95 ms | Preview median ms | Sampled desktop WS MiB |
| --- | ---: | ---: | ---: | ---: |
| 32×32 / 1 | 2.64 | 6.65 | 13.96 | 333.96 |
| 256×256 / 8 | 2.58 | 4.39 | 177.44 | 343.48 |
| 1024×1024 / 1 | 3.82 | 8.57 | 746.64 | 366.29 |
| 1024×1024 / 16 | 3.65 | 19.12 | 3523.03 | 493.83 |

Lifetime peak cuối 495.79 MiB. Preview canvas lớn cần baseline release trước khi quyết định tối ưu. Không suy ra tốc độ GPU hoặc thời gian nhìn thấy ảnh từ thời gian MCP.

## Race preview phát hiện từ workload

AI commit giữa lúc UI đọc metadata và gửi StartPreview có thể làm owner từ chối preview cũ với STALE_REVISION. Trước sửa, UI giữ thông báo lỗi đó ngay cả khi đã lấy preview mới thành công. requests.rs nay chỉ xử lý STALE_REVISION, UNKNOWN_DOCUMENT và STALE_DOCUMENT của StartPreview bằng yêu cầu snapshot rồi lên lịch preview theo version mới, giữ nguyên status trước đó. Không tự gửi lại edit hoặc đổi revision đích của mutation. Các lỗi stale của thao tác sửa vẫn được hiển thị và kiểm tra bằng test cũ.

Test regression dùng owner thật: AI sửa sau snapshot cũ, preview cũ bị từ chối thật, controller refresh và nhận đúng pixel/version mới, không thay status hoặc tạo thêm revision. Không giả GatewayError để tuyên bố chạy qua owner.

## Nhập liệu

UniKeyNT đang chạy trên máy. Computer Use gửi từng phím a, s, n, h vào trường Name trong New pixel document ở cửa sổ debug: quan sát a → á → án → ánh qua accessibility và screenshot. Không dùng type_text hoặc set_value cho phép thử Telex này. Đã hủy dialog sau kiểm tra, không tạo document ngoài ý muốn hoặc đổi thiết lập input hệ điều hành. Đây là kiểm chứng UniKey Telex, chưa phải Windows IME candidate window hoặc mọi bộ gõ.

Hai test egui headless bổ sung dùng ImeEvent::Preedit/Commit và cancel rỗng, xác nhận Unicode đúng, không duplicate candidate/commit và không submit document command. Test focus text field xác nhận E không chuyển eraser, arrow không pan, Ctrl+Z không undo document, Ctrl+N không mở document và Ctrl+S không tạo file job. Các test dùng production Editor::shortcuts và egui TextEdit; không coi là bằng chứng OS IME hoặc GPU. Texture delta được clear trong helper không GPU.

111 test workspace đạt, gồm ba test mới; fmt/Clippy warnings-as-errors/policy 95 Rust file và parser/no-comment PowerShell đạt. Không thêm dependency hoặc exception file-size. Không phát hiện HID có tên pen/stylus/digitizer/tablet trong lần dò, chưa kết luận mọi thiết bị đều vắng mặt. Chưa thử tablet/pressure, Windows IME candidate UI, GPU/input-to-photon latency hoặc nền tảng khác.

Môi trường đã đọc trực tiếp: rustc 1.100.1 / x86_64-pc-windows-msvc, Intel UHD Graphics, driver 30.0.100.9864. Không dùng thông tin model GPU để suy ra kết quả trên driver hoặc máy khác.

Release run đầu có đủ bốn case và raw samples, nhưng cleanup sau hold 30 giây trả OUTCOME_UNKNOWN; report release/desktop-benchmark.json giữ failure và unfinished target, không coi run này hoàn tất. Đã lưu fixture của riêng benchmark bằng UI rồi đóng cửa sổ. Harness nay retry đúng nguyên envelope một lần trên cùng sidecar/client/session khi gặp OUTCOME_UNKNOWN và ghi transport_retries; thời gian measured RPC gồm cả hai attempt nếu xảy ra trong cửa sổ đo. Retry thất bại vẫn dừng và giữ lỗi, không tạo owner khác hoặc cấp request ID mới cho outcome chưa rõ.

Cửa sổ release cũng làm lộ StartPreview trễ sau khi AI đóng document, báo UNKNOWN_DOCUMENT. Guard nền được mở rộng cho document đã đóng/generation cũ; test qua owner thật bao phủ edit, close, reopen cùng ID/generation mới và xác nhận mutation lỗi vẫn hiển thị. Hai race dùng chung một quy tắc: snapshot lại metadata, không replay edit hoặc dùng image của generation cũ.

## Release baseline cuối

Build release optimized với thin LTO trong profile dự án, không đổi cấu hình tối ưu. Chỉ chạy phép đo sau khi compiler kết thúc. Report release-final/desktop-benchmark.json có failure=null, đủ bốn case/12 edit samples/3 preview samples mỗi case, target/job chưa cleanup rỗng. Script hash và hai binary hash được ghi trong report; desktop SHA256 DE73BD0FB5FB156305A632DFE0E59745FE98F2E485F24A027A2A480B198FA1CE.

| Canvas / layers | Edit ack median ms | Edit ack p95 ms | Preview median ms | Sampled desktop WS MiB |
| --- | ---: | ---: | ---: | ---: |
| 32×32 / 1 | 1.86 | 6.48 | 12.42 | 317.54 |
| 256×256 / 8 | 2.51 | 6.78 | 96.29 | 327.61 |
| 1024×1024 / 1 | 2.47 | 13.49 | 292.59 | 348.70 |
| 1024×1024 / 16 | 1.74 | 5.25 | 2085.04 | 480.46 |

Lifetime peak cuối 484.77 MiB. Run release trước có preview 1024×1024/16 layer median 1687.60 ms; ghi nhận cả hai, không chọn run nhanh hơn làm kết luận. Sample ít và máy không cô lập, chưa dùng để cam kết SLA hoặc công bố tỷ lệ tối ưu giữa debug/release.

Sau hold 30 giây, transport_retries có một entry OUTCOME_UNKNOWN cho close request 115, retry nguyên envelope trên cùng sidecar/client/session thành công. Script không tăng business request ID cho retry này. Document đã đóng, không có lỗi cuối. Đây là bằng chứng chạy thật của nhánh retry/cleanup bổ sung.

Đã xem cửa sổ release khi đang hiển thị 1024×1024/16 layer revision 28: trạng thái Ready, đổi Pencil → Eraser phản hồi trên screenshot. Sau cleanup: Documents rỗng, Ready vẫn giữ. Không đo thời gian giữa phím và photon bằng quan sát này. Đã đóng cửa sổ kiểm thử sau khi hết document; phiên native debug đang dùng được giữ nguyên, không cập nhật cấu hình hay restart hộ người dùng.

Mỗi case lưu PNG và SHA256 sau cửa sổ preview latency. System.Drawing decoder độc lập đọc đủ bốn ảnh final: đúng kích thước; case một layer đúng RGBA của pixel đã sửa và chưa sửa. Hash cả bốn PNG khớp run release trước, bản sửa UI không làm đổi raster. Không chỉ dựa vào MIME hoặc metadata để kết luận ảnh đúng.

Trạng thái cuối: 111 test workspace, fmt, Clippy -D warnings, policy 95 Rust files và PowerShell parser/no-comment đều đạt. Chỉ còn tài liệu/script thay đổi sau lần baseline cuối, script mới đã được chạy đủ workflow. Native hiện còn chạy binary debug trước sửa; executable release mới ở .local/target-m3a-check/release/roko-desktop.exe. Phép đo không chứng minh bản chạy cũ đã được thay thế. Tablet, Windows IME candidate UI và phép đo frame/input-to-photon vẫn chưa đạt điều kiện kiểm chứng; M3 chưa đánh dấu hoàn tất.
