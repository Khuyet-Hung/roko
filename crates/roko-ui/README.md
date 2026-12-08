# roko-ui

Trạng thái: active M3c. egui 0.38; phụ thuộc session/tools, không truy cập core storage, renderer hoặc filesystem trực tiếp.

Editor hiển thị canvas, công cụ màu/pencil/eraser, layer/documents và file controls cho API đã có. Controller chỉ giữ metadata/preview và trạng thái UI, gửi Action qua GatewayHandle; try_send/try_receive trên frame, tối đa 8 pending task, một mutation UI đang chờ. Không dùng receive blocking trong frame. Chỉ poll preview/file job do UI tạo, không tự poll hoặc commit job của AI. Forget sau settled dùng namespace request UI chung.

Snapshot lấy metadata/cursor cùng lượt owner; Changes theo cursor, RESYNC_REQUIRED dẫn tới snapshot mới. Preview chỉ được upload/display khi Version khớp active document. Stroke pin version/layer/color, overlay là chỉ báo gesture, không phải composite document dự đoán. Metadata đổi giữa gesture làm bỏ overlay và đợi release, không rebase. GUI mới không tự tạo fixture hoặc giả thành success khi có lỗi owner/file.

Zoom 1..64 physical pixel/document pixel; origin snap physical pixel, mapping floor và cạnh phải/dưới exclusive. Sai số đổi f32 point/DPI được snap trong 0.001 physical pixel quanh số nguyên trước mapping f64, không clip tọa độ vượt canvas. Nearest texture và checkerboard/grid không thay dữ liệu. Wheel dùng raw event, không dùng smooth tail gây zoom tự tăng nhiều frame.

Code chia controller/requests, editor/panels, canvas/paint và viewport. Test controller chạy owner thread thật; test gesture headless chạy egui input qua core thật và bỏ texture deltas bằng clear vì không có GPU trong test đó. Chỉ kiểm chứng cửa sổ thật mới là bằng chứng rendering; headless input test không thay screenshot/desktop test.

Chưa có timeline/frame/selection/fill/VFX/rig, autosave hoặc benchmark UI. Native Codex attached và IME composition/tablet thuộc nghiệm thu tiếp theo. Hợp đồng/bằng chứng: [0007](../../docs/decisions/0007-desktop-pixel-editor.md).

Baseline M3c: 104 test toàn workspace, fmt/Clippy/no-comment/dependency/file-size policy và parser PowerShell đạt Windows. Sáu test UI có coordinate/DPI, stale preview/write/gesture và save snapshot cũ; test render/input bằng cửa sổ thật là bằng chứng riêng được ghi trong 0007.
