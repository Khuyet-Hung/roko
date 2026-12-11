# Roko Windows portable

Giải nén ZIP vào thư mục có quyền ghi. Chạy `pwsh -File ./start-roko.ps1`; root mặc định là `projects` bên cạnh executable. Có thể truyền `-Root <thư mục đã chọn>`. Không cần Rust/Cargo để chạy. Windows x64, backend DX12 và driver đồ họa tương thích vẫn là điều kiện của desktop.

Autosave mặc định 30 giây, tối đa một checkpoint job. Dùng nút **Recovery snapshots** để mở bản phục hồi rồi Save ra đường dẫn dự án mong muốn; snapshot không tự ghi đè project gốc. Dữ liệu sau checkpoint gần nhất có thể mất nếu crash. Snapshot giữ frame/cel/timing, palette/tag và pixel, không giữ undo/replay cache/đường dẫn Save trước đó. File phục hồi nằm trong `<root>/.roko-recovery/`, trần 128 file/1 GiB; lỗi/quota hiện trong thanh trạng thái, bản cũ được giữ. Sau khi lưu file cần giữ, có thể dọn thư mục này khi Roko đã đóng.

`SHA256SUMS.txt` kiểm tra toàn bộ payload; `build.json` ghi SHA nguồn, trạng thái dirty, toolchain và target. Chạy `pwsh -File ./smoke-package.ps1` để xác minh checksum, CLI save/open/export PNG và MCP stdio thật trong root mới. Smoke này không thay thế GUI, tablet, optical timing hoặc thử import engine.

Gói là bản kiểm thử portable chưa ký số, chưa có installer/updater. Chỉ xác nhận máy sạch khi đã có run/evidence trên môi trường độc lập; smoke trên máy phát triển không chứng minh điều đó.
