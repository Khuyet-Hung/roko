# 0012 — Nghiệm thu GPU/presentation trên Windows

Ngày: 2026-12-08. Trạng thái: đã đo GPU/DWM bằng ETW thật; input-to-photon, candidate IME và tablet còn chưa nghiệm thu.

## Phạm vi và hợp đồng

Verification dùng PresentMon console portable 2.6.1, không thêm crate/dependency/runtime instrumentation vào sản phẩm. Lọc PID cửa sổ desktop release/root riêng; bounded capture bằng timed, session name riêng, không dừng ETW session khác. Lượt probe tắt track input; run-2 bật mặc định để kiểm tra metric input có dữ liệu hay không. Lưu binary hash, launch arguments, raw CSV, workload và summary mới; không ghi đè evidence. Công cụ ngoài nằm trong `.local/tools`, không phân phối cùng Roko.

Script tổng hợp thuộc `scripts/`, chỉ đọc CSV process đã chọn, kiểm tra schema/identity và số liệu; thiếu/NA phải được đếm riêng, không đổi thành 0. Không lấy khoảng cách giữa present khi app idle làm FPS của animation. Frame timings từ ETW không tự gắn với document revision hoặc chứng minh màu/pixel; việc đó vẫn do session preview/render tests và artifact evidence. Không gán tên input-to-photon cho callback CPU hoặc tổng MCP preview.

Nghiệm thu cần capture process thật với GPU/display data có sample counts và giới hạn rõ ràng, parser từ chối dữ liệu sai và output cũ, workload hoàn tất/cleanup sạch và không đổi raster. Không có dữ liệu thật thì giữ chưa kiểm chứng.

## Công cụ và quyền

