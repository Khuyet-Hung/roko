# Kiến trúc dự kiến

Status: M1 headless core đã triển khai; GPU, GUI và MCP vẫn là thiết kế dự kiến.

## Ranh giới module

| Module dự kiến | Trách nhiệm |
| --- | --- |
| roko-core | Document, entity IDs, command validation, revision, history |
| roko-render | Composite/preview; lấy snapshot, không sở hữu logic chỉnh sửa |
| roko-io | Project format có version, PNG, spritesheet; kiểm tra dữ liệu nhập |
| roko-mcp | Adapter rmcp, schema, giới hạn payload, lỗi, kết nối document owner |
| roko-app | UI, input mapping, session/document owner, job orchestration |

Chỉ tạo crate khi có code sử dụng; có thể bắt đầu bằng core + một binary để tránh workspace rỗng nhiều lớp.

Các crate hiện có: core, render (CPU reference), io và cli. `roko-app`/`roko-mcp` chưa tạo. Core chỉ phụ thuộc thiserror; serde/schema và file IO nằm ngoài core.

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

UI hoặc MCP → command đã validate → một document owner → commit và tăng revision → history → preview mới.

MCP stdio là phương án đầu tiên. Cách bridge vào editor cần được kiểm chứng bằng spike: server/sidecar nhận stdio từ client rồi chuyển lệnh tới session qua IPC cục bộ có xác thực phiên. Chọn loại IPC sau khi thử Windows; không mở remote server trong milestone đầu.

Trong M2 chưa có UI, headless session có thể là document owner. Khi thêm UI, giữ nguyên command semantics và chỉ đổi cách kết nối tới owner.

## Các hợp đồng cần chốt ở M1/M2

- Tọa độ document dùng pixel, gốc trên trái, x sang phải, y xuống dưới; mô tả rõ cạnh vùng chọn và quy tắc làm tròn từ UI.
- Đề xuất ban đầu: RGBA8, lưu màu sRGB và alpha không premultiply; renderer phải chuyển đổi tường minh nếu cần premultiply/linear blending. Thêm fixture kiểm tra viền bán trong suốt.
- Kích thước canvas, region và payload có giới hạn cụ thể; kiểm tra overflow và độ dài buffer trước cấp phát.
- Mỗi mutation chỉ áp dụng khi expected_revision hợp lệ; lỗi trả revision hiện tại.
- Một batch là atomic và tương ứng một đơn vị undo; không có commit một phần khi validation thất bại.
- Request ID chống thực thi lặp trong phạm vi phiên với thời hạn/cache được mô tả rõ. Retry cùng ID khác nội dung phải báo lỗi.
- Undo/redo cũng là mutation và tăng revision; không đưa revision trở về giá trị lịch sử.
- Core commands có thể replay xác định. File/PNG export là tác dụng ngoài document, báo kết quả riêng và không giả vờ được hoàn tác bằng document undo.
- Project format có version; lưu qua temporary file và thay thế an toàn. Không coi PNG là project format.
- Preview phải gắn document ID/revision và thông số crop/scale để client biết mình đang nhìn dữ liệu nào.
- Capability và tool schema phản ánh phần đã triển khai. Không quảng bá rig/VFX chưa tồn tại.

## Hướng AI

Mặc định ứng dụng đóng vai MCP server cho AI client bên ngoài. Chưa cần tích hợp LLM hoặc thanh toán API trong ứng dụng.

Ảnh sinh từ provider là một asset đầu vào được nhập qua command; worker/model không trực tiếp thay đổi document. Mọi tác vụ AI cần vòng đọc → quan sát → sửa → preview → kiểm tra.
