# roko-session

Trạng thái: active từ M2a; có gateway multi-client và owner thread M3a. Sở hữu document đang mở, lifecycle, dispatch command, request deduplication và các job qua core/render/io/tools. CLI, desktop, MCP headless và attached dùng chung Session.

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

Create trả Reply::Document. Edit/Undo/Redo trả Reply::Edited. Open/Preview/Save/Export/Fill/Flip/Copy/Paste trả Reply::Job. Close/Cancel/Forget/ClearClipboard trả receipt tương ứng. Các request mutation mang Version cần đúng namespace, generation và revision. Adapter dùng Command/Rect được re-export từ session.

Fill pin Version/layer/seed/RGBA8, tính vùng nối trên tools worker. Poll kiểm tra Version lần nữa và commit qua validated command API thành một undo group. JobOutput::Filled trả version/layer/changed_pixels. Cùng màu là no-op; lỗi stale không tự retry; cancel trước poll ngăn commit. Xem [0015](../../docs/decisions/0015-exact-flood-fill.md).

Caller phải poll để nhận kết quả và publish; việc worker chạy xong tự nó không ghi file đích hoặc commit Fill/Flip. JobStatus có Queued/Running/Succeeded/Failed/Cancelled. Succeeded mang Opened, Preview, Saved, Exported, Filled, Flipped hoặc Transfer. Preview chứa RGBA8 và PNG encode trên worker ở tỉ lệ 1x, kích thước và Version; bytes dùng Arc, không có mảng pixel JSON. Artifact có path tuyệt đối và Version của snapshot đã xuất.

Cancel thành công cấm publish, nhưng CPU/IO có thể chạy nốt tới điểm kiểm tra tiếp theo. Poll tới settled hoặc Forget sau khi worker kết thúc để dọn output. UI tương lai poll theo vòng sự kiện; CLI hiện chờ bằng vòng poll vì bản thân CLI không có input UI cần giữ phản hồi.

## Tổ chức code

- owner.rs: live document, generation, command dispatch và snapshot.
- cache.rs / request.rs: admission, exact replay và chống thực thi lại request hết hạn.
- jobs.rs / worker.rs: điều phối, channel kết quả và prepare/commit.
- identity.rs / model.rs / error.rs / limits.rs: public contract và giới hạn.

Hợp đồng Session ở [quyết định 0003](../../docs/decisions/0003-session-requests-and-jobs.md); gateway nhiều nguồn ở [quyết định 0005](../../docs/decisions/0005-desktop-session-bridge.md). IPC thuộc roko-bridge và GUI thuộc roko-ui/desktop, cùng owner này. Chưa có persistent request journal. MCP transport nằm trong roko-mcp, không thuộc crate này.

## Gateway M3a

Gateway sở hữu Session, không cho caller lấy mutable Session để chen ID nội bộ. register_client cấp ClientId opaque, tối đa 16 trong vòng đời session. ClientRequest chứa session/client/id/action; id khác 0 và tăng trong từng client. execute cấp ID toàn session sau khi kiểm tra replay và quyền file. next_request_id trả số kế tiếp của đúng client, không phải namespace nội bộ.

Gateway giữ tối đa 128 request/32 MiB payload kế toán, bao gồm action và kết quả; Session giữ cache nội bộ riêng tối đa 32 MiB. Đây là hai ngân sách, không phải giới hạn RSS process. High-water mark của client tồn tại tới cuối session dù entry đã bị đẩy khỏi cache. Lỗi domain/path sau admission cũng được cache. Schema/size/session/client/ID không hợp lệ bị từ chối trước admission. Counter hết không quay về 0. Error::code và GatewayError::code cung cấp mã ổn định; GatewayError còn giữ session_error typed để adapter lấy chi tiết revision.

FileRoot là bộ kiểm tra path dùng chung với MCP headless. Gateway nhận PathBuf relative portable, đổi sang absolute bên trong root chỉ sau tra replay; không chấp nhận absolute/traversal hoặc định dạng ngoài .roko/.png. Headless giữ nguyên API và namespace M2b, chưa chuyển sang gateway. Không có đảm bảo trước filesystem race do process khác cố tình thay symlink.

GatewayHost::start tạo gateway trên owner thread riêng; handle có thể clone và dùng từ nhiều thread. GatewayHandle::try_send không đợi thực thi và trả PendingResponse. Queue tối đa 32 request/32 MiB payload kế toán, không tính request đang chạy; vượt giới hạn trả BUSY trước admission. UI dùng try_receive; receive là hàm blocking dành cho CLI/test hoặc thread transport. Response đã mất sau khi enqueue trả OUTCOME_UNKNOWN; giữ nguyên request để retry, không tự coi đó là cancel. Drop PendingResponse không hủy request.

Poll/settled/metadata đi qua cùng owner. Poll explicit có thể publish file; không tự poll job của nguồn khác. Drop GatewayHost ngừng nhận việc và join owner, còn handle báo OWNER_UNAVAILABLE; shutdown có thể đợi thao tác hiện tại hoàn tất. Desktop M3c dùng Snapshot/Changes qua local handle, không đặt callback egui trong session.

M3c: event ring tối đa 256 metadata change, sequence u64, không có pixel. Replay/lỗi/query không phát event; create/edit/undo/redo/close và open poll commit phát Updated/Closed. Cursor cũ trả RESYNC_REQUIRED; Snapshot trả cursor/documents atomically. Counter cạn từ chối trước commit, không wrap. Event memory nằm ngoài hai replay cache. Feed hiện phục vụ UI local handle; mở feed qua IPC còn là phần tích hợp tiếp theo, không được quảng bá như tool MCP mới.

ClientId của session chỉ là định danh nội bộ, không phải authentication hoặc resume credential. IPC M3b trong roko-bridge đã xác thực và gắn connection với client trước khi cho gửi request; không tin client_id tự khai. Clone handle/retry ở M3a không tự chứng minh reconnect TCP; bằng chứng process thật M3b được ghi ở quyết định 0006. GatewayOperation::SessionId là query identity không cấp logical client. PollState trả status/settled cùng một owner dispatch để tránh race với forget từ nguồn khác.

Clipboard phiên và deferred cut được mô tả trong [0020](../../docs/decisions/0020-deferred-cut.md). Copy/cut publication không sửa document; paste cut kiểm tra Source Version và clipboard ID trước commit rồi tiêu thụ clipboard. Copy paste pin payload theo ID, giữ được sau khi source đóng; Cut yêu cầu source còn mở. clipboard_info/GatewayOperation::Clipboard trả metadata không có pixel và không cấp request ID. ClearClipboard hủy đúng ID. Clipboard không lưu project hoặc history; không còn Action::Move.