Binary từ [release chính thức](https://github.com/GameTechDev/PresentMon/releases/tag/v2.6.1), SHA256 `809C339627136CB618B1C702A330045614D90BED42A9A4C74F0D817D8142845A` khớp digest metadata GitHub; Authenticode Valid, Intel Corporation. Không dùng MSI/service. [CLI và metric của đúng tag](https://github.com/GameTechDev/PresentMon/blob/v2.6.1/README-ConsoleApplication.md) là nguồn đối chiếu schema và cách hiểu số liệu.

Probe không elevated đã thất bại exit 6, access denied khi tạo trace; không phải test GPU thành công. Người dùng đồng ý mở PresentMon qua UAC; chỉ collector được chạy RunAs, không đổi membership Performance Log Users hoặc thiết lập bảo mật. Không điều khiển hộp thoại UAC bằng automation.

Đọc ngôn ngữ Windows: en-US có `0409:00000409`, vi không có InputMethodTips; chưa có East Asian IME candidate để thử. Người dùng xác nhận hiện không có tablet/bút. Chưa thêm ngôn ngữ vì chưa nhận xác nhận phần này. Windows IME candidate và tablet vẫn chưa nghiệm thu.

## Timeline và tổng hợp

`measure-desktop.ps1` thêm `desktop_process_id`, `qpc_frequency` và string `started_qpc`/`finished_qpc` trong mỗi case; đây là field bổ sung cho report schema 1, không đổi protocol hoặc command sản phẩm. Các mốc bao gồm tạo document/layer, warmup, edit và ba preview; kết thúc trước ghi PNG, hold/settle và cleanup. Stopwatch.GetTimestamp trên Windows dùng cùng QPC clock với PresentMon --qpc_time.

`summarize-presentation.ps1` nhận CapturePath, DesktopProcessId, OutputPath và WorkloadPath tùy chọn. Hỗ trợ CSV --v2_metrics --qpc_time của binary đã kiểm chứng. Giới hạn 16 MiB/100000 row, kiểm tra cột bắt buộc, đúng process name/PID, QPC nguyên dương, duration finite không âm và invariant culture. NA được đếm unavailable riêng, không phải 0; metric toàn NA có count 0 và median/p95/max null. Output CreateNew, không ghi đè. Không đọc token hoặc raster.

Khi có workload, yêu cầu đủ bốn case, đúng PID/frequency, failure=null và target/job cleanup hết. Window phải tăng, không overlap và nằm trong khoảng QPC capture. Phân nhóm row theo CPUStartQPC trong [started_qpc,finished_qpc); không gắn row với revision hoặc khẳng định GPU làm đúng snapshot cuối. Không tự suy từ interval idle hoặc DisplayedTime sang FPS. DisplayLatency của PresentMon dựa trên frame start, có thể bao gồm pacing/idle; khác Desktop::ui callback, owner commit latency và thời điểm photon đo bằng thiết bị.

`test-presentation-summary.ps1` tạo fixture riêng để kiểm tra parser: số 0/NA, p95 nearest-rank, toàn bộ input NA, locale fr-FR, sai PID/app/schema/QPC, file trống/cắt, metric âm/NaN/Infinity/rác/rỗng, output cũ, grouping QPC và coverage/failure workload. Fixture parser không được coi là bằng chứng GPU thật. Artifact validation ở `.local/presentation-evidence/parser-validation`.

`scripts/check.ps1` chạy parser validation này sau PowerShell syntax/no-comment check, trước baseline Cargo để phát hiện regression của công cụ tổng hợp.

## Phép đo thật

Windows/DX12/Intel UHD Graphics, display 125%, binary release từ 0011 SHA256 `5225F47BDC4CDDA403FB22EF6EF9B9AB7E36D420AD73C81807C072766DBBEB6D`. Không build/test trong cửa sổ thu dữ liệu. Người dùng vẫn mở các chương trình khác; foreground có thể thay đổi, không phải máy benchmark cô lập. Cả hai run dùng cửa sổ/root mới, cùng harness bốn workload. Cửa sổ được activate bằng computer-use trước chạy harness.

Probe: PID 4456, --no_track_input, 90 giây sau delay 5. CSV có 1585 row, một swapchain, toàn bộ Composed: Flip; 1510 row có DisplayedTime và 75 NA. GPUBusy median/p95 2.3112/3.5587 ms, GPUTime p95 8.6015 ms, DisplayLatency median/p95 52.6329/135.4411 ms. Bao gồm nhiều idle và chưa có marker case nên không quy các số này cho case 1024/16. Workload đủ bốn case và cleanup sạch. Giữ raw probe thay vì chỉ chọn run-2.

Run-2: PID 12400, session ETW riêng, delay 10 rồi timed 90; collector exit 0 ghi `capture-exit.json`. Có 1597 row, một swapchain, tất cả Composed: Flip; 1596 DisplayedTime hợp lệ, một NA. Toàn capture: GPUBusy median/p95 2.0409/3.2839 ms, GPUTime p95 7.6447 ms, DisplayLatency median/p95 52.6928/135.0510 ms. Chỉ subset dưới đây nằm trong window workload; phần còn lại là chờ, settle, cleanup và tương tác UI/idle.

| Canvas/layer | Row trong case | Displayed | GPUBusy median/p95 ms | GPUTime p95 ms | DisplayLatency median/p95 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| 32×32/1 | 16 | 16 | 2.1220 / 2.7531 | 7.6837 | 46.9112 / 132.4188 |
| 256×256/8 | 18 | 18 | 2.6530 / 3.0370 | 8.0307 | 50.8016 / 127.0493 |
| 1024×1024/1 | 38 | 38 | 2.9609 / 3.4512 | 8.2809 | 53.5045 / 134.3062 |
| 1024×1024/16 | 56 | 56 | 2.7365 / 3.4285 | 8.1928 | 41.7992 / 134.2750 |

Sample nhỏ, gồm cả callback khi tạo layer và chờ preview; không phải benchmark continuous animation. Composed: Flip là đường compositing qua DWM; ETW không chứng minh monitor scanout/response hoặc photon timing. Không thu optical measurement, không instrument app-frame start và không có counter event loss trong CSV này; exit 0 không chứng minh không mất ETW event.

Run-2 bật input tracking mặc định. Sau workload đã click Eraser rồi Pencil trong cửa sổ rỗng, screenshot xác nhận đổi công cụ. Lần click đầu thiếu geometry đã thất bại trước action; đã activate/observe mới rồi retry thành công. AllInputToPhotonLatency và ClickToPhotonLatency đều 1597 NA, không có sample số; giữ chưa kiểm chứng, không thay bằng DisplayLatency hoặc CPU callback. Chưa xác định nguyên nhân thiếu input data, không quy lỗi cho Roko/driver nếu chưa có bằng chứng.

## Raster, lifecycle và evidence

Workload run-2 đủ bốn case, failure=null, unfinished_target=null, unfinished_jobs rỗng, không transport retry. Bốn PNG SHA256 khớp 0011, lưu `png-verification.json`. Các thao tác UI sau cleanup không sửa document. Hai cửa sổ kiểm thử được đóng sạch; không thay phiên native/cấu hình Codex hoặc file của người dùng.

Raw ở `.local/presentation-evidence/probe/` và `run-2/`: CSV, summary, launch receipt, workload, PNG; run-2 thêm capture-exit receipt. Raw run-2 SHA256 `D82B3D3468A33801B3BEFB4841998FF0696754C665E645624FA3D1DF124F665B`, workload SHA256 `5FF052B872F77AE63ABE7A7B68EFD5195659AB4B509F53462F86408C190795DB`, summary SHA256 `8E3937F030BDCDA603A1A5E997E7A10C883F30CAF70DB8A8A216E333E59073DF`.

Đã có bằng chứng GPU/presentation ETW trong giới hạn trên; M3 vẫn chưa hoàn tất vì Windows IME candidate, tablet và input-to-photon chưa được nghiệm thu. Không thêm tính năng animation/M4 hoặc bỏ tiêu chí để chuyển milestone.

Kiểm chứng cuối: doctor đạt; check.ps1 đạt với parser regression validation mới, fmt, Clippy -D warnings, 117 Rust tests (một benchmark timing ignored), policy 101 Rust files và PowerShell syntax/no-comment. Log ở `.local/presentation-evidence/baseline-final.txt`; git diff --check đạt. Không thay Rust/toolchain/dependency hoặc commit thay người dùng.
