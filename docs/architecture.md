# Kiến trúc và hợp đồng kỹ thuật

Status: core, session và MCP headless đã triển khai; GPU, GUI và desktop IPC vẫn là thiết kế dự kiến.

## Ranh giới module

[Phạm vi sản phẩm](product-scope.md), [cấu trúc repository](repository-layout.md) và [roadmap](roadmap.md) xác định quy mô, quyền sở hữu và điều kiện nghiệm thu. `config/architecture.json` là registry package và allowlist dependency được kiểm tra tự động.

Các package active: core, render CPU, io, session, mcp, CLI/MCP executable trong apps và roko-check trong tools. Tools/ui/vfx/rig cùng executable desktop là planned. Quyết định nằm trong [0001](decisions/0001-workspace-boundaries.md), [0003](decisions/0003-session-requests-and-jobs.md) và [0004](decisions/0004-headless-mcp.md).

## Hợp đồng M1 đã triển khai

- RGBA8 lưu sRGB với alpha không premultiply. `WritePixels` thay byte chính xác, kể cả RGB khi alpha bằng 0. Không tự clip vùng vượt canvas.
- Layer xếp từ dưới lên. Compositor CPU thực hiện source-over trong linear light rồi đổi sang sRGB; PNG gắn sRGB metadata. Pixel ẩn trong project được giữ; composite alpha 0 được chuẩn hóa RGB 0.
- ID document là chuỗi không rỗng tối đa 128 byte, không control character, do caller cấp; session sau này chịu trách nhiệm tránh trùng ID giữa các document đang mở. ID layer u64 tăng theo high-water mark, không tái sử dụng sau undo. High-water mark được lưu trong project.
- Region có gốc trên trái, cạnh phải/dưới không bao gồm. Canvas mỗi chiều 1..1024; tối đa 16 layer. Batch 1..128 lệnh, tối đa 16 MiB payload pixel. Mọi batch được validate toàn bộ trước khi apply.
- Revision tăng một lần cho mỗi batch/undo/redo thành công. Mutation lỗi không thay state/history/revision. Revision u64 cạn sẽ từ chối sửa. Core chưa có request deduplication; đây là việc của session/MCP ở M2.
- Undo lưu vùng pixel qua swap delta, không clone toàn canvas. Mỗi batch là một nhóm; tối đa 128 nhóm và 64 MiB ngân sách lịch sử (tính cả dự phòng tái tạo layer). Khi vượt giới hạn sẽ bỏ nhóm cũ nhất. Lệnh mới thành công xóa nhánh redo; lệnh lỗi giữ nguyên redo.
- Project v1: magic 8 byte `ROKO2D\r\n`, version u32 LE, độ dài metadata u32 LE, JSON metadata tối đa 64 KiB, rồi raw RGBA cho từng layer. Không có pixel trong JSON, không nén, không lưu history. Bắt buộc EOF sau block cuối; version lạ và metadata dư trường bị từ chối.
- File lưu/xuất qua tempfile cùng thư mục, flush/sync rồi persist thay thế. Không bảo đảm khôi phục sau mọi trường hợp mất điện/filesystem lỗi; chưa có autosave hoặc recovery journal.
- Renderer hiện là CPU reference để kiểm chứng màu/alpha, chưa tối ưu GPU. Demo preview chỉ dùng nearest-neighbor 8x; chưa có screen-to-document input mapping.

## Luồng sửa đổi

Luồng hiện tại: CLI → session owner → command đã validate → commit và tăng revision → history. UI/MCP sẽ gọi cùng session. CLI không còn phụ thuộc trực tiếp core/render/io.

M2a bổ sung SessionId UUID, DocumentRef có generation và Version có revision; đóng/mở lại không nhận handle cũ. Request được so sánh nội dung chính xác, cache có giới hạn và high-water mark để từ chối replay đã hết hạn. Giới hạn, lỗi và thời hạn nằm trong quyết định 0003.

Layer chia sẻ dense pixel buffer bất biến bằng Arc; sửa dùng copy-on-write. Snapshot cho worker giữ đúng revision mà không clone toàn raster trên owner. Open/read, render, encode và sync file tạm chạy trên worker. Session poll tiếp nhận kết quả và commit staged file hoặc document mở mới. Cancel trước commit cấm publish. Đây chưa phải storage tile, GPU hoặc đảm bảo độ trễ UI đã đo.

MCP headless dùng rmcp với stdio bounded line 24 MiB; sáu tool vào cùng session owner, ảnh preview là PNG image content do IO/session worker encode. Tool file bị giới hạn trong root cấu hình. Schema dùng decimal-string cho u64 và base64/solid region cho pixel. Xem quyết định 0004 để biết lỗi, replay, path policy và giới hạn.

Bridge vào editor cần kiểm chứng ở M3: server/sidecar nhận stdio rồi chuyển lệnh tới session qua IPC cục bộ có xác thực phiên. Headless server hiện có owner độc lập; chưa thể coi đó là điều khiển document đang hiển thị trong GUI.

Trong M2 chưa có UI, headless session có thể là document owner. Khi thêm UI, giữ nguyên command semantics và chỉ đổi cách kết nối tới owner.

## Các hợp đồng còn cần chốt ở M2b/M3

- Mapping namespace request có thứ tự của session sang định danh từ nhiều nguồn UI/MCP; quyền kết nối/IPC và reconnect.
- Mapping tọa độ màn hình sang pixel phải có quy tắc làm tròn/zoom/pan/DPI được kiểm tra trong UI.
- Core commands có thể replay xác định. File/PNG export là tác dụng ngoài document, báo kết quả riêng và không giả vờ được hoàn tác bằng document undo.
- Preview phải gắn document ID/revision và thông số crop/scale để client biết mình đang nhìn dữ liệu nào.
- Capability và tool schema phản ánh phần đã triển khai. Không quảng bá rig/VFX chưa tồn tại.

## Hướng AI

Mặc định ứng dụng đóng vai MCP server cho AI client bên ngoài. Chưa cần tích hợp LLM hoặc thanh toán API trong ứng dụng.

Ảnh sinh từ provider là một asset đầu vào được nhập qua command; worker/model không trực tiếp thay đổi document. Mọi tác vụ AI cần vòng đọc → quan sát → sửa → preview → kiểm tra.
