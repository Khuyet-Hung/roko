# 0007 — Desktop pixel editor M3c

Trạng thái: M3c đã triển khai và kiểm chứng local Windows; M3d còn lại. Ngày: 2026-12-08.

Kích hoạt apps/roko-desktop, roko-ui và roko-tools. Desktop dùng eframe/egui 0.38 với backend wgpu, default/system fonts, clipboard và accessibility; xác nhận toolchain/API bằng build thực tế trước khi coi lựa chọn hoàn tất. Không đưa GPU hoặc egui vào core/session. UI không phụ thuộc core trực tiếp: tools tạo Command, UI gửi Action qua GatewayHandle.

Desktop giữ GatewayHost và BridgeHost trong process cửa sổ, dùng root bắt buộc có thật. Công bố đường dẫn descriptor private qua panel MCP và stdout launcher, không công bố token. Sidecar --connect vào owner này. Không khởi động host process thứ hai hoặc thay cấu hình native hiện tại. M3c không tự chứng minh native Codex attached/M3d.

Owner bổ sung event ring 256 metadata changes, sequence u64 tăng sau create/edit/undo/redo/close/open commit. Replay/lỗi/query không thêm event. Cursor hết ring trả RESYNC_REQUIRED; snapshot lấy metadata/cursor atomically để UI hồi phục. Không có pixel trong event. Poll job status/settled cùng lượt owner. Event counter cạn từ chối trước commit, không wrap. Core/project format và giới hạn dữ liệu giữ nguyên.

UI controller dùng try_send/try_receive và request_repaint_after, không receive blocking trên frame. Một mutation đang chờ cho UI; các query/job UI được theo dõi có giới hạn. File và preview chạy worker/session hiện có. Chỉ poll job do UI tạo; AI tự poll job của AI. UI cleanup settled job qua Forget dùng cùng namespace UI request. Preview giữ Version; chỉ upload/display khi trùng version hiện tại, bỏ ảnh cũ sau thay đổi hoặc chuyển document. Coalesce refresh để không tạo preview mỗi frame.

Canvas lưu zoom nguyên 1..64 theo physical display pixel/document pixel; egui point đổi qua pixels_per_point. Origin snap physical pixel. Screen-to-document dùng floor, cạnh phải/dưới exclusive. Zoom quanh con trỏ, pan bằng nút giữa; thao tác ngoài canvas không bị clip thành pixel biên. Checkerboard và nearest texture chỉ thuộc preview. Không thay document pixel để zoom hoặc hiển thị nền.

Pencil/eraser là exact replace RGBA8. Stroke pin Version/layer/color lúc bắt đầu, nối Bresenham giữa sample trong canvas, ngắt segment khi ra ngoài. Tối đa 65536 pixel/stroke và 128 row-run commands/batch; vượt giới hạn hủy toàn gesture với lỗi, không chia thành nhiều undo nhóm. Run chỉ ghi pixel đã chạm, không fill bounding rectangle làm mất pixel khác. Eraser ghi [0,0,0,0]. Một stroke commit thành một batch/undo group khi thả chuột. AI đổi revision giữa gesture làm UI bỏ overlay và báo xung đột; không tự rebase. Overlay không phải document copy.

M3c gồm new/open/save/export qua root relative path, chọn document, pencil/eraser/màu/layer và shared undo/redo. Chưa có fill/selection/frame/timeline/rig/VFX. UI chỉ hiện các điều khiển đã thực thi, không tab giả. Lỗi file/counter/busy/stale phải hiện thông báo, không báo đã lưu trước khi poll trả thành công. Đóng cửa sổ cần xác nhận nếu còn document chưa được lưu từ UI; save snapshot cũ không đánh dấu revision mới sạch. Project mở từ AI chưa biết dirty state cũng không tự coi là sạch. Không có autosave/recovery ở mốc này.

Nghiệm thu: test pixel run/line/eraser/limits; tọa độ ở zoom/pan/DPI/boundary; event replay/overflow/resync; controller asynchronous, stale preview/stroke, job cleanup và file result; baseline workspace. Chạy cửa sổ thật trên Windows, kiểm tra screenshot checkerboard/transparency/integer zoom, input pencil/eraser/layer/undo, AI IPC sửa đúng canvas, xử lý lỗi và đóng. Ghi rõ DPI/IME/thiết bị nào thực sự đã thử. Không suy ra UI performance hoặc mỹ thuật chỉ từ compilation/test headless.

