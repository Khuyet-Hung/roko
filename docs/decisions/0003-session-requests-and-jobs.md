# 0003 — Session owner, request lifecycle và job commit

Trạng thái: hợp đồng M2a, kiểm chứng được ghi trong roadmap. Ngày: 2026-12-08.

## Quyền sở hữu và định danh

roko-session là owner của các document đang mở, không trả mutable document hoặc handle có thể gọi core trực tiếp. CLI chỉ phụ thuộc session; session re-export Command/Rect để adapter dùng cùng hợp đồng command. Core không phụ thuộc session.

Mỗi session có UUID v4. DocumentRef gồm session ID, persisted document ID và generation tăng sau mỗi lần nhận document vào session. Version thêm revision hiện tại. Đóng rồi mở lại cùng project tạo generation mới; version cũ phải bị từ chối dù revision trong file trùng nhau. Hai document cùng persisted ID không được mở đồng thời trong một session.

## Request

Request gồm session ID, số ID u64 khác 0 tăng dần trong phiên và Action. Create/close/edit/undo/redo/start-job/cancel/forget đi qua execute. Query mô tả document và poll job không tạo request mới.

M2a dùng một namespace request có thứ tự cho cả session. Adapter/dispatcher sau này phải phối hợp cấp thứ tự khi có nhiều nguồn UI/AI; không được coi ID JSON-RPC tùy ý là số thứ tự này. Chưa có actor registration hoặc transport multiplexing trong M2a.

So sánh nội dung request chính xác, không dùng hash ngắn để quyết định trùng. Giữ tối đa 128 request và 32 MiB payload được cache. Một request tối đa 16 MiB + 64 KiB, path tối đa 4096 byte và batch tối đa 128 command. Cache giữ cả kết quả thành công và lỗi nghiệp vụ. Cùng ID khác Action báo conflict; retry giống hệt trả kết quả gốc, kể cả JobRef đã kết thúc.

ID nhỏ hơn hoặc bằng high-water mark nhưng không còn trong cache báo expired, tuyệt đối không thực thi lại. Cache tồn tại tới khi session bị hủy; không có đảm bảo retry xuyên restart. Request sai session, ID 0 hoặc vượt giới hạn envelope bị từ chối trước admission; chúng không thay high-water mark. Thay đổi expected revision cũng là thay nội dung request và phải dùng ID mới.

## Job

Open, preview, save và PNG export là các loại job cụ thể. Worker chỉ nhận snapshot tách khỏi live document hoặc path cần mở; không có public API chạy closure/code tùy ý. Worker báo trạng thái và gửi kết quả qua channel. Session poll nhận kết quả, nhận document mở mới hoặc publish staged file. Preview và artifact luôn gắn Version của snapshot gốc, không nhận nhầm revision mới nhất.

Layer chia sẻ dense pixel buffer bất biến qua Arc; khi sửa dùng copy-on-write trên layer bị tác động. Snapshot không clone toàn bộ raster trên owner thread. Worker không giữ history và không truy cập mutable live document. Định dạng file, giới hạn canvas và semantics byte không thay đổi; đây chưa phải storage dạng tile.

Queued/Running chuyển sang Succeeded, Failed hoặc Cancelled. Cancel trước poll commit đánh dấu Cancelled và cấm publish dù worker đã xử lý xong. Nếu publish đã thành công, cancel báo không thể hủy. Encode/read có thể chạy nốt tới điểm kiểm tra kế tiếp; hủy không cưỡng bức dừng thread. Slot worker chỉ được tái sử dụng sau khi thread kết thúc.

IO được tách prepare/commit: prepare ghi/flush/sync tempfile cùng thư mục trên worker; commit thay file do session quyết định. Bỏ staged file sẽ dọn tempfile và giữ nguyên đích. Drop session không publish kết quả chưa nhận; worker có thể hoàn tất tính toán và tự dọn kết quả. Không dùng detached worker để ghi đích sau khi owner biến mất.

Giới hạn ban đầu: 4 document, 2 slot job đang chạy hoặc còn chờ poll kết quả và 16 job record. Job Cancelled còn worker sống vẫn giữ slot. Record/preview được giữ tới ForgetJob; chỉ forget sau khi worker kết thúc. `job_is_settled` chỉ đúng khi trạng thái terminal, worker đã kết thúc và session đã nhận/dọn kết quả. Giới hạn số record và canvas M1 ràng buộc lượng output giữ lại. Duplicate ID, file lỗi, worker panic/disconnect và commit lỗi đều có trạng thái Failed, không giả thành công.

Close từ chối khi document còn job Queued/Running. Job bị hủy có thể còn snapshot trên worker nhưng không thể publish. Các job save/export độc lập và có thể ghi snapshot cũ sau khi document được sửa; Version trong kết quả là bằng chứng về nội dung đã xuất. Không tự đánh dấu tài liệu sạch khi save snapshot cũ.

## Nghiệm thu

Test thực tế: retry edit/undo/job không nhân đôi thao tác; conflict/expired; lỗi batch và stale revision; generation cũ; duplicate open; failed open/commit; snapshot preview/save nhất quán khi sửa tiếp; cancel không publish; giới hạn document/job/cache; CLI qua session giữ byte project/PNG. Chưa bao gồm MCP transport, IPC, GUI, autosave hoặc persistent request journal.
