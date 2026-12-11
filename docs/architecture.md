# Kiến trúc và hợp đồng kỹ thuật

## Thiết kế M3 đã chọn

[Quyết định 0005](decisions/0005-desktop-session-bridge.md) xác định desktop giữ owner trên thread riêng, gateway cấp request ID nội bộ cho nhiều logical client, bridge TCP loopback có xác thực và sidecar MCP attached. IPC triển khai M3b; UI/event ring active M3c theo [0007](decisions/0007-desktop-pixel-editor.md). UI dùng snapshot/changes rồi yêu cầu preview đúng Version, không giữ mutable document riêng. File commit vẫn chỉ qua explicit poll trên owner. Hợp đồng headless M2b giữ nguyên.

M3a có Gateway/GatewayHost trong roko-session; IPC/auth/resume active M3b. M3c bổ sung event ring 256 metadata changes và atomic Snapshot/Changes, không có pixel trong event. Replay/lỗi/query không phát event; open chỉ phát khi owner poll nhận document. Ring có ngân sách riêng ngoài replay cache; chưa đo peak RSS hoặc cam kết latency UI.

Status: core/session, gateway/IPC, MCP và desktop pixel UI đã triển khai. Desktop dùng eframe/egui 0.38 và wgpu DX12 trên Windows. Render document vẫn là CPU reference; GPU chỉ hiển thị texture preview, không sở hữu state hoặc thay byte document.

M3b triển khai roko-bridge theo [0006](decisions/0006-attached-bridge-implementation.md): std::net TCP loopback trên worker riêng, endpoint DACL private, token/resume 256 bit, framing bounded và PNG binary. apps/roko-session-host chạy owner thật trước GUI; desktop tái sử dụng hai host library trong process cửa sổ. Attached sidecar không tạo Session hoặc fallback khi owner mất. Headless và attached dùng chung schema/convert/output; bridge không phụ thuộc MCP. PollState nhận job status/settled cùng một owner dispatch. IPC đã kiểm chứng bằng subprocess; desktop/raw IPC đạt tại M3c; native Codex attached/resources đạt tại M3d theo 0008.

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
- Project hiện tại v4 (0028), reader hỗ trợ v1/v2/v3: magic 8 byte `ROKO2D\r\n`, version u32 LE, độ dài metadata u32 LE, JSON metadata tối đa 64 KiB, rồi raw RGBA cho từng cel theo frame order/layer order. V2 thêm palette bắt buộc; v3 thêm animation metadata; v4 thêm tags. V1 dùng tám màu mặc định; v1/v2 mở thành frame ID 1/100 ms; v1–v3 có tags rỗng. Không có pixel trong JSON, không nén, không lưu history. Bắt buộc EOF sau block cuối; version lạ và metadata dư trường bị từ chối.
- File lưu/xuất qua tempfile cùng thư mục, flush/sync rồi persist thay thế. Autosave desktop theo 0030 lưu snapshot qua shared gateway/session, có UI mở phục hồi; chưa có persistent request journal hoặc bảo đảm khôi phục sau mọi trường hợp mất điện/filesystem lỗi.
- Renderer document là CPU reference để kiểm chứng màu/alpha. M1 demo dùng nearest-neighbor 8x; M3c desktop bổ sung nearest texture, screen-to-document mapping, pan và physical integer zoom 1..64. GPU canvas không thay renderer document hoặc storage.

## Luồng sửa đổi

Spritesheet theo [0029](decisions/0029-spritesheet-export.md): Action::ExportSpritesheet chụp toàn animation/Version, IO composite từng frame vào grid full-canvas, giới hạn cạnh 8192/RGBA 64 MiB/JSON 64 KiB độc lập với project v4. PNG sRGB/straight RGBA và metadata schema roko.spritesheet v1 gồm frame ID/rect/duration, tag ID và index inclusive. Worker stage sheet.png/sheet.json trong TempDir cùng parent; owner poll mới rename cả thư mục `.spritesheet` mới. Cancel ack trước commit chặn publish, worker xong chưa phải commit. Đích có sẵn bị từ chối, không dùng hai file persist giả atomic pair; Windows rename không replace directory, race filesystem/cross-platform/crash durability được ghi ở 0029. Job artifact giữ Version snapshot dù document được sửa sau khi job nhận. UI/MCP dùng cùng session/root/extension/replay path, không sửa document/history hoặc đánh dấu saved. Job status/result tách vào session/job_status.rs; owner/metadata.rs dựng DocumentInfo, không đổi public contract. Export limits trong architecture.json được đối chiếu bằng IO tests.

