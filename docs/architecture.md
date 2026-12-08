# Kiến trúc và hợp đồng kỹ thuật

Status: M1 headless core đã triển khai; GPU, GUI và MCP vẫn là thiết kế dự kiến.

## Ranh giới module

[Phạm vi sản phẩm](product-scope.md), [cấu trúc repository](repository-layout.md) và [roadmap](roadmap.md) xác định quy mô, quyền sở hữu và điều kiện nghiệm thu. `config/architecture.json` là registry package và allowlist dependency được kiểm tra tự động.

Các package active: core, render CPU, io, CLI trong apps và roko-check trong tools. Session/tools/ui/mcp/vfx/rig cùng executable desktop/MCP là planned, có thư mục trách nhiệm nhưng chưa có manifest/API. Quyết định nằm trong [0001](decisions/0001-workspace-boundaries.md).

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

Luồng đích: UI/MCP/CLI → session owner → command đã validate → commit và tăng revision → history → preview mới. Lõi M1 hiện được gọi trực tiếp bởi CLI; tại M2a cần chuyển CLI sang session.

MCP stdio là phương án đầu tiên. Cách bridge vào editor cần được kiểm chứng bằng spike: server/sidecar nhận stdio từ client rồi chuyển lệnh tới session qua IPC cục bộ có xác thực phiên. Chọn loại IPC sau khi thử Windows; không mở remote server trong milestone đầu.

Trong M2 chưa có UI, headless session có thể là document owner. Khi thêm UI, giữ nguyên command semantics và chỉ đổi cách kết nối tới owner.

## Các hợp đồng còn cần chốt ở M2/M3

- Session identity, lựa chọn document và thời hạn snapshot phải rõ để không lẫn project/phiên.
- Mapping tọa độ màn hình sang pixel phải có quy tắc làm tròn/zoom/pan/DPI được kiểm tra trong UI.
- Request ID chống thực thi lặp trong phạm vi phiên với thời hạn/cache được mô tả rõ. Retry cùng ID khác nội dung phải báo lỗi.
- Core commands có thể replay xác định. File/PNG export là tác dụng ngoài document, báo kết quả riêng và không giả vờ được hoàn tác bằng document undo.
- Preview phải gắn document ID/revision và thông số crop/scale để client biết mình đang nhìn dữ liệu nào.
- Capability và tool schema phản ánh phần đã triển khai. Không quảng bá rig/VFX chưa tồn tại.

## Hướng AI

Mặc định ứng dụng đóng vai MCP server cho AI client bên ngoài. Chưa cần tích hợp LLM hoặc thanh toán API trong ứng dụng.

Ảnh sinh từ provider là một asset đầu vào được nhập qua command; worker/model không trực tiếp thay đổi document. Mọi tác vụ AI cần vòng đọc → quan sát → sửa → preview → kiểm tra.
