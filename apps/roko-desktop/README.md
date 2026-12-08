# roko-desktop

Trạng thái: active M3c, cửa sổ thật đã chạy trên Windows với wgpu DX12 và display 125%.

Entry point giữ GatewayHost/BridgeHost và Editor trong cùng process. Root bắt buộc tồn tại. UI và MCP attached dùng đúng một session owner. Không có document engine riêng hoặc embedded LLM.

## Chạy

```powershell
New-Item -ItemType Directory -Path .local/workspace -Force
cargo run --locked -p roko-desktop -- --root .local/workspace
```

Bản đã build trong đợt kiểm chứng hiện tại nằm ở .local/target-m3a-check/debug/roko-desktop.exe; chạy với --root <existing-directory>. Không có document demo được tạo tự động.

New tạo canvas và layer đầu. Pencil B, Eraser E, palette/color picker, chọn/add layer, undo Ctrl+Z và redo Ctrl+Shift+Z/Ctrl+Y. Wheel zoom quanh con trỏ; nút giữa hoặc phím mũi tên pan. Zoom nguyên theo physical pixel, grid tùy chọn. File path trên toolbar là relative trong root; Save dùng .roko, Export PNG đổi đuôi thành .png. Open không nhận bản document ID trùng đang mở. Lỗi được hiện trên status, không giả báo lưu thành công.

Project đã lưu không chứa undo history, theo format v1. Dirty document được đánh dấu *. UI xác nhận trước đóng document/ứng dụng nếu chưa lưu; không có autosave/recovery. Save snapshot cũ không đánh dấu revision mới sạch.

## Kết nối AI vào cửa sổ này

Mở AI connection ở panel phải, copy endpoint path. Launch roko-mcp-server --connect <path>. Descriptor/token private trong runtime; chỉ copy đường dẫn, không copy nội dung. Root/owner ở desktop, không chạy sidecar --root để điều khiển cửa sổ này. Cấu hình native headless đang có không tự thay đổi. Endpoint đổi khi khởi động lại desktop; reconnect khi host còn sống dùng resume credential trong sidecar.

Mặc định Windows chỉ chọn DX12 trong wgpu. Dò tất cả backend mặc định từng gây access violation trên máy kiểm chứng; DX12 mở và chạy được. Chưa xác định driver gây crash. Không tắt validation; WGPU_BACKEND vẫn có thể override để chẩn đoán. Nền tảng/GPU khác chưa kiểm chứng.

## Bằng chứng M3c

Đã thao tác cửa sổ thật bằng computer-use: tạo/vẽ/eraser/undo/redo, tên layer Unicode, chọn layer/màu, save/export/open, lỗi mở trùng, wheel zoom 12→13, arrow pan, grid/transparency và đóng sạch exit 0. MCP stdio thật sửa vùng 3×3 trên cùng document, UI lên revision 8; UI export và MCP PNG cùng SHA256. Project mở lại giữ hình/layer/revision; zoom/pan/grid không đổi file PNG.

Fixture riêng tại .local/desktop-smoke, PNG/transcript tại .local/desktop-evidence, ngoài production workflow. scripts/verify-desktop-mcp.ps1 yêu cầu cửa sổ đang mở và document test được tạo từ UI; không thay thế native Codex attached/M3d. IME composition thực, tablet/pressure, DPI monitor khác và performance/UI latency chưa kiểm chứng. Chi tiết: [0007](../../docs/decisions/0007-desktop-pixel-editor.md).