Tag animation theo [0028](decisions/0028-animation-tags.md): core giữ tối đa 64 Tag có ID/high-water u64, tên duy nhất UTF-8 tối đa 128 byte và hai frame ID mốc inclusive theo timeline. CreateTag/UpdateTag/DeleteTag qua batch/session/history; delete frame mốc bị từ chối đến khi tag đổi/xóa trước trong batch. Undo không hạ high-water, snapshot giữ tags và RGBA nguyên. History tag reserve max(bytes danh sách trước,sau), metadata tối đa 10240 byte tên/trường trước overhead; không nâng raster/history budget. Project writer v4 thêm tags bắt buộc, reader v1/v2/v3 dùng rỗng, framing/raw cel không đổi; policy storage ghi version/limits mới. Session/bridge/MCP trả metadata/affected_tag_ids và ba command chung. UI tag editor và Playback range All frames/tag là client state; clock/cache chỉ lấy slice frames của tag, đổi scope dừng playback, onion vẫn lấy neighbor toàn timeline.

Onion skin theo [0027](decisions/0027-onion-skin.md) thuộc UI client: một frame liền trước/sau, không wrap, nhuộm đỏ/xanh và alpha theo opacity, vẽ dưới preview hiện tại. Controller dùng chung một preview job qua session, ưu tiên frame hiện tại và tái sử dụng playback cache; cache onion riêng tối đa hai RGBA/8 MiB, bỏ PNG, pin Version/frame/context. Đổi opacity giữ pixel cache và chỉ dựng lại texture; lỗi dừng tải neighbor đến khi context/settings đổi. Playback hoặc preview resize dự đoán ẩn ghost. Export/save không lấy pixel UI, project/session/MCP/dependency policy giữ nguyên.

Playback UI theo [0026](decisions/0026-animation-playback.md) giữ đồng hồ monotonic và frame riêng của client, không gửi mutation hoặc đổi project format. Trước khi phát, controller tải tuần tự preview pin Version/frame qua session hiện có; cache chỉ giữ RGBA, tối đa 64 MiB cho cả animation, từ chối Play trước job nếu vượt trần. Repaint dùng thời điểm hết duration tiếp theo; callback trễ chọn frame theo tổng elapsed, không kéo dài animation do cộng sai lệch. Loop/Pause, đổi frame bằng tay, mất focus, revision/document thay đổi hoặc lỗi dừng playback; canvas chặn input nhưng không dim ảnh. Không đổi package/dependency policy.

Frame/cel theo [0025](decisions/0025-frame-cel-timing.md): Document sở hữu 1..64 frame ID ổn định và duration 1..60000 ms. Mỗi frame có cel RGBA theo layer chung, Arc/COW; tổng raster logic của mọi cel tối đa 64 MiB. Duplicate chia sẻ Arc nhưng sửa độc lập; history reserve raster của frame trong ngân sách 64 MiB cũ. Command CreateFrame/DeleteFrame/SetFrameDuration/WriteCelPixels chung preflight/batch/history. WritePixels cũ nhắm frame đầu theo thứ tự. Session OnFrame chỉ scope một lớp với pin Version và frame ID, không có frame đang xem toàn cục. Worker snapshot giữ tất cả frame/Arc và view frame riêng; preview gắn Version/frame. Clipboard pin source frame, cut giữa frame cùng document commit một batch. UI timeline giữ selection client và không dùng preview sai frame/cùng revision. Project writer v3 có animation metadata và raw RGBA frame-order/layer-order, reader v1/v2 chuyển thành frame 1/100 ms. Policy storage trong architecture.json được đối chiếu với core/format bởi IO tests; package/dependency không đổi.

Palette M4 theo [0024](decisions/0024-project-palette.md): core Document giữ tối đa 256 swatch RGBA8 có thứ tự; Command::SetPalette dùng cùng validation/batch/history, không ánh xạ lại raster. History swap bảng màu, dự phòng max(số màu trước, sau) × 4 byte trong ngân sách cũ. Session metadata và worker snapshot giữ palette; UI/MCP batch dùng chung Action::Edit. Project writer v2 thêm palette bắt buộc trong JSON metadata, reader vẫn mở v1 bằng tám màu mặc định; giới hạn metadata/raw raster/framing/EOF không đổi. Đây là mở rộng format đã version hóa; package/dependency policy không đổi.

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

- Mapping request đa nguồn, quyền IPC và resume đã triển khai tại M3a/M3b; desktop/raw IPC và native attached/resources đã nghiệm thu tại M3c/M3d.
- Mapping tọa độ màn hình sang pixel phải có quy tắc làm tròn/zoom/pan/DPI được kiểm tra trong UI.
- Core commands có thể replay xác định. File/PNG export là tác dụng ngoài document, báo kết quả riêng và không giả vờ được hoàn tác bằng document undo.
- Preview phải gắn document ID/revision và thông số crop/scale để client biết mình đang nhìn dữ liệu nào.
- Capability và tool schema phản ánh phần đã triển khai. Không quảng bá rig/VFX chưa tồn tại.

Rotate 90° theo [0021](decisions/0021-region-rotate.md) dùng RotationDirection/Action::Rotate và JobOutput::Rotated. Tools đọc snapshot rồi tính bounding WritePixels cho hợp nguồn/đích; giữ góc trên trái, đổi width/height, clear source rồi thay byte destination. Ngoài hợp được giữ nguyên; đích vượt canvas từ chối toàn bộ. Worker không sửa document; owner poll kiểm tra Version kể cả no-op, commit một undo group và phát Updated khi có thay đổi. UI dùng slot pixel job chung và cập nhật selection theo destination khi thành công. Không đổi clipboard, project v1, dependency hoặc giới hạn storage/history.

