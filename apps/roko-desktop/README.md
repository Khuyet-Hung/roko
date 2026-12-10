# roko-desktop

Trạng thái: active M3c, cửa sổ thật đã chạy trên Windows với wgpu DX12 và display 125%.

Entry point giữ GatewayHost/BridgeHost và Editor trong cùng process. Root bắt buộc tồn tại. UI và MCP attached dùng đúng một session owner. Không có document engine riêng hoặc embedded LLM.

## Chạy

```powershell
New-Item -ItemType Directory -Path .local/workspace -Force
cargo run --locked -p roko-desktop -- --root .local/workspace
```

Bản đã build trong đợt kiểm chứng hiện tại nằm ở .local/target-m3a-check/debug/roko-desktop.exe; chạy với --root <existing-directory>. Không có document demo được tạo tự động.

New tạo canvas và layer đầu. Pencil B, Eraser E, Fill G, palette/color picker, chọn/add layer, undo Ctrl+Z và redo Ctrl+Shift+Z/Ctrl+Y. Fill một click trên layer được chọn, đúng RGBA8 và nối bốn hướng; worker chạy rồi owner commit một undo group. Cancel fill yêu cầu hủy trước commit; stale hiện lỗi và không tự retry. Wheel zoom quanh con trỏ; nút giữa hoặc phím mũi tên pan. Zoom nguyên theo physical pixel, grid tùy chọn. File path trên toolbar là relative trong root; Save dùng .roko, Export PNG đổi đuôi thành .png. Open không nhận bản document ID trùng đang mở. Lỗi được hiện trên status, không giả báo lưu thành công.

Project đã lưu không chứa undo history, theo format v1. Dirty document được đánh dấu *. UI xác nhận trước đóng document/ứng dụng nếu chưa lưu; không có autosave/recovery. Save snapshot cũ không đánh dấu revision mới sạch.

Rectangle R: kéo chọn vùng (gồm hai pixel đầu/cuối), Fill region tô cả vùng bằng màu hiện tại, Clear region xóa RGBA về 0; mỗi thao tác là một undo group. B/E/G giữ vùng và giới hạn Pencil/Eraser/flood Fill bên trong. Esc bỏ chọn. Vùng hoàn tất giữ qua revision, mất khi đổi document/generation/layer, không lưu vào project. Gesture đang kéo vẫn bị hủy khi revision đổi. Chỉ chọn không làm tài liệu dirty. Chi tiết: [0016](../../docs/decisions/0016-rectangle-region.md), [0017](../../docs/decisions/0017-rectangle-mask.md).

Flip horizontal/Flip vertical lật đúng RGBA của layer được chọn trong rectangle, gồm RGB ẩn. Worker tính rồi owner commit thành một undo group; vùng đối xứng là no-op. Cancel operation dùng chung cho Fill/Flip/Rotate. Vùng chọn giữ nguyên sau lật. Chi tiết/bằng chứng: [0018](../../docs/decisions/0018-region-flip.md).

Rotate right 90°/Rotate left 90° xoay vùng trên layer hiện tại, giữ góc trên trái và đổi chiều rộng/cao. Nguồn được xóa rồi đặt pixel đã xoay vào đích, không blend hoặc clip; đích vượt canvas báo lỗi và giữ nguyên tài liệu/vùng chọn. Thành công vùng chọn theo kích thước mới. Undo/redo phục hồi pixel một bước; selection là overlay không có history riêng. Chi tiết: [0021](../../docs/decisions/0021-region-rotate.md).

Roko clipboard: chọn rectangle rồi Copy Ctrl+C hoặc Cut Ctrl+X; ảnh chưa đổi và nguồn hiện viền nét đứt. Click canvas đặt góc trên trái đích, rồi Paste Ctrl+Shift+V. Paste thành công tự bỏ vùng chọn, viền nguồn và marker đích. Copy vẫn giữ clipboard để Paste lại; Cut chỉ xóa nguồn sau khi paste thành công và kết thúc mode. Esc hủy mode, giữ nguồn. Không còn Move region hoặc ô Destination X/Y. Paste thay bytes, kể cả transparent; đích vượt canvas bị từ chối toàn bộ. Cut hỗ trợ chồng vùng, cùng document là một undo group. Clipboard giữ đúng RGBA ẩn giữa document trong cùng phiên, không nhập/xuất raster qua clipboard Windows. Ô chữ vẫn dùng clipboard text bình thường; Ctrl+Shift+V dành cho raster vì backend có thể không gửi Ctrl+V khi clipboard OS rỗng. Undo/redo đổi document, không quay lui clipboard hoặc geometry selection. Xem [0020](../../docs/decisions/0020-deferred-cut.md).

