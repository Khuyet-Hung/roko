# 0030 — Recovery snapshots và kiểm chứng M5

Ngày 2026-12-11. Phạm vi: autosave/recovery, golden fixture project v1–v4, workload animation và gói Windows portable. Không mở rộng raster/history hoặc thêm dependency sản phẩm.

## Quyền sở hữu và hợp đồng

`roko-session::RecoveryService` là client nội bộ của GatewayHost, chạy thread riêng. Nó dùng Register/Submit/Save/PollState/Forget hiện có; không đọc mutable core, không gọi IO trực tiếp để ghi project. Mỗi client giữ ID tăng dần, retry giữ nguyên envelope. Worker prepare và owner poll publish theo hợp đồng file job; autosave không đổi revision/history hoặc trạng thái saved của UI.

Desktop bật mặc định với interval 30 giây. Snapshot đầu tiên được yêu cầu khi thấy document mới; sau đó chỉ lưu Version thay đổi, tối đa một job cùng lúc. Một checkpoint có thể chậm hơn interval bởi IO/job đang chạy; thay đổi chưa checkpoint có thể mất khi process crash. Dừng service cancel job chưa publish, poll tới settled rồi Forget; không hứa checkpoint cuối khi đóng/crash.

Recovery lưu trong `<root>/.roko-recovery/<session UUID>/<generation>.roko`, tách file người dùng. Không tự ghi đè file nguồn hoặc tự mở recovery; UI có danh sách để mở bằng Action::Open, lỗi duplicate document hoặc corrupt project được giữ nguyên. Không phục hồi undo history, đường dẫn Save cũ hoặc replay cache. Snapshot giữ pixel ẩn, frame/cel/timing, palette/tag và ID watermark theo project v4.

Scan trên thread recovery, từ chối symlink/reparse path, chỉ nhận thư mục UUID và file generation u64 `.roko` không rỗng. Tối đa 128 snapshot và 1 GiB dữ liệu toàn root; gặp quota/IO/corrupt không xóa bản cũ, báo lỗi. Scan có trần entry để không duyệt vô hạn. Không tự xóa snapshot sau save/close/exit: người dùng có thể mở lại ngay cả sau khi đã xác nhận bỏ thay đổi. Dọn recovery là thao tác thủ công trên thư mục sau khi đã kiểm tra file cần giữ.

Public status clone nhỏ cho UI: danh sách path/size/time, checkpoint count, lỗi mới nhất; UI không làm filesystem IO. Service không dùng MCP stdio và không thay schema sáu tool. Một client trong giới hạn 16 client được dành cho autosave. Quota tính cả tempfile còn lại sau crash nhưng UI chỉ liệt kê `.roko`; admission theo scan không phải reservation filesystem giữa nhiều process, nên nhiều desktop ghi đồng thời có thể vượt quota bởi tối đa một snapshot bounded mỗi process. Không có cam kết chống filesystem TOCTOU khi tác nhân ngoài thay path sau authorization.

## Nghiệm thu

- Kill process sau checkpoint rồi launch owner mới, Open recovery, đối chiếu exact RGBA/frame/palette/tag/duration/watermark. Có test file hỏng/truncated, interrupted tempfile, quota và lỗi filesystem.
- Golden binary v1–v4 được commit cùng expected metadata/pixels độc lập, checksum và nguồn gốc. Test đọc/migrate/rewrite, truncation và unknown version; không dùng writer làm oracle duy nhất.
- Workload thực ghi môi trường/build/hash/số frame/raster, save/open/preview/sheet latency và sampled memory. Không suy RSS từ logical raster hoặc công bố FPS từ headless latency.
- Portable ZIP có executable, hướng dẫn và SHA256 manifest; smoke từ thư mục giải nén/root mới. Máy sạch hoặc VM riêng và engine import là nghiệm thu độc lập, chưa được suy từ smoke trên máy phát triển.
- Hosted CI phải có Windows/Ubuntu run cho đúng source SHA. Cấu hình workflow chưa phải bằng chứng thành công.
