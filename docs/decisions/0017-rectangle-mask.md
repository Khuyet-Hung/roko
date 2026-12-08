# 0017 — Giới hạn công cụ trong vùng chữ nhật

Ngày 2026-12-08. M4 mở rộng vùng tạm của 0016 thành mask cho Pencil/Eraser/flood Fill, không đổi project v1 hoặc dependency.

Vùng đã chọn gắn DocumentRef/generation/layer và giữ qua đổi tool/revision; Esc/deselect hoặc đổi document/layer bỏ vùng. Geometry không phụ thuộc pixel nên revision mới không tự bỏ vùng hoàn tất. Gesture đang kéo vẫn pin Version và bị hủy khi revision đổi. Mọi nét/lệnh pin Version hiện tại và stale vẫn lỗi, không tự rebase. Overlay/selection không tự tăng revision/history hoặc dirty.

roko-tools Stroke hỗ trợ region tùy chọn: Bresenham lọc từng pixel, giữ nguyên mọi byte ngoài region, không chỉ lọc các điểm con trỏ. UI không bắt đầu nét hoặc Fill từ seed ngoài vùng. Một nét vẫn là một batch/history group; giới hạn run/pixel hiện có giữ nguyên. Empty hoặc rect ngoài canvas là INVALID_RECT, không tự clip rect API.

Action::Fill thêm region: Option<Rect>. Bridge/MCP op=fill nhận region tùy chọn {x,y,width,height}; bỏ qua/null giữ hành vi toàn canvas và không thay sáu tool. Worker validates rect và seed nằm trong region trước no-op, chỉ duyệt bốn hướng bên trong region. Invalid region/seed trả job failed INVALID_RECT, stale/cancel/retry/no-op giữ hợp đồng 0015. Đây là mask do caller chỉ định trong từng request, không tạo state selection shared.

Nghiệm thu: stroke chéo/cắt biên/eraser chính xác, flood không thoát vùng kể cả đường vòng ngoài, invalid/overflow/no-op, undo/redo, stale/cancel/replay. Transport MCP thật headless/attached kiểm tra region và malformed input. UI thật đổi R→B/E/G, mask qua nhiều revision, Esc, zoom/pan và PNG so pixel. Baseline dự án phải đạt; kết quả ghi sau nghiệm thu.

## Kết quả ngày 2026-12-08

doctor đạt; scripts/check.ps1 đạt policy 117 Rust file, parser PowerShell, format, Clippy và 144 test; một benchmark opt-in ignored. Sáu test mới gồm ba oracle tools, một luồng UI mask và hai workflow MCP qua process stdio/IPC thật. Các test 0016 đã cập nhật theo semantics giữ geometry qua revision, vẫn bỏ khi đổi layer và từ chối stale write. Log cuối .local/mask-check-final.log. Một lượt test MCP ban đầu chạm JOB_LIMIT do ghép thêm workload vào phiên cũ; đã tách hai workflow mask thành phiên riêng, không đổi budget hoặc check production.

Tools xác nhận stroke chéo chỉ sửa ba pixel trong mask, eraser giữ hidden RGB ngoài mask, flood không thể đi vòng ngoài vùng để nối hai phần, rect rỗng/overflow/vượt biên và seed ngoài vùng đều lỗi trước same-color no-op. UI test giữ mask qua Fill→Eraser→Pencil và nhiều revision, chặn seed ngoài vùng, bỏ mask rồi vẽ ngoài vùng được. Các test mapping zoom/pan/DPI của 0016 tiếp tục đạt.

MCP headless/attached xác nhận schema region tùy chọn và hành vi legacy không region, fill đúng năm pixel, PNG độc lập, undo/redo, exact retry và conflict khi đổi region, invalid region/seed, cancel và stale trước owner poll. Không sửa giới hạn job; mỗi workflow có owner/client riêng. Artifact/transcript tại .local/mask-evidence/headless và attached.

Desktop release DX12/display 125% mở fixture 32×32 revision 4 trong root riêng; cửa sổ debug có sửa đổi chưa lưu của người dùng được giữ nguyên. R kéo ngược tạo region 8,13 kích thước 5×6. Đổi G giữ mask, click tô đúng 30 pixel/revision 5. E kéo từ bên trong qua biên phải chỉ xóa năm pixel/revision 6; B kéo cùng đường chỉ tô lại năm pixel/revision 7. Region vẫn giữ qua tất cả revision/tool. PNG của cả hai bước so độc lập đủ 1024 pixel bằng System.Drawing, không đổi pixel ngoài vùng, biên hoặc lỗ transparent. Click G ngoài mask không đổi revision 7; Esc rồi click cùng điểm tô 453 pixel còn lại/revision 8. Save/export cuối cùng khớp PNG toàn vùng chuẩn của 0015.

Evidence .local/mask-evidence/desktop: erased.png SHA256 7A1F54051FA2959CBEA77C217D86E2529FF99A5F33028658E1E20124C96F9B4A; painted.png F7DF397280FBCAF67B9E2D352EF941F0764ED794F59F98AB44EFE057A90595B0; PNG cuối 02028F7F42D624E7930CAD7A7D270AF72A7D040F9305A634EF5F750D1F6A25CC. Đây là nghiệm thu tính đúng, chưa đo thêm latency/GPU của mask. Chưa có selection transform, clipboard, mask tùy hình hoặc selection lưu project.