Resize width/height và Resize region thay kích thước vùng chọn, giữ góc trên trái/canvas, nearest-neighbor theo tâm pixel và không pha màu. Nguồn cũ được clear rồi đặt đích; vượt biên bị từ chối toàn bộ. Kích thước nhập mặc định theo vùng, giữ qua revision và reset khi đổi vùng/document/layer hoặc bỏ chọn. Thành công selection theo đích, một undo group; cancel/no-op/stale theo slot pixel job chung. Xem [0022](../../docs/decisions/0022-region-resize.md).

Resize trực tiếp: dùng Rectangle R chọn vùng, kéo một trong bốn ô vuông ở góc rồi thả để áp dụng một bước undo. Góc đối diện giữ cố định; mặc định giữ tỉ lệ, giữ Shift để đổi chiều rộng/cao độc lập. Preview và kích thước hiển thị trong lúc kéo; ảnh có thể cập nhật sau con trỏ khi worker đang tính. Esc trong lúc kéo hủy resize và giữ vùng nguồn; Esc khi không kéo bỏ chọn. Mất focus, đổi tool/layer/document/revision hoặc zoom/pan hủy gesture. Đích dừng trong canvas, không lật khi kéo qua góc đối diện. Width/Height vẫn dùng để nhập chính xác. Xem [0023](../../docs/decisions/0023-resize-handles.md).

## Kết nối AI vào cửa sổ này

Mở AI connection ở panel phải, copy endpoint path. Launch roko-mcp-server --connect <path>. Descriptor/token private trong runtime; chỉ copy đường dẫn, không copy nội dung. Root/owner ở desktop, không chạy sidecar --root để điều khiển cửa sổ này. Cấu hình native headless đang có không tự thay đổi. Endpoint đổi khi khởi động lại desktop; reconnect khi host còn sống dùng resume credential trong sidecar.

Mặc định Windows chỉ chọn DX12 trong wgpu. Dò tất cả backend mặc định từng gây access violation trên máy kiểm chứng; DX12 mở và chạy được. Chưa xác định driver gây crash. Không tắt validation; WGPU_BACKEND vẫn có thể override để chẩn đoán. Nền tảng/GPU khác chưa kiểm chứng.

## Bằng chứng M3c

Đã thao tác cửa sổ thật bằng computer-use: tạo/vẽ/eraser/undo/redo, tên layer Unicode, chọn layer/màu, save/export/open, lỗi mở trùng, wheel zoom 12→13, arrow pan, grid/transparency và đóng sạch exit 0. MCP stdio thật sửa vùng 3×3 trên cùng document, UI lên revision 8; UI export và MCP PNG cùng SHA256. Project mở lại giữ hình/layer/revision; zoom/pan/grid không đổi file PNG.

Fixture riêng tại .local/desktop-smoke, PNG/transcript tại .local/desktop-evidence, ngoài production workflow. scripts/verify-desktop-mcp.ps1 yêu cầu cửa sổ đang mở và document test được tạo từ UI; không thay thế native Codex attached/M3d. IME composition thực, tablet/pressure, DPI monitor khác và performance/UI latency chưa kiểm chứng. Chi tiết: [0007](../../docs/decisions/0007-desktop-pixel-editor.md).

## Đo workload desktop

Dùng cửa sổ riêng, root riêng và session rỗng. Giữ phiên roko_editor native hiện tại khi chạy phép đo. Build release trong target directory riêng nếu EXE debug đang được client giữ mở:

```powershell
$env:CARGO_TARGET_DIR = '.local/target-m3a-check'
cargo build --release --locked --offline -p roko-desktop -p roko-mcp-server
./scripts/measure-desktop.ps1 -Endpoint <descriptor-của-desktop-riêng> -Server .local/target-m3a-check/release/roko-mcp-server.exe -DesktopProcessId <PID-desktop-đó> -OutputDirectory .local/performance-evidence/release -BuildProfile release
```

Script tạo bốn case canvas/layer, warmup rồi lưu raw samples edit ack/preview PNG, sampled working set, process lifetime peak working set và binary hash. Caller phải ghép đúng descriptor và PID. Tạo session desktop mới cho mỗi run; không dùng document đang làm việc. Các phép đo không bao gồm GPU FPS hoặc input-to-photon latency. Khi thất bại, report giữ target/job chưa cleanup để review; không tự khẳng định mutation chưa chạy. Phương pháp, baseline và giới hạn ở [0009](../../docs/decisions/0009-desktop-workload-and-input.md).

