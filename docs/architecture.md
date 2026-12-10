# Kiến trúc và hợp đồng kỹ thuật

## Thiết kế M3 đã chọn

[Quyết định 0005](decisions/0005-desktop-session-bridge.md) xác định desktop giữ owner trên thread riêng, gateway cấp request ID nội bộ cho nhiều logical client, bridge TCP loopback có xác thực và sidecar MCP attached. IPC triển khai M3b; UI/event ring active M3c theo [0007](decisions/0007-desktop-pixel-editor.md). UI dùng snapshot/changes rồi yêu cầu preview đúng Version, không giữ mutable document riêng. File commit vẫn chỉ qua explicit poll trên owner. Hợp đồng headless M2b giữ nguyên.

M3a có Gateway/GatewayHost trong roko-session; IPC/auth/resume active M3b. M3c bổ sung event ring 256 metadata changes và atomic Snapshot/Changes, không có pixel trong event. Replay/lỗi/query không phát event; open chỉ phát khi owner poll nhận document. Ring có ngân sách riêng ngoài replay cache; chưa đo peak RSS hoặc cam kết latency UI.

Status: core/session, gateway/IPC, MCP và desktop pixel UI đã triển khai. Desktop dùng eframe/egui 0.38 và wgpu DX12 trên Windows. Render document vẫn là CPU reference; GPU chỉ hiển thị texture preview, không sở hữu state hoặc thay byte document.

M3b triển khai roko-bridge theo [0006](decisions/0006-attached-bridge-implementation.md): std::net TCP loopback trên worker riêng, endpoint DACL private, token/resume 256 bit, framing bounded và PNG binary. apps/roko-session-host chạy owner thật trước GUI; desktop sau này tái sử dụng hai host library trong process cửa sổ. Attached sidecar không tạo Session hoặc fallback khi owner mất. Headless và attached dùng chung schema/convert/output; bridge không phụ thuộc MCP. PollState nhận job status/settled cùng một owner dispatch. IPC đã kiểm chứng bằng subprocess; native Codex attached và GUI chưa được coi là hoàn thành.

## Ranh giới module

[Phạm vi sản phẩm](product-scope.md), [cấu trúc repository](repository-layout.md) và [roadmap](roadmap.md) xác định quy mô, quyền sở hữu và điều kiện nghiệm thu. `config/architecture.json` là registry package và allowlist dependency được kiểm tra tự động.

Các package active: core, render CPU, io, session, bridge, mcp, tools, ui, CLI/MCP/session-host/desktop executable và roko-check. VFX/rig còn planned. Ranh giới IPC và desktop được ghi ở 0006/0007; không thêm GPU/MCP/egui vào core.

## Hợp đồng M1 đã triển khai

