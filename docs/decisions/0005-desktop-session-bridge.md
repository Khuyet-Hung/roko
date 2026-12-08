# 0005 — Desktop và MCP dùng chung session

Trạng thái: M3a gateway, M3b IPC/auth và M3c GUI/local events đã kiểm chứng local Windows; native attached và các gate M3d còn lại. Ngày: 2026-12-08.

## Mục tiêu và phạm vi

Desktop giữ một roko-session trong suốt vòng đời cửa sổ. Người dùng và MCP sửa cùng document, generation, revision và history. Đợt đầu triển khai cầu nối và kiểm chứng bằng process thật, sau đó thêm canvas/input. Không coi bridge headless là hoàn thành M3.

M2b giữ nguyên chế độ headless đang sử dụng. Người dùng đã báo kết nối native Codex và workflow tạo/sửa/preview/undo/redo/lưu/xuất đều thành công; đây là xác nhận của người dùng, chưa có transcript native do lần làm việc này thu thập.

## Quyền sở hữu và module

```text
Codex → MCP stdio sidecar → local IPC → desktop host → session → core
                                             ↑
                               UI → local client
```

- roko-session sở hữu Session và gateway điều phối các nguồn gửi. Gateway chạy trên một thread owner riêng, không nằm trên event loop UI. Core không biết IPC, UI hoặc MCP.
- roko-bridge là crate planned mới: wire DTO có version, client/server IPC, framing, authentication và endpoint discovery. Phụ thuộc session; không phụ thuộc MCP hoặc GUI. Không serialize trực tiếp cấu trúc nội bộ core.
- roko-mcp chuyển schema tool sang backend headless hoặc bridge. Cả hai backend phải giữ cùng semantics chỉnh sửa, job và lỗi. Sidecar attached không được tạo Session dự phòng.
- roko-ui gửi intent qua client cục bộ và nhận metadata/preview bất biến. Không giữ mutable document thứ hai. Texture, zoom, pan và lựa chọn layer thuộc UI.
- roko-desktop khởi tạo owner, runtime IPC, quyền endpoint và lifecycle; ghép UI với host. roko-mcp-server chọn đúng một chế độ launch.
- Path policy hiện nằm trong roko-mcp phải chuyển thành thành phần dùng chung tại host bridge cho chế độ attached. Sidecar không phải nơi quyết định quyền file cuối cùng. Headless giữ cùng bộ kiểm tra, không sao chép quy tắc.

Không thêm manifest hoặc dependency thực thi cho module planned. Khi triển khai, cập nhật Cargo workspace/lock, allowlist và test cùng thay đổi thực tế.

## IPC và endpoint

