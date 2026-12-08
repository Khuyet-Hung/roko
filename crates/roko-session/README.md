# roko-session

Trạng thái: active tại M2a. Sở hữu document đang mở, lifecycle, dispatch command, request deduplication và các job qua core/render/io. CLI đã dùng session; UI/MCP chưa triển khai.

## API sử dụng

| API | Kết quả và trách nhiệm caller |
| --- | --- |
| Session::new / id | Tạo owner và lấy namespace UUID của phiên |
| execute(Request) | Thực thi Action với session ID và request ID tăng dần; retry dùng nguyên Request cũ |
| replay(Request) / next_request_id | Peek kết quả đã nhận hoặc gợi ý số thứ tự tiếp theo, không tạo mutation; adapter file dùng replay trước kiểm tra filesystem có thể thay đổi |
| describe(DocumentRef) | Metadata mới nhất; không trả mutable document hoặc buffer raster |
| documents() | Danh sách document đang mở cùng Version |
| poll_job / poll_jobs | Nhận kết quả worker và commit file/document mở mới trên owner |
| job_is_settled | Trạng thái terminal, worker kết thúc và kết quả đã được nhận/dọn |

Create trả Reply::Document. Edit/Undo/Redo trả Reply::Edited. Open/Preview/Save/Export trả Reply::Job. Close/Cancel/Forget trả receipt tương ứng. Các request mutation mang Version cần đúng namespace, generation và revision. Adapter dùng Command/Rect được re-export từ session.

Caller phải poll để nhận kết quả và publish; việc worker chạy xong tự nó không ghi file đích. JobStatus có Queued/Running/Succeeded/Failed/Cancelled. Succeeded mang Opened, Preview, Saved hoặc Exported. Preview chứa RGBA8 và PNG encode trên worker ở tỉ lệ 1x, kích thước và Version; bytes dùng Arc, không có mảng pixel JSON. Artifact có path tuyệt đối và Version của snapshot đã xuất.

Cancel thành công cấm publish, nhưng CPU/IO có thể chạy nốt tới điểm kiểm tra tiếp theo. Poll tới settled hoặc Forget sau khi worker kết thúc để dọn output. UI tương lai poll theo vòng sự kiện; CLI hiện chờ bằng vòng poll vì bản thân CLI không có input UI cần giữ phản hồi.

## Tổ chức code

- owner.rs: live document, generation, command dispatch và snapshot.
- cache.rs / request.rs: admission, exact replay và chống thực thi lại request hết hạn.
- jobs.rs / worker.rs: điều phối, channel kết quả và prepare/commit.
- identity.rs / model.rs / error.rs / limits.rs: public contract và giới hạn.

Hợp đồng chi tiết, thời hạn cache, giới hạn và thiết kế đa nguồn request được ghi tại [quyết định 0003](../../docs/decisions/0003-session-requests-and-jobs.md). Chưa có persistent request journal, actor registration, IPC, MCP transport hoặc GUI. Test không thay thế bằng chứng kết nối client thật ở M2b.