- RGBA8 lưu sRGB với alpha không premultiply. `WritePixels` thay byte chính xác, kể cả RGB khi alpha bằng 0. Không tự clip vùng vượt canvas.
- Layer xếp từ dưới lên. Compositor CPU thực hiện source-over trong linear light rồi đổi sang sRGB; PNG gắn sRGB metadata. Pixel ẩn trong project được giữ; composite alpha 0 được chuẩn hóa RGB 0.
- ID document là chuỗi không rỗng tối đa 128 byte, không control character, do caller cấp; session sau này chịu trách nhiệm tránh trùng ID giữa các document đang mở. ID layer u64 tăng theo high-water mark, không tái sử dụng sau undo. High-water mark được lưu trong project.
- Region có gốc trên trái, cạnh phải/dưới không bao gồm. Canvas mỗi chiều 1..1024; tối đa 16 layer. Batch 1..128 lệnh, tối đa 16 MiB payload pixel. Mọi batch được validate toàn bộ trước khi apply.
- Revision tăng một lần cho mỗi batch/undo/redo thành công. Mutation lỗi không thay state/history/revision. Revision u64 cạn sẽ từ chối sửa. Core chưa có request deduplication; đây là việc của session/MCP ở M2.
- Undo lưu vùng pixel qua swap delta, không clone toàn canvas. Mỗi batch là một nhóm; tối đa 128 nhóm và 64 MiB ngân sách lịch sử (tính cả dự phòng tái tạo layer). Khi vượt giới hạn sẽ bỏ nhóm cũ nhất. Lệnh mới thành công xóa nhánh redo; lệnh lỗi giữ nguyên redo.
- Project v1: magic 8 byte `ROKO2D\r\n`, version u32 LE, độ dài metadata u32 LE, JSON metadata tối đa 64 KiB, rồi raw RGBA cho từng layer. Không có pixel trong JSON, không nén, không lưu history. Bắt buộc EOF sau block cuối; version lạ và metadata dư trường bị từ chối.
- File lưu/xuất qua tempfile cùng thư mục, flush/sync rồi persist thay thế. Không bảo đảm khôi phục sau mọi trường hợp mất điện/filesystem lỗi; chưa có autosave hoặc recovery journal.
- Renderer document là CPU reference để kiểm chứng màu/alpha. M1 demo dùng nearest-neighbor 8x; M3c desktop bổ sung nearest texture, screen-to-document mapping, pan và physical integer zoom 1..64. GPU canvas không thay renderer document hoặc storage.

## Luồng sửa đổi

Luồng CLI headless vào Session; desktop UI/MCP attached vào cùng gateway/owner rồi command validate, commit/revision/history. CLI/UI/MCP không gọi trực tiếp core/render/io để sửa document. UI chỉ giữ metadata/preview và overlay chưa commit.

M2a bổ sung SessionId UUID, DocumentRef có generation và Version có revision; đóng/mở lại không nhận handle cũ. Request được so sánh nội dung chính xác, cache có giới hạn và high-water mark để từ chối replay đã hết hạn. Giới hạn, lỗi và thời hạn nằm trong quyết định 0003.

Layer chia sẻ dense pixel buffer bất biến bằng Arc; sửa dùng copy-on-write. Snapshot cho worker giữ đúng revision mà không clone toàn raster trên owner. Open/read, render, encode và sync file tạm chạy trên worker. Session poll tiếp nhận kết quả và commit staged file hoặc document mở mới. Cancel trước commit cấm publish. Đây chưa phải storage tile, GPU hoặc đảm bảo độ trễ UI đã đo.

Fill M4 theo [0015](decisions/0015-exact-flood-fill.md): session phụ thuộc tools để tính vùng nối bốn hướng, đúng RGBA8 trên snapshot worker. Poll owner kiểm tra lại Version rồi commit một WritePixels qua cùng validated command API; không có mutation trên worker. No-op giữ revision/history/redo; cancel trước commit ngăn sửa; stale trả lỗi, không tự rebase. UI và MCP dùng Action::Fill/JobOutput::Filled chung, gateway phát Updated đúng một lần khi có pixel thay đổi.

Rectangle region theo [0016](decisions/0016-rectangle-region.md), mở rộng bởi [0017](decisions/0017-rectangle-mask.md), là overlay UI tạm gắn DocumentRef/generation/layer. Geometry hoàn tất giữ qua revision/tool; gesture vẫn pin Version. Stroke lọc từng pixel Bresenham theo mask; Fill nhận region tùy chọn và worker giới hạn duyệt vùng trước owner commit. Fill/Clear region gửi một WritePixels qua session; MCP dùng batch/solid rect hoặc fill.region. Không đổi core/project v1 và không có shared selection giữa client.

Flip horizontal/vertical theo [0018](decisions/0018-region-flip.md) tính hoán vị RGBA trên tools worker, nhận Action::Flip và trả JobOutput::Flipped. Owner poll kiểm tra Version rồi commit một WritePixels; no-op giữ revision/history/redo, không phát event. UI/MCP dùng chung contract và slot pixel job/cancel của UI phục vụ cả Fill/Flip. Không thay format hoặc tăng giới hạn bộ nhớ.

