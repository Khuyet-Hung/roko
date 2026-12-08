# 0011 — Đo và tối ưu preview CPU

Ngày: 2026-12-08. Trạng thái: đã triển khai, baseline và desktop release/MCP thật đạt local Windows.

## Phạm vi và nghiệm thu

`roko-render` sở hữu composite RGBA8 source-over trong linear light; `roko-session` giữ snapshot, worker và owner poll như hiện tại. Không đổi command, revision, cancel, project format hoặc protocol. Lỗi vẫn đi qua job/session hiện có; không trả preview cũ cho revision mới.

Đo release riêng composite, PNG encode, launch snapshot/thread và tổng session preview (poll 1 ms) trên bốn workload của 0009. Đây là các lần chạy riêng, không lấy hiệu các median làm thời gian queue chính xác. Benchmark opt-in trong worker tests; không thêm clock hoặc log vào production. Sau khi xác định bottleneck, tối ưu trong module sở hữu, đối chiếu từng byte với công thức cũ và fixture màu/alpha độc lập. Chạy lại desktop/MCP workload và profiling thật; so sánh PNG/hash, kiểm tra ảnh và ghi rõ giới hạn phép đo.

M3 vẫn còn OS IME candidate, tablet và GPU/input-to-photon; thay đổi này không tự hoàn tất M3.

## Kết quả tách stage và lựa chọn

`cargo test --locked --offline --release -p roko-session --lib preview_stage_measurements -- --ignored --nocapture` chạy bốn case, mỗi case một warmup (sample 0) và ba sample được tổng hợp median. Chạy trước rồi sau sửa, không có build đồng thời trong cửa sổ đo. Raw ở `.local/preview-performance-evidence/stages-before.txt` và `stages-after.txt`. Workload là stack fill alpha 96 như 0009 nhưng chưa có 12 pixel edit. Launch gồm validate snapshot và spawn thread; session total gồm launch, worker composite/PNG, scheduling, poll 1 ms và nhận kết quả. Không đo riêng từng queue nội bộ; thread scheduling/timer Windows khiến case nhỏ có nhiễu lớn.

| Canvas/layer | Composite trước ms | Composite sau ms | PNG trước/sau ms | Launch trước/sau ms | Session trước/sau ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| 32×32/1 | 0.2301 | 0.1406 | 0.3465 / 0.3101 | 0.1214 / 0.0876 | 18.6952 / 1.6609 |
| 256×256/8 | 96.7988 | 12.5340 | 1.5328 / 1.5223 | 0.0878 / 0.1191 | 113.6022 / 14.4469 |
| 1024×1024/1 | 316.3226 | 192.3729 | 17.9596 / 23.2156 | 0.0914 / 0.1321 | 350.0582 / 273.3470 |
| 1024×1024/16 | 1511.9993 | 260.8655 | 9.7236 / 15.2431 | 0.0986 / 0.1117 | 1907.4823 / 295.1129 |

Composite chiếm phần lớn case lớn trước sửa; không có bằng chứng PNG hoặc launch là bottleneck chính. Không tối ưu scheduling/job API hoặc kết luận mọi queue đều nhanh chỉ từ bảng này.

`color.rs` khởi tạo một bảng 256 f64 bằng chính công thức decode cũ qua `OnceLock` (2 KiB, lifetime process); composite lấy reference một lần mỗi lần render. Mỗi pixel alpha 0 bỏ bước phối vì không đóng góp màu/alpha; RGB ẩn vẫn giữ trong document. Thứ tự layer, phép nhân/cộng f64, encode sRGB và làm tròn không đổi. Không có dirty cache, approximate LUT encode, GPU hoặc dependency mới. Cùng renderer phục vụ UI preview, MCP preview và PNG export.

Hai test mới: mọi cặp giá trị kênh 0..255/alpha 0..255 trên nền trong suốt có expected RGBA độc lập; stack deterministic hỗn hợp alpha 0/255/partial tới 16 layer đối chiếu byte với compositor công thức cũ trong test. Kiểm tra từng prefix stack, revision, dữ liệu layer và history không bị renderer thay đổi. Các fixture màu overlap và hidden RGB cũ tiếp tục đạt. Benchmark cũng kiểm tra session output version/RGBA/PNG bằng với pipeline trực tiếp, không đặt timing threshold trong test thường.

## Desktop release và MCP thật

Build release desktop/server hoàn tất trước đo; fmt/Clippy và test cũng kết thúc trước workload. Windows/DX12/display 125%, cùng bốn case/12 edit/3 preview như 0009, settle 2 giây như 0010; hold case cuối 30 giây để quan sát. Root/session riêng và không đổi cấu hình MCP native. Các ứng dụng người dùng vẫn mở, foreground có thể đổi; không coi đây là máy benchmark cô lập.

