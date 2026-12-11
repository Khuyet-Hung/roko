# Milestone và điều kiện nghiệm thu

M4 ngày 2026-12-11 đã hoàn tất chức năng, nghiệm thu local Windows và hosted CI Windows/Ubuntu. Baseline M4 257 pass/0 fail/1 ignored; remote run 48821387027 cho SHA 5b21fb5 đạt cả hai nền tảng. Xem [bảng nghiệm thu M4](m4-acceptance.md). M5 theo [0030](decisions/0030-recovery-and-release-verification.md) là công việc tiếp nối.

Gate engine ngày 2026-12-12: Godot 4.7.2 SpriteFrames import/reimport đã đạt qua MCP stdio thật, .NET và standard engine, Godot CI Windows/Ubuntu và native ANGLE/Direct3D11. Pixel/timing/tag/transparency, biên duration 1–60000 ms và stable resource path được kiểm; baseline mới 269 pass/0 fail/1 ignored. Xem [nghiệm thu Godot](godot-acceptance.md). Chưa triển khai VFX M6 hoặc tự sửa project game hiện có.

## Quy tắc thực hiện

Thực hiện theo thứ tự phụ thuộc, không xây UI/MCP truy cập storage trước khi có session owner chung. Tác vụ nằm trong phạm vi đã thống nhất được triển khai trực tiếp. Thay đổi kiến trúc được ghi thành quyết định có thể review, không tự động tạo thêm vòng xin phép.

Không coi scaffolding, test mock hoặc ảnh demo là tính năng hoàn chỉnh. Khi một điều kiện chưa đạt, giữ trạng thái đang làm/chưa kiểm chứng và ghi rõ phần còn lại. Không xóa tiêu chí, nới check hoặc thêm trả về thành công giả để chuyển milestone.

| Mốc | Phạm vi | Điều kiện nghiệm thu | Trạng thái |
| --- | --- | --- | --- |
| M0 | Rust + MSVC/SDK | Build/link/run thật, toolchain cố định | Đã kiểm chứng local Windows |
| M1 | Document core + persistence + CLI | Pixel chính xác; atomic batch; revision; undo/redo; save/load và PNG | Đã triển khai; 24 test core/render/IO sau bổ sung snapshot M2a |
| A0 | Phạm vi + cấu trúc + quy tắc code | Module ownership; policy thực thi; bỏ comment viết tay; giữ hành vi M1 | Đã kiểm chứng local Windows: 23 test sản phẩm + 4 test policy; PNG/project demo không đổi byte |
| M2a | roko-session | Một owner, ID phiên/document, revision, dedupe theo request, job/cancel; CLI dùng session | Đã kiểm chứng local Windows: 27 test session; baseline tổng 55 test, format/Clippy/policy đạt; demo project/PNG giữ nguyên byte |
| M2b | MCP headless | Client thật: đọc → sửa → preview → undo → export; retry, stale write và lỗi payload | Đã kiểm chứng local Windows bằng SDK client/process stdio thật: protocol 2026-07-28 và legacy 2025-11-25; baseline 67 test tại M2b; người dùng xác nhận native headless và M3d có native attached/resources theo 0008 |
| M3 | Desktop và MCP cùng phiên | Canvas/input/panel; cùng document owner; reconnect IPC; sửa tay/AI nhất quán | M3a/M3b/M3c đạt local Windows; GUI DX12 ở DPI 125%, MCP sửa đúng canvas. M3d native Codex attached/resources, UI undo/native redo và PNG cùng hash đã kiểm chứng. Baseline 117 test, một benchmark ignored, policy 101 Rust file/fmt/Clippy đạt. UniKey/egui IME và Windows Japanese candidate/preedit/commit/cancel thật đạt (0014). Workload/CPU profiling/tối ưu preview theo 0009–0011, case 1024×1024/16 layer preview median 219.95 ms. GPU/DWM ETW theo 0012; input vật lý F9 theo 0013 có all-input median/p95 68.4910/72.7942 ms (1554 mẫu), click 71.2169/80.8832 ms (65 mẫu), là software estimate. Còn tablet (người dùng hiện không có) và full hardware/optical photon timing |
| M4 | Pixel/animation MVP | Pencil/eraser/fill/selection, palette, frame/cel/timing, onion skin, tag, spritesheet | Chức năng và nghiệm thu local Windows đạt ngày 2026-12-11 (0015–0029), gồm clipboard/flip/rotate/resize và native Shift/Esc/preview khi giữ chuột. UI/MCP dùng shared session; project v4 đọc v1–v3; PNG/project/spritesheet đúng pixel/metadata. Baseline 257 pass, 0 fail, 1 benchmark ignored; policy 206 Rust file/fmt/Clippy/parser đạt. Hosted CI Windows/Ubuntu đạt ở run 48821387027; M4 hoàn tất phạm vi đã chốt. Không suy ra engine import hoặc M3d/M5 đã đạt. Xem [nghiệm thu M4](m4-acceptance.md) |
| M5 | Độ tin cậy cho công việc | Autosave/recovery, fixture định dạng, workload bộ nhớ/độ trễ, đóng gói và smoke trên máy sạch | Đã triển khai autosave/recovery, golden v1–v4, workload release và portable ZIP; baseline 268 pass/0 fail/1 ignored, GUI crash/recovery đúng pixel. Hosted Windows/Ubuntu và portable smoke trên Windows runner mới đều đạt ở run 48826390830; xem m5-acceptance.md |
| M6 | VFX 2D | Seed tái lập, emitter/curve, preview, bake flipbook và test import engine đã chọn | Giai đoạn sau |
| M7 | Rig 2D | Bone/attachment, clip; mesh/weight/IK theo đợt; chọn bake hay runtime trước khi triển khai export | Giai đoạn sau |
| M8 | Vẽ tranh mở rộng | Storage canvas lớn, pressure/brush, quản lý màu và workload kiểm chứng | Giai đoạn sau |

## Gate trước khi mở rộng

Cập nhật native M2b ngày 2026-12-08: người dùng xác nhận kết nối Codex và workflow thành công; chưa thu transcript native trong lần làm việc này. Chi tiết đợt M3 và tiêu chí lỗi/reconnect ở [quyết định 0005](decisions/0005-desktop-session-bridge.md).

- Trước session/MCP: chốt semantics request ID, dedupe lifetime, document identity và lỗi concurrency. Không thêm model chat hoặc API key làm điều kiện cho MCP server.
- Trước desktop/MCP chung: chọn IPC có xác thực phiên và kiểm tra reconnect; không cho hai process tự giữ hai mutable document cùng danh nghĩa.
- Trước frame animation/canvas lớn: thiết kế storage và history cho workload mới, không chỉ nhân dense buffer cho mọi frame.
- Trước thay project format: lưu fixture v1 có expected metadata/pixels, xác định đọc tương thích hoặc migration; test mất dữ liệu và lỗi ghi.
- Trước GPU: giữ CPU reference để kiểm tra màu/alpha; ghi dung sai và backend. Đo trước khi công bố mục tiêu hiệu năng.
- Trước phát hành: nghiệm thu luồng sử dụng thật, recovery và export/import engine đã chọn; hosted CI và các nền tảng chưa chạy phải được ghi rõ.

## Hồ sơ hoàn thành mỗi thay đổi

Ghi module đã sửa, hợp đồng/tính năng đạt được, bằng chứng kiểm tra, giới hạn còn lại và quyết định mới nếu có. Quy mô giai đoạn sau không được tính là đã hoàn thành từ số thư mục hoặc số dòng code.