Transfer theo [0020](decisions/0020-deferred-cut.md): session giữ một clipboard raster bất biến tối đa một layer 4 MiB, ID tăng theo publication và metadata Source Version/layer/region/cut. Copy/cut worker chụp snapshot, owner publish không sửa pixel/history. Paste copy pin Arc/ID; paste cut kiểm tra source còn mở/đúng revision và clipboard ID hiện hành rồi mới clear/paste và tiêu thụ clipboard. Cùng document dùng một batch/undo group, hỗ trợ overlap và khác layer. Khác document owner dùng core validate_batch chung validation với apply để preflight cả hai trước commit trong một dispatch; event và undo vẫn riêng theo document. ClearClipboard hủy đúng ID; không còn Move riêng. UI hiện nguồn nét đứt, click đặt góc trên trái đích, Esc hủy mode. Paste thành công bỏ selection/viền nguồn/marker đích, kể cả no-op; failed Paste giữ vùng chọn. Copy vẫn giữ clipboard phiên. Query Clipboard/roko_session chỉ trả metadata. Clipboard không lưu project/history và không đi qua Windows clipboard; ô text giữ clipboard OS. Dependency policy và giới hạn canvas/history không đổi.

MCP headless dùng rmcp với stdio bounded line 24 MiB; sáu tool vào cùng session owner, ảnh preview là PNG image content do IO/session worker encode. Tool file bị giới hạn trong root cấu hình. Schema dùng decimal-string cho u64 và base64/solid region cho pixel. Xem quyết định 0004 để biết lỗi, replay, path policy và giới hạn.

Bridge M3b nhận stdio qua sidecar --connect rồi chuyển lệnh tới owner qua IPC authenticated. M3c đã kiểm chứng raw MCP client/process sidecar sửa document đang hiển thị trong desktop thật. Headless --root vẫn có owner độc lập. Native Codex attached đã có bằng chứng trực tiếp M3d ở 0008; raw client trước đó là bằng chứng độc lập.

Trong M2 chưa có UI, headless session có thể là document owner. Khi thêm UI, giữ nguyên command semantics và chỉ đổi cách kết nối tới owner.

## Các hợp đồng còn cần chốt ở M2b/M3

- Mapping request đa nguồn, quyền IPC và resume đã triển khai tại M3a/M3b; còn nghiệm thu native attached trong desktop và reconnect khi cửa sổ thực sự chạy.
- Mapping tọa độ màn hình sang pixel phải có quy tắc làm tròn/zoom/pan/DPI được kiểm tra trong UI.
- Core commands có thể replay xác định. File/PNG export là tác dụng ngoài document, báo kết quả riêng và không giả vờ được hoàn tác bằng document undo.
- Preview phải gắn document ID/revision và thông số crop/scale để client biết mình đang nhìn dữ liệu nào.
- Capability và tool schema phản ánh phần đã triển khai. Không quảng bá rig/VFX chưa tồn tại.

Rotate 90° theo [0021](decisions/0021-region-rotate.md) dùng RotationDirection/Action::Rotate và JobOutput::Rotated. Tools đọc snapshot rồi tính bounding WritePixels cho hợp nguồn/đích; giữ góc trên trái, đổi width/height, clear source rồi thay byte destination. Ngoài hợp được giữ nguyên; đích vượt canvas từ chối toàn bộ. Worker không sửa document; owner poll kiểm tra Version kể cả no-op, commit một undo group và phát Updated khi có thay đổi. UI dùng slot pixel job chung và cập nhật selection theo destination khi thành công. Không đổi clipboard, project v1, dependency hoặc giới hạn storage/history.