Chọn TCP chỉ trên 127.0.0.1 với port do hệ điều hành cấp. Đây là transport nội bộ, không phải MCP HTTP và không mở truy cập LAN. Tokio hỗ trợ bind port 0 và đọc port thực bằng local_addr; xem [TcpListener](https://docs.rs/tokio/latest/tokio/net/struct.TcpListener.html).

Host tạo token ngẫu nhiên 256 bit bằng nguồn ngẫu nhiên hệ điều hành, đổi mỗi lần khởi động. Descriptor chứa protocol version, loopback address, session ID và token. Lưu trong thư mục runtime riêng theo user và session, ngoài repository, không đặt trong root asset. Không đưa token lên argv, stdout protocol hoặc log.

Trên Windows, tạo thư mục/file với DACL giới hạn user hiện tại và SYSTEM trước khi ghi token; kiểm tra owner/quyền khi mở descriptor. Fail closed nếu không thiết lập được quyền. Không dựa vào thuộc tính hidden. Trên Unix tương lai dùng thư mục 0700/file 0600 và kiểm tra owner. ACL là giới hạn theo tài khoản; không cách ly process độc hại đang chạy cùng tài khoản. Xem [Microsoft ACL](https://learn.microsoft.com/en-us/windows/win32/secauthz/access-control-lists).

Client chỉ nhận endpoint qua đường dẫn descriptor được chỉ định rõ, kiểm tra địa chỉ loopback và version. Không tự tìm rồi chọn editor bất kỳ. Host so sánh token theo thời gian hằng; authentication xong mới cho đọc trạng thái hoặc gửi command. Descriptor cũ không cho phép nhận nhầm session mới. Host xóa descriptor khi đóng bình thường; file còn lại sau crash phải gây lỗi kết nối rõ ràng.

Framing v1: u32 big-endian độ dài, một byte loại frame, sau đó payload. Độ dài tính cả byte loại; 0 hoặc trên 24 MiB bị từ chối trước cấp phát. JSON UTF-8 cho control/command, binary cho PNG. Unknown version/type/field bị từ chối; frame lỗi đóng connection. Handshake tối đa 4 KiB và 5 giây. Tối đa 8 connection, mỗi connection một request đang xử lý; queue owner tối đa 32 request và 32 MiB tổng payload. Vượt giới hạn trả BUSY trước admission, client có thể retry nguyên envelope.

PNG không base64 trong IPC và không đưa thành array JSON. Một response preview gồm metadata rồi một binary frame tối đa 8 MiB, không xen response khác trên cùng connection. Metadata có request correlation, Version, MIME, chiều rộng/cao và byte length. Sidecar mới chuyển PNG sang MCP image content. Các ngưỡng này là thiết kế cần test, chưa phải số đo hiệu năng.

## Hợp đồng nhiều nguồn gửi và retry

Giữ nguyên namespace Request.id tăng toàn session bên trong Session. Gateway là nơi duy nhất cấp ID nội bộ, theo thứ tự admission của UI/MCP. Client không đọc next_request_id toàn session để tranh nhau cấp số.

Wire envelope mutation v1 chứa session_id, client_id, request_id và action. Các u64 vẫn là decimal string canonical. client_id do host cấp, gắn với session và credential resume ngẫu nhiên; không phải ID tự khai của client. request_id khác 0 và tăng trong từng client. Transport correlation ID không quyết định deduplication.

Gateway xử lý tuần tự:

1. Kiểm tra authentication, session/client identity, schema và kích thước.
2. Tra replay theo (client_id, request_id), so sánh action canonical đã decode. Trùng nội dung trả kết quả đã giữ; khác nội dung trả REQUEST_CONFLICT; ID cũ hết cache trả REQUEST_EXPIRED.
3. Với request mới, kiểm tra path policy nếu có, sau đó cấp ID nội bộ và gọi Session qua Request/Action. Lỗi path sau admission cũng được ghi kết quả như lỗi nghiệp vụ, không âm thầm cho sửa payload rồi dùng lại ID.
4. Ghi kết quả thành công hoặc lỗi trước khi trả response. Không có điểm await giữa execute và ghi replay. Session vẫn thực hiện revision/history/job validation; gateway không tạo command engine khác.

Gateway lưu action và kết quả, không chỉ hash. Cache chung tối đa 128 entry/32 MiB; giữ high-water mark mỗi client đến hết session để ID bị đẩy khỏi cache không được chạy lại. Tối đa 16 logical client trong một session, không tái sử dụng slot bằng cách xóa high-water mark; hết slot trả CLIENT_LIMIT. Session cache hiện có vẫn bảo vệ namespace nội bộ, không nâng ngân sách ngầm. Cần test và đo bộ nhớ tổng của hai cache.

Reconnect TCP giữ client_id, resume credential và request envelope. Host còn sống thì retry trả cùng kết quả, không thực thi thêm. Sidecar mất toàn bộ state sau restart phải báo cần đọc lại document và hòa giải kết quả chưa rõ; không tự chuyển mutation đang nghi ngờ sang client mới. Restart desktop tạo session mới; mọi handle/resume cũ lỗi SESSION_CHANGED. Không cam kết exactly-once qua crash hoặc tự replay mutation sang session mới.

MCP attached giữ sáu tên tool; roko_session công bố mode=attached, protocol version, client_id và next_request_id riêng client. Mutation attached bắt buộc client_id, session_id và request_id. Schema/description phải thể hiện khác biệt này, kèm test tương thích headless cũ. Headless vẫn giữ hợp đồng M2b; không đổi ý nghĩa request_id mà không công bố mode/version.

## Read, cập nhật canvas và concurrency

Gateway cung cấp đọc metadata, submit mutation, poll/cancel/forget job, yêu cầu preview và lấy thay đổi từ cursor. Mọi document target gồm ID/generation/revision như session hiện tại. Không có raw pixel storage getter hay đường sửa riêng dành cho UI.

Sau mỗi commit có event sequence u64 tăng, metadata version và loại thay đổi. Event ring tối đa 256 entry, không mang pixel. UI nhận qua kênh có giới hạn; khi bỏ lỡ event phải lấy lại document list/metadata thay vì giả định state liên tục. Read không làm tăng revision. TCP client có thể hỏi changes sau cursor; cursor cũ nhận RESYNC_REQUIRED. Event là tín hiệu cập nhật, metadata/session vẫn là nguồn sự thật.

UI yêu cầu preview đúng revision qua job, upload PNG đã decode bằng nearest filtering. Preview cũ tới sau revision mới bị bỏ khỏi màn hình; không sửa pixel document để phục vụ hiển thị. Coalesce refresh, chỉ giữ một yêu cầu preview UI đang chờ cho document active; không tạo worker mỗi frame. Độ phản hồi và tải render phải được đo khi có canvas.

Stroke UI giữ Version tại lúc bắt đầu, tích lũy vùng pixel vào một batch và submit khi kết thúc, một lần undo. Hiển thị stroke tạm bằng overlay thuộc UI. AI commit giữa stroke làm batch UI nhận STALE_REVISION; bỏ overlay, refresh và báo xung đột. Không tự đổi revision rồi áp lại stroke. Undo/redo dùng history chung theo thứ tự commit, không phải history riêng cho người/AI.

## Job, cancel và file

Host giữ root đã chọn khi khởi động; attached sidecar không đổi root bằng request. Path relative/.roko/.png/canonical policy của M2b áp dụng tại host. Replay request đã nhận phải được xử lý trước kiểm tra filesystem phụ thuộc trạng thái.

File/preview/open vẫn chạy worker của session. Chỉ explicit poll qua owner mới tiếp nhận kết quả và publish staged file. Desktop không tự poll job do AI tạo; UI chỉ poll job UI đang theo dõi. Worker hoàn thành hoặc event refresh không tự commit. Cancel đã được owner xác nhận trước poll commit bảo đảm không publish; cancel xếp sau commit không hứa thu hồi file.

Disconnect không đồng nghĩa cancel vì request có thể đã commit trước khi mất response. Job còn tồn tại theo giới hạn hiện hành để client reconnect/poll. Đóng desktop dừng nhận request mới, kết thúc owner và bỏ staged output chưa publish. Không tuyên bố autosave/recovery hoặc tự lưu document khi đóng.

## Launch và failure behavior

- Headless hiện tại: roko-mcp-server --root <directory>, không thay cấu hình Codex đang chạy.
- Attached dự kiến: roko-mcp-server --connect <descriptor-path>. Hai chế độ loại trừ nhau. Editor phải đang mở; không fallback headless.
- Chưa kết nối/host đóng: OWNER_UNAVAILABLE. Authentication sai: AUTH_FAILED, không lộ state. Version sai: PROTOCOL_MISMATCH. Session đổi: SESSION_CHANGED.
- Đã gửi nhưng mất response: OUTCOME_UNKNOWN, giữ envelope để retry cùng client/session. Timeout không tự xác nhận cancel.
- Owner queue đầy: BUSY trước admission. Client hết quota: CLIENT_LIMIT. Counter cạn: từ chối admission, không quay về 0.
- Lỗi domain hiện có giữ nguyên code, gồm STALE_REVISION với current/expected, REQUEST_CONFLICT và REQUEST_EXPIRED. Không tự retry stale edit bằng revision mới.

## Các đợt triển khai và nghiệm thu

| Đợt | Phạm vi | Bằng chứng bắt buộc |
| --- | --- | --- |
| M3a | Gateway multi-client trong session | UI/AI xen kẽ ID; exact retry; conflict/expired; stale revision; cache/client/queue limits; lỗi path và replay sau xóa source |
| M3b | roko-bridge và attached MCP | Host và sidecar là process thật; auth/version/frame/limits; mất response sau commit rồi reconnect không sửa lần hai; restart host từ chối handle cũ; headless regression |
| M3c | Desktop/canvas và input | Cửa sổ chạy thật, checkerboard, integer zoom/pan/DPI, pencil/eraser, màu/layer/undo; ảnh pixel/transparency đúng và preview cũ không ghi đè mới |
| M3d | Người và AI cùng sửa | Native Codex attached sửa document đang hiển thị; UI vẽ rồi AI đọc cùng revision; conflict stroke, job cancel/file publish, đóng/reconnect; đo responsiveness và kiểm tra IME/shortcut |

M3 chỉ hoàn thành khi cả bốn đợt đạt. Chọn và pin GUI/IPC/security dependency ở đợt triển khai sau khi kiểm tra API/toolchain thực tế. Thiết kế này không tuyên bố test IPC, hiệu năng hoặc giao diện đã chạy.

## Phạm vi implementation M3a

Cập nhật M3b: IPC/auth/resume đã triển khai theo [0006](0006-attached-bridge-implementation.md), baseline 91 test. Các ghi chú chưa có IPC trong phần M3a dưới đây mô tả ranh giới bằng chứng của riêng M3a. Event ring và GUI chưa triển khai.

Gateway và GatewayHost thuộc session, không thêm crate/dependency active. ClientId là opaque UUID chỉ dùng nội bộ; token authentication/resume và wire DTO thuộc M3b, chưa hiện diện. Bounded mailbox có API gửi/nhận không blocking cho UI tương lai và API chờ cho thread client/test. Drop pending response không cancel mutation. Gateway không expose mutable Session; metadata và job poll vẫn serialize qua owner.

FileRoot đã chuyển từ MCP sang session và được hai đường headless/gateway dùng chung. Gateway cache cả path failure, replay trước authorization phụ thuộc filesystem. Error::code là mapping domain dùng chung. Hai cache có tổng ngân sách payload tối đa 64 MiB, chưa tính queue/worker/output và overhead allocator; không coi đây là peak RSS đã đo. Event ring, IPC, GUI và reconnect có credential chưa được nghiệm thu từ test gateway nội bộ.

Nghiệm thu M3a local Windows: 12 test mới, baseline tổng 79 test, fmt/Clippy/policy đều đạt. Bao gồm owner thread thật với hai client đồng thời, mất response/retry và shared history; mailbox count/bytes, cache byte eviction và counter exhaustion kiểm tra trực tiếp ở cấp module. MCP headless vẫn vượt qua SDK subprocess workflow, legacy và failure transport tests. Build riêng trong .local/target-m3a-check để không ghi đè executable đang kết nối native Codex. Không có test IPC/GUI hoặc số đo UI từ kết quả này.
