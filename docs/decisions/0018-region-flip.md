# 0018 — Lật vùng chọn

Ngày 2026-12-08. Đợt M4 lật ngang/dọc rectangle trên một layer; chưa có rotate, move/resize hoặc clipboard. Không đổi format, dependency hoặc giới hạn canvas/history.

roko-tools sở hữu FlipAxis và flip_region(snapshot, layer, rect, axis), trả FlipPlan với command tùy chọn và changed_pixels. Rect phải không rỗng và nằm trọn canvas, không clip; lỗi INVALID_RECT/MISSING_LAYER. Đảo vị trí đúng RGBA8, kể cả RGB alpha 0, giữ nguyên mọi byte ngoài vùng và layer khác. Tính trên worker, payload tối đa 4 MiB.

Action::Flip pin Version/layer/region/axis, trả job. Poll owner kiểm tra lại Version trước commit, kể cả no-op; một WritePixels qua validated command API tạo đúng một undo group/revision. Đối xứng là no-op, giữ revision/history/redo và không phát Updated. Cancel trước owner commit ngăn sửa; stale lỗi, không tự retry/rebase. Replay/counter/budget giữ hợp đồng session hiện có.

Bridge/MCP roko_edit thêm op=flip, target, layer_id decimal, region={x,y,width,height}, axis=horizontal|vertical. Sáu tool giữ nguyên. Poll output kind=flipped, version/layer_id/region/axis/changed_pixels. UI thêm Flip horizontal/vertical khi có vùng, giữ geometry qua revision. Fill và Flip dùng chung một slot pixel job/cancel trong UI để chặn mutation đồng thời, còn owner vẫn cho AI sửa và reject stale job.

Nghiệm thu: vùng bất đối xứng, alpha/RGB ẩn, layer/outside preservation, 1×1/đối xứng no-op, biên/overflow, undo/redo/save/open, retry/conflict, stale/cancel/event. MCP process stdio headless/attached thật và PNG độc lập; UI thật nút lật, vùng giữ nguyên, undo/redo/export. Baseline bắt buộc; ghi kết quả sau kiểm tra.

## Kết quả ngày 2026-12-08

Đã triển khai tools/flip, session worker/owner, bridge schema/output và hai nút UI. Slot pixel job chung thay tên nội bộ fill_job; cancel/status dùng cho cả Fill/Flip. Không thêm command core, dependency hoặc project format. Fixture host subprocess được dùng chung trong tests/common/host.rs.

doctor và scripts/check.ps1 đạt policy 124 Rust file, parser, format, Clippy và 151 test, một benchmark opt-in ignored. Bảy test mới gồm tools 2, session 2, UI 1, MCP 2. Log .local/flip-check-final.log. Tools dùng hoán vị chỉ số định nghĩa độc lập cho cả hai trục, kiểm tra byte RGBA ẩn, layer khác, biên và undo/redo. Session kiểm tra poll/replay, no-op giữ redo, cancel và stale của cả plan không đổi pixel; file lưu/mở giữ raw RGBA. UI kiểm tra preview/dirty và no-op giữ redo.

Hai workflow MCP chạy process stdio thật headless/attached qua authenticated IPC: schema sáu tool, cả hai axis, preview PNG, save/export/open/raw bytes, replay/conflict, stale trước start/poll, cancel, invalid rect/layer/axis. Attached xác nhận đúng một change event sau commit, replay không thêm event và no-op không tăng cursor. Snapshot/change resources chỉ thuộc attached theo hợp đồng hiện có; test không gọi resource đó trong headless. Artifact/transcript tại .local/flip-evidence/headless và attached.

Desktop debug DX12/display 125% dùng executable/root riêng để giữ các cửa sổ đang mở. Fixture 32×32 revision 4, region 8,8 kích thước 6×6 có pixel hidden RGBA [7,8,9,0] tại 10,10. Flip horizontal lên revision 5, changed_pixels=2, lỗ tới 11,10. Flip vertical lên revision 6, changed_pixels=2, lỗ tới 11,11. System.Drawing so độc lập đủ 1024 pixel của cả hai PNG, giữ alpha 128, biên và mọi pixel ngoài vùng. Vùng chọn vẫn giữ nguyên qua cả hai thao tác.

Ctrl+Z lên revision 7 khôi phục PNG ngang đúng hash; Ctrl+Shift+Z lên revision 8 khôi phục PNG dọc, save/export đúng và raw project giữ [7,8,9,0] tại 11,11. Hiển thị checkerboard/outline được quan sát ở physical integer zoom 12. Evidence .local/flip-evidence/desktop: horizontal.png SHA256 BE91E6A3A6795D0E2FB2DE2D84A3420DE931CB9FA46B3A45C0FCA732040EF018; vertical.png B71DAAA2FADA13FB7730761EBDF31CFF80610DCF8FEF7BEA055CC3742E1CC29D. Không thêm kết luận latency/GPU. Rotate/move/resize, clipboard và selection lưu project chưa triển khai.