Resize vùng chọn theo [0022](decisions/0022-region-resize.md) giữ góc trên trái/canvas và lấy mẫu nearest-neighbor theo tâm pixel bằng số nguyên. Tools đọc snapshot, clear nguồn và ghi đích trong một bounding WritePixels, giữ phần trống bounding box và mọi RGBA ngoài hợp. Action::Resize/JobOutput::Resized dùng worker/poll owner chung; owner kiểm tra Version cả no-op trước commit, một undo group/Updated khi bytes đổi. UI nhập width/height với draft theo document/layer/rectangle, cập nhật selection theo đích khi thành công. Không đổi format, clipboard, dependency hoặc limits.

Resize handles theo [0023](decisions/0023-resize-handles.md) mở rộng tools/session bằng destination rectangle và preview resize chỉ đọc. Preview worker dùng snapshot dựng document ảo, cùng validated plan/compositor CPU, trả ResizePreview với source Version và destination; owner poll kiểm tra source còn đúng, không phát Updated hoặc sửa history. UI giữ epoch gesture, coalesce candidate/throttle và một job preview, texture dự đoán riêng với committed preview. Thả chuột gọi ResizeTo với source Version đã pin. UI không lấy pixel từ texture để commit. Không đổi project format, package/dependency hoặc các budget hiện có.

## Hướng AI

Gate Godot theo [0031](decisions/0031-godot-spriteframes-import.md): addon GDScript ở `tools/godot` nhận bản sao `.rokosheet` của neutral metadata v1, validate bounded rồi tạo SpriteFrames/AtlasTexture native với RGBA8 embedded. Không thêm dependency Godot vào Rust/core/session hoặc đổi export/project format. Animation `all_frames` và `tag_<id>` giữ thời lượng mỗi frame; tag display names/source IDs là metadata. Reimport được yêu cầu rõ ràng sau khi thay cả PNG/manifest, không dựa vào timestamp copy hoặc giả atomic publication phía engine. Policy `godot` ghi path/status/tested version; tooling checker yêu cầu implementation và test entry points hiện hữu.

Mặc định ứng dụng đóng vai MCP server cho AI client bên ngoài. Chưa cần tích hợp LLM hoặc thanh toán API trong ứng dụng.

Ảnh sinh từ provider là một asset đầu vào được nhập qua command; worker/model không trực tiếp thay đổi document. Mọi tác vụ AI cần vòng đọc → quan sát → sửa → preview → kiểm tra.

## M3d — Resources cho AI

Attached MCP đã có read-only resources qua bridge: roko://session/snapshot lấy cursor/documents atomically; roko://session/changes?cursor=<u64> trả event metadata sau cursor. Ring 256 entries, RESYNC_REQUIRED khi cursor cũ và INVALID_CURSOR khi vượt hiện tại. TTL 0/private, không pixel, không cấp mutation ID hoặc commit job. Headless giữ tools-only. Chi tiết ở [0008](decisions/0008-attached-change-resources.md). Native Codex attached và resources đã có tool call trực tiếp, UI undo/native redo cùng owner và PNG preview/export cùng hash theo 0008; desktop/raw IPC đã kiểm chứng M3c.

UI xử lý STALE_REVISION của StartPreview nền bằng snapshot mới; không coi đó là mutation thất bại và không gửi lại edit. Lỗi stale của mutation vẫn hiển thị. Hợp đồng cùng owner/version và namespace request ID không thay đổi; xem quyết định 0009.

Profiling UI opt-in ở desktop theo 0010: Version observations chỉ đọc, capture bounded và ghi JSON ngoài callback frame; serde_json chỉ thêm tại executable desktop. Metric CPU callback và metadata-to-paint-queue không thay protocol MCP, không đại diện GPU/presentation/input-to-photon.

Compositor CPU dùng bảng decode sRGB 256 f64 khởi tạo từ công thức gốc và bỏ đóng góp alpha 0 theo 0011. Encode/rounding, layer order và document pixels giữ nguyên; renderer vẫn là reference CPU. Benchmark tách composite/PNG/launch/session là test opt-in, không thêm clock hoặc log vào worker production.

GPU/presentation được đo ngoài sản phẩm bằng PresentMon ETW lọc PID theo 0012. QPC window trong workload report chỉ phân nhóm present, không thêm protocol hoặc liên kết GPU frame với document revision. Không coi DisplayLatency/idle interval là input-to-photon hoặc FPS sản phẩm; input metric NA tiếp tục là chưa kiểm chứng.

Nghiệm thu input có guard verification RequireInputSamples theo 0013: cả hai input metric phải có sample số trên displayed row, nếu thiếu thì không tạo summary yêu cầu input. Đây là kiểm tra evidence ngoài sản phẩm, không thêm input giả hoặc thay đường command/session.
