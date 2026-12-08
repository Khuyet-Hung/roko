# 0016 — Vùng hình chữ nhật

Ngày 2026-12-08. Phạm vi: đợt M4 chọn vùng và tô/xóa cả vùng; chưa phải selection mask cho pencil/flood fill, transform, clipboard hoặc selection được lưu trong project.

Đợt tiếp [0017](0017-rectangle-mask.md) đã thêm mask cho Pencil/Eraser/flood Fill và thay semantics: vùng hoàn tất giữ qua tool/revision, vẫn bỏ khi đổi document/generation/layer. Phần dưới ghi hợp đồng và bằng chứng của đợt 0016 tại thời điểm nghiệm thu.

roko-ui sở hữu vùng tạm theo Version và layer ID. R chọn Rectangle, kéo từ pixel đầu tới pixel cuối, gồm cả hai đầu và chuẩn hóa thành Rect có cạnh phải/dưới không bao gồm. Click tạo vùng 1×1; kéo ngược hợp lệ; kéo ra ngoài giới hạn tại pixel biên canvas. Esc/deselect hủy vùng; đổi Version/document/generation/layer hủy vùng để tránh dùng nhầm dữ liệu cũ. Mất focus hoặc đổi tool trong lúc kéo hủy gesture. Chọn vùng không sửa revision/history hoặc dirty state. Đổi tool sau khi chọn bỏ vùng, vì chưa triển khai brush mask.

Fill region thay toàn vùng bằng RGBA8 hiện tại; Clear region thay bằng [0,0,0,0], bao gồm hidden RGB. Cả hai gửi một Action::Edit/Command::WritePixels qua session, pin Version/layer của vùng; lỗi giữ nguyên document/history, không tự retry stale. Một lần undo/redo cho cả vùng. UI chỉ tạo payload màu đồng nhất, không đọc raster hay tự apply. Giới hạn canvas/batch/history hiện có giữ nguyên, không đổi dependency hoặc project v1.

MCP dùng roko_edit batch/write_pixels với rect và pixels.encoding=solid hiện có để thực hiện cùng thao tác vùng. Không thêm tool hoặc state selection dùng chung giữa client; mỗi client chỉ gửi rectangle cụ thể. Lệnh vùng cùng màu vẫn là edit theo hợp đồng WritePixels, không có semantics no-op của flood Fill.

Nghiệm thu: kéo hai hướng/1 pixel/clamp biên, Esc/focus/tool/target invalidation, chọn không dirty, tô/xóa đúng pixel kể cả alpha/RGB ẩn, undo/redo, stale. UI thật ở integer zoom/pan/display 125%, export khớp fixture độc lập; baseline dự án đạt. Ghi bằng chứng sau kiểm tra.

## Kết quả ngày 2026-12-08

Đã triển khai trong canvas/selection.rs, tool/shortcut/panel của roko-ui. Bốn test mới kiểm tra drag ngược, rect/biên/1×1, focus/layer/stale, exact preview và một undo/redo, mapping zoom 1/12/13/64 tại DPI 1/1.25/2 với pan. Test text focus có thêm R. doctor đạt; scripts/check.ps1 đạt policy, parser, fmt, Clippy và 138 test, một benchmark opt-in ignored. Log .local/region-check.log; không đổi dependency, giới hạn hoặc format.

Desktop debug DX12/display 125% mở fixture 32×32 revision 4. R và drag ngược tạo Region 8,10 kích thước 5×6, revision vẫn 4 và không dirty. Fill region lên revision 5; UI save/export khớp từng pixel trong 1024 pixel độc lập qua System.Drawing, gồm vùng ngoài giữ nguyên và pixel hidden RGB được thay. Ctrl+Z/Shift+Ctrl+Z thực tế lên revision 6/7; kết quả vùng phục hồi. Tăng zoom 12→13 và pan Right, chọn 1×1 tại 10,10 rồi Clear region lên revision 8. PNG chỉ khác đúng pixel này so với ảnh đã tô; raw RGBA trong project cũng là 0,0,0,0. Chọn lại rồi Esc bỏ vùng, revision vẫn 8 và không dirty.

PNG cuối từ UI và MCP attached preview cùng SHA256 F9B104531868477D0DEE5D2BD14D784A12DAD96298638178D9E76BAD5A75902F; ảnh tô vùng trước clear có hash CB63276811B85FEFE6405D53305FDEDDA64B390FE51F5F85BFD4793472EB54E3. Evidence .local/region-evidence và .local/desktop-evidence/rectangle-transcript.json. MCP dùng schema/batch hiện có, không thêm protocol cần nghiệm thu mới. Chưa có mask cho brush/flood Fill, clipboard/transform hoặc selection lưu trong project; đây chưa hoàn thành toàn bộ selection của M4.