Harness retry nguyên envelope một lần khi gặp OUTCOME_UNKNOWN trên cùng sidecar/client/session và ghi transport_retries. Measured RPC gồm thời gian hai attempt; lỗi còn lại vẫn dừng run. PNG từng case được lưu sau cửa sổ đo preview để kiểm chứng độc lập. Release baseline cuối và kiểm tra UniKey nằm ở 0009; native debug hiện tại không được tự thay bằng bản release.

## Profiling CPU của UI

Bật riêng khi cần đo. Parent directory phải tồn tại; đường dẫn report phải là file mới:

```powershell
.local/target-m3a-check/release/roko-desktop.exe --root .local/performance-workspace --profile-output .local/ui-profile-evidence/frames.json
./scripts/summarize-ui-profile.ps1 -ProfilePath .local/ui-profile-evidence/frames.json -OutputPath .local/ui-profile-evidence/summary.json
```

Chạy workload qua descriptor của cửa sổ này, đóng hết document kiểm thử rồi đóng cửa sổ để report được ghi. CPU callback và metadata-frame-to-paint-queue là hai metric riêng; chúng không bao gồm GPU/presentation hoặc input-to-photon. Raw inter-callback gap có cả idle repaint 100 ms. Report giới hạn 20000 frame/4096 observation và ghi dropped/invalidated/pending counts; summary từ chối capture incomplete hoặc vượt cap. Chi tiết ở [0010](../../docs/decisions/0010-ui-frame-profiling.md).

Khi cần xác nhận UI có preview của revision cuối trong từng case, dùng measure-desktop.ps1 -SettleEachCaseSeconds 2. Khoảng chờ nằm ngoài cửa sổ đo MCP. Summary giữ completed_versions, tách CPU callback chờ preview/đã có preview; latency chỉ gồm các version completed. Số callback không đồng nhất với số frame monitor, đặc biệt khi có egui multipass. Báo cáo runtime tại 0010 ghi cả số chậm và nhanh, không chọn một run làm SLA.

## GPU/presentation trên Windows

Đo ngoài sản phẩm bằng PresentMon console portable 2.6.1 đã xác minh checksum/chữ ký, không cài MSI/service. Dùng cửa sổ/root/PID riêng và file CSV mới. Collector cần quyền ETW (lần kiểm chứng dùng UAC do người dùng đồng ý); không tự đổi nhóm quyền hệ điều hành. Chạy collector trước harness, bảo đảm cửa sổ timed capture bao phủ cả bốn case:

```powershell
PresentMon-2.6.1-x64.exe --process_id <PID-desktop-riêng> --output_file <new-capture.csv> --qpc_time --v2_metrics --no_console_stats --no_track_input --session_name RokoPresentation --timed 90 --terminate_after_timed
```

Trong lúc collector chạy, dùng measure-desktop.ps1 như trên; report nay có QPC window của từng case. Đợi collector kết thúc thành công và file CSV đóng trước tổng hợp:

```powershell
./scripts/summarize-presentation.ps1 -CapturePath <capture.csv> -DesktopProcessId <PID-đã-đo> -WorkloadPath <workload/desktop-benchmark.json> -OutputPath <new-summary.json>
```

Summary kiểm tra PID/schema/clock/coverage, đếm NA riêng và không suy FPS từ idle interval. Bỏ --no_track_input chỉ khi cần kiểm tra metric input software; run đã thử có toàn NA, chưa chứng minh input-to-photon. Probe và số liệu GPU/DWM thật, binary hash, quyền chạy và giới hạn nằm ở [0012](../../docs/decisions/0012-windows-presentation-verification.md). Parser fixtures được chạy trong scripts/check.ps1; fixture không thay thế capture thật.

Khi nghiệm thu input, thêm summarize-presentation.ps1 -RequireInputSamples: script từ chối thiếu cột hoặc không có sample số trên displayed row cho cả AllInputToPhotonLatency và ClickToPhotonLatency. Guard không biến software estimate thành photon timing quang học. Cần đối chứng chuột/bàn phím thật vì input từ automation chưa chứng minh cùng chuỗi sự kiện thiết bị của collector; hợp đồng và trạng thái ở [0013](../../docs/decisions/0013-input-timing-control.md).

Lượt người dùng tự bắt đầu bằng F9 đã có input samples hợp lệ theo 0013. Windows Japanese IME preedit/native candidate/commit/cancel đã thử trên cửa sổ thật, field Unicode đúng và document revision không đổi theo [0014](../../docs/decisions/0014-windows-ime-candidate.md). Phạm vi này không thay thế kiểm chứng mọi IME, tablet hoặc optical photon latency.