Resize vùng chọn theo [0022](decisions/0022-region-resize.md) giữ góc trên trái/canvas và lấy mẫu nearest-neighbor theo tâm pixel bằng số nguyên. Tools đọc snapshot, clear nguồn và ghi đích trong một bounding WritePixels, giữ phần trống bounding box và mọi RGBA ngoài hợp. Action::Resize/JobOutput::Resized dùng worker/poll owner chung; owner kiểm tra Version cả no-op trước commit, một undo group/Updated khi bytes đổi. UI nhập width/height với draft theo document/layer/rectangle, cập nhật selection theo đích khi thành công. Không đổi format, clipboard, dependency hoặc limits.

Resize handles theo [0023](decisions/0023-resize-handles.md) mở rộng tools/session bằng destination rectangle và preview resize chỉ đọc. Preview worker dùng snapshot dựng document ảo, cùng validated plan/compositor CPU, trả ResizePreview với source Version và destination; owner poll kiểm tra source còn đúng, không phát Updated hoặc sửa history. UI giữ epoch gesture, coalesce candidate/throttle và một job preview, texture dự đoán riêng với committed preview. Thả chuột gọi ResizeTo với source Version đã pin. UI không lấy pixel từ texture để commit. Không đổi project format, package/dependency hoặc các budget hiện có.

## Hướng AI

Mặc định ứng dụng đóng vai MCP server cho AI client bên ngoài. Chưa cần tích hợp LLM hoặc thanh toán API trong ứng dụng.

Ảnh sinh từ provider là một asset đầu vào được nhập qua command; worker/model không trực tiếp thay đổi document. Mọi tác vụ AI cần vòng đọc → quan sát → sửa → preview → kiểm tra.

## M3d — Resources cho AI

Attached MCP đã có read-only resources qua bridge: roko://session/snapshot lấy cursor/documents atomically; roko://session/changes?cursor=<u64> trả event metadata sau cursor. Ring 256 entries, RESYNC_REQUIRED khi cursor cũ và INVALID_CURSOR khi vượt hiện tại. TTL 0/private, không pixel, không cấp mutation ID hoặc commit job. Headless giữ tools-only. Chi tiết ở [0008](decisions/0008-attached-change-resources.md). Native Codex attached và resources đã có tool call trực tiếp, UI undo/native redo cùng owner và PNG preview/export cùng hash theo 0008; desktop/raw IPC đã kiểm chứng M3c.

UI xử lý STALE_REVISION của StartPreview nền bằng snapshot mới; không coi đó là mutation thất bại và không gửi lại edit. Lỗi stale của mutation vẫn hiển thị. Hợp đồng cùng owner/version và namespace request ID không thay đổi; xem quyết định 0009.

Profiling UI opt-in ở desktop theo 0010: Version observations chỉ đọc, capture bounded và ghi JSON ngoài callback frame; serde_json chỉ thêm tại executable desktop. Metric CPU callback và metadata-to-paint-queue không thay protocol MCP, không đại diện GPU/presentation/input-to-photon.

Compositor CPU dùng bảng decode sRGB 256 f64 khởi tạo từ công thức gốc và bỏ đóng góp alpha 0 theo 0011. Encode/rounding, layer order và document pixels giữ nguyên; renderer vẫn là reference CPU. Benchmark tách composite/PNG/launch/session là test opt-in, không thêm clock hoặc log vào worker production.

GPU/presentation được đo ngoài sản phẩm bằng PresentMon ETW lọc PID theo 0012. QPC window trong workload report chỉ phân nhóm present, không thêm protocol hoặc liên kết GPU frame với document revision. Không coi DisplayLatency/idle interval là input-to-photon hoặc FPS sản phẩm; input metric NA tiếp tục là chưa kiểm chứng.

Nghiệm thu input có guard verification RequireInputSamples theo 0013: cả hai input metric phải có sample số trên displayed row, nếu thiếu thì không tạo summary yêu cầu input. Đây là kiểm tra evidence ngoài sản phẩm, không thêm input giả hoặc thay đường command/session.