API nguồn: [eframe](https://docs.rs/eframe/0.38.0/eframe/), [NativeOptions](https://docs.rs/eframe/0.38.0/eframe/struct.NativeOptions.html). Không thêm inspection HTTP server hoặc generic execution để kiểm tra ứng dụng.

## Quyết định sau build và runtime check

eframe/egui 0.38.0 và wgpu 30.0.2 đã build/link trên Rust 1.100.1. Windows mặc định chỉ chọn DX12 trong wgpu, giữ nguyên validation; WGPU_BACKEND có thể override để chẩn đoán. Dò toàn bộ backend mặc định đã gây access violation trước khi có cửa sổ trên máy này; chọn DX12 chạy được. Chưa xác định module driver gây crash, không khẳng định Vulkan hoặc font cụ thể là nguyên nhân. Không suy ra tương thích mọi GPU/nền tảng từ phép thử này.

Origin snap physical pixel; mapping dùng f64 với snap sai số chuyển point/DPI trong 0.001 physical pixel quanh số nguyên, rồi floor. Unit test có 100/125/150/200%; cửa sổ thực tế thử ở 125%. Wheel đọc raw MouseWheel events để một event không bị smooth tail làm tăng zoom qua nhiều frame. Pan có thêm phím mũi tên; test UI đã thử arrow pan, chưa thử middle drag bằng thiết bị thật.

Event feed hiện vào UI qua local GatewayHandle, Snapshot/Changes atomic, không gắn UI/GPU type vào session. Wire feed qua IPC vẫn là phần tích hợp tiếp theo; sáu MCP tool không tự quảng bá thêm resource/tool chưa có. Không bỏ tiêu chí native attached và các phần M3d còn lại khi đánh dấu M3c.

## Bằng chứng runtime đã thu

Computer-use trên cửa sổ Roko thật: New 32×32/default layer; drag pencil tăng revision một lần; Ctrl+Z/Ctrl+Shift+Z hoàn tác/phục hồi cả stroke; E + eraser mở khoảng trong đường vẽ; tạo/chọn layer tên Unicode “Ánh sáng”, chọn palette và vẽ layer đó. UI Save/Export thành công sau poll, mở lại .roko giữ cả layer/hình/revision; history không được serialize theo format v1. Mở trùng báo lỗi, không báo success hoặc thay document. Đã đóng document sạch và cửa sổ exit 0.

scripts/verify-desktop-mcp.ps1 launch sidecar --connect rồi dùng JSON-RPC stdio thật (initialize 2025-11-25). Trước probe đọc đúng document UI ở revision 7; gửi batch 3×3 xanh ở layer trên làm GUI hiện vùng xanh và revision 8. Preview PNG image content và export cùng revision có SHA256 bằng nhau. UI export project.png cũng có hash C08BEB330DC98F991B14B0E0D7570D2FE1CAB7146B2F20250FA9C69C3F689EC7; sau open/zoom 12→13/pan/grid vẫn cùng hash. Đã xem canvas/checkerboard và ảnh PNG thật, không suy ra rendering từ compile.

Fixture project/PNG nằm riêng trong .local/desktop-smoke; transcript/preview ở .local/desktop-evidence/before-ai-* và after-ai-*. Chúng là verification assets, không phải production startup flow. Không có ảnh/sprite được thêm tự động vào document người dùng. Test egui headless chỉ kiểm tra input/state qua owner thật; texture deltas được clear trong helper không GPU, không dùng kết quả này làm bằng chứng visual.

Chưa kiểm chứng native Codex attached, IME composition (Unicode value nhập qua accessibility đã thử), tablet/pressure, OS monitor DPI khác, UI latency/peak RSS, hosted CI/Linux, generic IPC change feed. Không có autosave/recovery, timeline/frame, fill/selection/VFX/rig trong bản này.

## Baseline cuối

104 test toàn workspace đạt trên Windows, 13 test mới M3c: 3 stroke, 4 event/gateway, 6 UI controller/viewport/input. Format, Clippy warnings-as-errors, policy 91 Rust file và parser/no-comment PowerShell đều đạt. Không có exception file-size hoặc dependency boundary mới. Test pointer gesture dùng egui input thật với owner thread: AI commit giữa press/release chỉ giữ revision AI, overlay bị hủy và không gửi lại stroke theo revision mới.

Chạy ./scripts/check.ps1 với CARGO_TARGET_DIR=.local/target-m3a-check ngoài sandbox để giữ DACL user/SYSTEM nguyên vẹn và không ghi đè MCP EXE native đang chạy. Baseline kiểm chứng headless/attached SDK subprocess và legacy transport song song với các module UI mới; native config hiện tại không bị đổi. Application GUI đã đóng sạch sau kiểm tra, fixture .roko/.png còn lại để review.
