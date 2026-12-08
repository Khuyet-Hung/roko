# 0010 — Đo CPU callback và preview readiness của UI

Ngày: 2026-12-08. Trạng thái: implementation, baseline test và release runtime đã kiểm chứng local Windows.

## Hợp đồng đo

Desktop thêm opt-in --profile-output <new-file> sau --root. File được reserve bằng create_new trước khi tạo owner; không ghi đè report có sẵn. Default không tạo profiler hoặc đọc clock từng frame. Không thêm panel kỹ thuật vào luồng vẽ, MCP tool mới hoặc inspection server. Chỉ desktop thêm dependency serde_json đã có trong workspace; lockfile chỉ đổi dependency edge, không đổi phiên bản package. Core/session/bridge và project format giữ nguyên.

CPU callback đo bằng Instant từ đầu Desktop::ui đến cuối xử lý UI, bao gồm controller tick, controls, CPU chuẩn bị texture và enqueue paint của callback. Không bao gồm phần egui tessellation sau callback, GPU execution/presentation, compositor, monitor hoặc OS input pipeline. Inter-callback gap được giữ làm raw data, có cả thời gian idle 100 ms theo lịch repaint; không chuyển nó thành FPS hay dùng thay frame CPU.

roko-ui cung cấp FrameObservation tham chiếu metadata Version và Version của preview thực sự được canvas enqueue trong frame đó. Không expose GPU handle, mutable document, filesystem hoặc rmcp type. Canvas reset cờ painted đầu show; chỉ đặt cờ khi gọi painter.image cho document preview. Texture còn cache khi document mất hoặc generation đổi không được tính là preview của document mới.

Collector lấy mốc đầu callback của frame đầu tiên thấy Version mới. Khi cùng Version được enqueue paint, latency là đến cuối CPU callback đó. Vì timestamp bắt đầu ở đầu callback, số đo gồm cả phần controller tick trước thời điểm metadata được đọc trong callback đầu. Tên metric là metadata_frame_to_paint_queue, không gọi là thời gian owner commit đến màn hình hoặc input-to-photon. Revision bị thay trước khi có preview được đếm invalidated; không gán preview cũ sang revision/generation mới. Thống kê latency chỉ gồm các observation hoàn tất, không đại diện mọi command AI gửi khi coalescing.

## Bộ nhớ và file lifecycle

Capture tối đa 20000 frame samples và 4096 completed observations, vẫn giữ counter tổng/dropped khi đầy. Không giữ pixel, ảnh, token hoặc resume credential. Mỗi sample chỉ có CPU timing, gap và Version metadata. Mọi ghi file diễn ra khi on_exit hoặc Drop, không có I/O trong frame. Report complete=true khi eframe gọi on_exit; Drop thiếu on_exit ghi complete=false nếu còn handle. Process bị kill có thể để file rỗng/chưa hoàn tất; parser phải từ chối dữ liệu thiếu.

scripts/summarize-ui-profile.ps1 đọc report, từ chối capture incomplete/capped hoặc sai count, nhóm theo session/document/generation rồi tính median/p95 nearest-rank/max của callback CPU và completed latency. Output là file mới bằng CreateNew, có hash raw report. Gap idle không được tóm thành FPS. Caller cần xem số sample và invalidated observations trước khi kết luận, không áp SLA tự đặt.

## Kiểm chứng đã có

115 test workspace đạt, gồm bốn test mới. Ba test collector kiểm tra clocks có kiểm soát, idle gap tách CPU, version bị supersede/reopen không nhận credit từ preview cũ, cap/dropped/pending accounting. Test UI dùng egui và owner thật để lấy preview enqueue; sau đó unit-check metadata clear/generation đổi không trả texture cũ. Các test không phải bằng chứng GPU hoặc OS input. Fmt, Clippy -D warnings, policy 98 Rust files và PowerShell parser/no-comment đạt. Không thêm exception kích thước file.

Runtime sẽ dùng cửa sổ release/root riêng với cùng harness 0009; giữ phiên native hiện tại. Report chỉ được tổng hợp sau khi đóng sạch cửa sổ và on_exit ghi xong. Giữ raw samples, benchmark report, binary hashes và điều kiện chạy; không suy ra tốc độ release từ test headless.

## Bằng chứng runtime