| Canvas/layer | Edit ack median/p95 ms | MCP preview median/p95 ms | Sampled WS MiB | Callback CPU p95 ms | Revision cuối | Metadata → CPU paint queue ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 32×32/1 | 3.1688 / 6.4920 | 18.7363 / 21.7303 | 318.26 | 0.8128 | 13 | 135.2433 |
| 256×256/8 | 2.1384 / 9.0895 | 45.3257 / 58.4655 | 327.89 | 0.7514 | 20 | 287.1373 |
| 1024×1024/1 | 2.2308 / 3.6797 | 143.7540 / 184.1047 | 348.07 | 1.4059 | 13 | 425.8418 |
| 1024×1024/16 | 2.0594 / 3.3207 | 219.9466 / 256.4780 | 476.18 | 1.1268 | 28 | 359.7634 |

Report đủ bốn case, failure=null, unfinished_target=null, unfinished_jobs rỗng. Sau hold có OUTCOME_UNKNOWN ở close request 114; harness retry exact envelope trên cùng sidecar/client/session thành công như 0009. Không bỏ qua lỗi hoặc cấp ID mới cho outcome chưa rõ. Đã xem cửa sổ case lớn revision 28/Ready và chuyển Pencil → Eraser; không sửa canvas trong cửa sổ đo.

So với release-final ở 0009, median MCP preview case lớn từ 2085.04 xuống 219.95 ms trong lượt này (khoảng 9.5 lần). Baseline release khác từng có 1687.60 ms; không biến tỷ lệ một lượt này thành SLA. Case nhỏ 32×32 từ 12.42 lên 18.74 ms, nằm trong vùng mà scheduling/transport/timer có ảnh hưởng đáng kể; không tuyên bố tất cả workload đều nhanh hơn.

Capture hoàn tất: 2575 callback, 25 metadata observations, 8 completed, 17 invalidated, không dropped/pending. Bảy completed thuộc benchmark (gồm đủ revision cuối 13/20/13/28); một thuộc fixture transparency mở sau cleanup. Callback counts từng case 55/54/73/599; hold/idle được tính là callback samples, không quy thành FPS. Latency cuối mỗi case chỉ có một observation. Case lớn từng có 2173.91 và 4801.29 ms ở 0010; lượt mới 359.76 ms không phải input-to-photon/GPU latency hoặc bằng chứng mọi revision đều được paint.

## Pixel và quan sát ảnh

Cả bốn PNG workload có SHA256 giống từng byte với evidence trước tối ưu ở `.local/ui-profile-evidence/run-2/workload/desktop-benchmark.json`. Kết quả so sánh lưu `png-verification.json`. Decoder System.Drawing độc lập đọc đúng kích thước 32/256/1024 và pixel góc đã sửa; các case một layer trả RGBA [0,200,50,128]. Test overlap độc lập vẫn yêu cầu [188,0,187,255].

Sau cleanup, copy fixture `.local/mcp-evidence/sprite.roko` vào root kiểm thử bằng tên `visual-fixture.roko`, mở qua UI production. Quan sát sprite 32×32 revision 3: nền checkerboard, pixel đỏ ở góc, khối xanh và cạnh sắc ở physical integer zoom 12×, display 125%. Không dùng fixture làm chứng minh latency. Đóng sạch cửa sổ với document đã lưu, report complete=true và cửa sổ không còn trong inventory.

## Bằng chứng và trạng thái cuối

`./scripts/doctor.ps1` đạt. `./scripts/check.ps1` đạt ngoài sandbox: 117 test passed, một benchmark timing ignored theo mặc định, policy 101 Rust files, PowerShell parser/no-comment, fmt và Clippy -D warnings. Sáu test renderer cũng đạt release. Clippy từng phát hiện chunks_exact trong test mới; đã sửa sang as_chunks, không allow/disable lint. `git diff --check` đạt. Không thêm dependency, thay giới hạn, bỏ acceptance criteria hoặc commit thay người dùng.

Raw ở `.local/preview-performance-evidence/desktop-1/`: `frames.json`, `summary.json`, `workload/desktop-benchmark.json`, `png-verification.json` và bốn PNG. Baseline log ở thư mục cha `baseline-final.txt`. Desktop SHA256 `5225F47BDC4CDDA403FB22EF6EF9B9AB7E36D420AD73C81807C072766DBBEB6D`; raw profile SHA256 `F132A40408DC185FD9E538CD92E2203FE415A6AC9CFBF9F77044BA43D1D1A16E`; summary SHA256 `002A58746DA82F0E37EF2830AA966828E6FFEAFCD0F980BF205C7A0E45137AFB`.

Preview CPU nhanh hơn rõ ở stack nhiều layer; vẫn còn encode sRGB từng pixel, UI poll/throttle và nhiều revision có thể bị coalesce. Không suy ra cần đổi storage/job API từ phép đo này. M3 vẫn chưa hoàn tất: OS IME candidate/tablet thực tế và GPU/presentation/input-to-photon chưa được nghiệm thu. Hosted CI/Linux không được chạy trong thay đổi này.
