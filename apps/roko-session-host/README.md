# roko-session-host

Host session không GUI cho M3b, dùng GatewayHost và BridgeHost giống đường tích hợp desktop dự kiến. Đã kiểm chứng subprocess trên Windows; không phải editor desktop hoặc asset generator.

Chạy `roko-session-host --root <existing-directory>`. Stdout chỉ in đường dẫn descriptor private trong thư mục runtime; token không được in. Host giữ sống đến newline/EOF stdin. Đóng bình thường dừng IPC và dọn endpoint; worker chưa được owner poll không tự publish file.

Sidecar dùng `roko-mcp-server --connect <descriptor-path>`; root chỉ do owner cấu hình. Chế độ headless `--root` vẫn riêng biệt. Không đăng ký native Codex tự động từ executable này.

Hợp đồng và kiểm chứng: [0006](../../docs/decisions/0006-attached-bridge-implementation.md). Chưa có cửa sổ GUI hoặc nghiệm thu native Codex attached.