Đã build release rồi chạy hai cửa sổ/root riêng qua harness MCP thật, không đổi cấu hình roko_editor hoặc document của phiên native. Mỗi cửa sổ đóng sạch sau khi Documents rỗng/Ready; on_exit ghi report complete=true. CLI từ chối profile file có sẵn và giữ nguyên sentinel; trailing argument sai không tạo file report. Summary từ chối report incomplete, capped và output đã có; hash output cũ giữ nguyên.

Run-1 ghi 1696 callback, 31 metadata observations, 4 completed và 27 invalidated, không drop sample hoặc pending lúc exit. Case 32×32 chỉ completed revision 0 còn trống, không dùng latency đó để kết luận preview của tranh đã vẽ. Báo cáo cũ được giữ nguyên; summary-by-identity.json ghi rõ completed versions.

Để kiểm tra revision cuối, harness thêm -SettleEachCaseSeconds 2: chờ ngoài cửa sổ đo MCP sau mỗi case rồi mới close. Default 0 giữ hành vi cũ. Lượt run-2 có 1828 callback, 26 observed versions, 6 completed và 20 invalidated; không dropped hoặc pending. Đã kiểm tra chính xác revision cuối của cả bốn case trong raw observations (13/20/13/28), không chỉ dựa vào document ID hoặc ảnh cũ.

| Canvas / layers | Callback count | Callback median ms | Callback p95 ms | Callback max ms | Revision cuối | Metadata callback → CPU paint queue ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 32×32 / 1 | 49 | 0.4131 | 0.9676 | 1.5378 | 13 | 134.6344 |
| 256×256 / 8 | 73 | 0.5048 | 1.2769 | 4.1178 | 20 | 526.2623 |
| 1024×1024 / 1 | 95 | 0.4880 | 1.1483 | 6.1284 | 13 | 537.7186 |
| 1024×1024 / 16 | 529 | 0.5057 | 1.0220 | 10.2979 | 28 | 4801.2916 |

Cột latency cuối chỉ có một observation cho mỗi revision cuối; không phải median/p95 đại diện cho mọi edit. Riêng 256×256 có thêm hai revision trung gian completed, được giữ trong raw/summary. Callback CPU trong bảng gồm các callback có document metadata; summary tách callback chờ preview và callback đã enqueue preview. Case 1024×1024/16 layer lúc chờ preview: p95 1.0135 ms. Bucket không có document/khởi tạo có max 40.9587 ms, không gộp vào bảng các case. Không kết luận mọi callback luôn dưới 10 ms.

Run-1 cùng case lớn completed revision 28 sau 2173.9142 ms, run-2 sau 4801.2916 ms. Giữ cả hai thay vì chọn số nhỏ hơn. Các chương trình người dùng khác vẫn chạy và foreground có thể đổi; không khẳng định desktop là cửa sổ foreground độc quyền suốt phép đo. Thời gian callback đo bằng Instant là elapsed wall time trong UI thread, có cả scheduling/preemption; không phải CPU cycles hoặc thời gian GPU. App::ui có thể chạy nhiều pass nên số callback không tương đương số frame được monitor trình bày.

Dữ liệu cho thấy callback và hoàn tất preview là hai thành phần khác nhau: callback ngắn vẫn có thể đi cùng preview readiness nhiều giây khi sửa liên tiếp. Cần profile thêm worker/scheduling/render để quy nguyên nhân và chọn tối ưu; chưa quy lỗi cho GPU hay cam kết input-to-photon từ số liệu này.

Raw run-2: .local/ui-profile-evidence/run-2/frames.json; summary.json và workload/desktop-benchmark.json. Report workload đủ bốn case, failure=null và cleanup hết target/job. Desktop SHA256 5D815D92050A639F4E1FEF255B307AD81BE87A12434E134A628EF3F91F43E88A; raw profile SHA256 nằm trong summary, summary SHA256 5C08A39EA031936EDF16BF443A5E236F8540B35D3077172E8AEE20C3CC303D35. Hash binary thực tế khớp report workload. Cả hai process profiling đã dừng; process native cũ vẫn chạy. Dùng lại Windows/DX12/display 125% và compiler/hardware đã ghi ở 0009.

115 test toàn workspace, fmt/Clippy -D warnings, policy 98 Rust files và parser/no-comment PowerShell đạt. Sau build/test chỉ sửa script tổng hợp/harness và tài liệu; các script được parse và chạy workflow thành công. Không đổi version dependency hoặc nới file-size policy. M3 còn GPU/compositor/input-to-photon measurement, OS IME candidate UI và tablet thực tế; chưa đánh dấu toàn M3 hoàn tất.
