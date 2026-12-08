# 0015 — Fill chính xác qua worker/session

Ngày: 2026-12-08. Trạng thái: Fill đợt đầu M4 đã triển khai và kiểm chứng local Windows; M3 còn nghiệm thu thiết bị như roadmap.

## Phạm vi và quyền sở hữu

Fill trên một layer, tọa độ document nguyên có gốc trên trái, nối bốn hướng, so khớp đúng cả bốn byte RGBA8 của seed. RGB ẩn khi alpha 0 vẫn khác nhau. Không có tolerance, sample merged, selection hoặc animation trong đợt này.

roko-tools tính FillPlan từ snapshot bất biến: một WritePixels trên bounding rectangle, giữ nguyên pixel không thuộc vùng nối. roko-session thêm dependency tools, chạy thuật toán trên worker rồi poll owner mới commit qua cùng helper validated edit. Không thêm dependency vào core hoặc đổi project v1. Thêm cạnh session → tools vào architecture policy; UI vẫn chỉ gửi intent tới session, không đọc layer raster để tự quyết định vùng fill.

## Hợp đồng công khai và failure

Action::Fill { target: Version, layer, x, y, rgba } trả Reply::Job. MCP giữ sáu tool, thêm roko_edit action op=fill, layer_id decimal string, x/y u32, rgba đúng bốn u8. Poll trả kind=filled, version, layer_id, changed_pixels. UI có Fill/G, click một lần để bắt đầu, không lặp theo drag; dùng cùng coordinate mapping hiện tại và chỉ nhận click khi preview đúng Version.

Start kiểm tra session/document/generation/revision và job budget. Layer không tồn tại hoặc seed ngoài canvas làm job failed với MISSING_LAYER/INVALID_RECT. Worker không đổi owner. Poll kiểm tra lại đúng target trước commit, kể cả no-op; AI/UI đã sửa thì failed STALE_REVISION, không rebase/retry mutation. Close khi có job chưa terminal vẫn DOCUMENT_BUSY. Cancel acknowledged trước poll cấm commit; worker có thể chạy nốt rồi cleanup như job hiện có.

Nếu seed đã bằng màu mới: changed_pixels=0, version không đổi, không thêm undo, không xóa redo hoặc phát change event. Fill khác màu là một core batch/undo group và tăng revision đúng một lần. Gateway phát một Updated khi poll commit thành công; replay start/poll sau terminal không tạo commit/event lần hai. Request ID, exact retry, expired và stale semantics giữ nguyên.

Canvas tối đa hiện tại 1024×1024/16 layer không đổi. Worker clone một layer tối đa 4 MiB, stack tối đa 1048576 chỉ số usize (8 MiB trên x64), command bounding rectangle tối đa 4 MiB; không đưa raster vào JSON. Snapshot Arc giữ layer bất biến; đây không phải tile storage hoặc thay giới hạn history. Plan chỉ một command nên không vướng giới hạn 128 command trên hình răng lược.

## Nghiệm thu

Test độc lập vùng nối, lỗ/chéo/biên, hidden RGB/alpha, layer được chọn, no-op, toàn canvas; undo/redo, persistence, retry/conflict/expired, stale trước start và trước poll, cancel trước commit, feed đúng một event. MCP chạy process stdio thật ở headless và attached, kiểm tra schema/discovery, preview PNG và lỗi. Desktop chạy thật Fill/G/click/undo/save/export, ảnh đúng pixel và transparency ở integer zoom. Đo workload canvas lớn trước khi kết luận responsiveness. Selection/palette/frame còn chưa triển khai.

## Bằng chứng ngày 2026-12-08

doctor đạt Rust 1.100.1, MSVC và Windows SDK. scripts/check.ps1 ngoài sandbox đạt policy 111 Rust file, parser PowerShell, format, Clippy và 134 test; một benchmark opt-in vẫn ignored. Có 17 test mới: tools 5, session integration 6 + worker/owner 2, UI 2, MCP transport 2. Oracle vùng nối độc lập kiểm tra 512 mẫu 3×3 với ba seed mỗi mẫu. Worker đã xong nhưng chưa poll vẫn không commit; cancel sau đó và stale do undo đều đã kiểm tra bằng worker thật.

Hai workflow MCP stdio thật headless/attached xác nhận 483 pixel, hidden RGB không bị nhập vùng, undo/redo, preview/export/save/open, no-op, replay/conflict, stale start/poll, cancel, seed/layer/payload sai. Attached dùng process session-host và sidecar riêng qua IPC xác thực; không gọi mock. Artifact/transcript tại .local/fill-evidence/headless và attached. PNG SHA256: 10436D649C82937D57F84A85AADBEE3AE4A0607445ADF627BF8D3E8E5D5738AA.

Desktop debug DX12/display 125% mở fixture 32×32 revision 4. G chọn Fill, click đổi vùng bán trong suốt thành xanh [75,195,255,255] revision 5; Ctrl+Z/Shift+Ctrl+Z về đúng ảnh cũ/mới revision 6/7. Save/export từ UI đạt. System.Drawing giải mã độc lập toàn bộ 1024 pixel và so với fixture định nghĩa theo tọa độ; giữ biên/lỗ, đúng 483 pixel trong vùng. MCP attached đọc revision 7 có PNG cùng SHA256 UI: 02028F7F42D624E7930CAD7A7D270AF72A7D040F9305A634EF5F750D1F6A25CC.

Fill qua MCP trên chính desktop về [200,90,30,128], revision 8, hiện ngay trên checkerboard và PNG bằng headless. Tăng zoom 12→13, pan bằng Right, click Fill lại được 483 pixel/revision 9, save/export vẫn cùng hash xanh của revision 7. Evidence tại .local/fill-evidence/desktop và .local/desktop-evidence/fill-ui-transcript.json. Đây là SDK/stdio attached của tính năng mới, không thay cho bằng chứng native Codex M3d đã có.

Test release maximum_canvas_fill_is_one_bounded_command đo một lần planning 1024×1024 là 48.2907 ms, tạo đúng một command cho 1048576 pixel. Log .local/fill-timing.log; baseline .local/fill-check.log. Số này chỉ là CPU thuật toán trên worker, chưa bao gồm owner commit/compositing/presentation, không phải SLA hoặc input-to-photon. Chưa đo phân phối latency Fill desktop trên canvas lớn. Không có tolerance, merged sampling, selection hoặc pressure; palette/frame/cel/timing/onion skin/tag/spritesheet của M4 vẫn còn.
