# roko-tools

Trạng thái: active M3c. Thuật toán stroke pencil/eraser tạo Command; không commit document, không có UI/filesystem/transport hoặc document owner.

Stroke::new pin kích thước, layer ID và RGBA8. sample nối Bresenham giữa hai điểm trong canvas; lift ngắt segment khi con trỏ rời canvas. Tọa độ sai bị từ chối, không clip vào biên. pixels/color/layer chỉ phục vụ overlay gesture. finish tạo các run ngang chỉ gồm pixel đã chạm, không fill bounding rectangle. Caller gửi toàn bộ command bằng một Action::Edit với Version đã pin từ lúc bắt đầu.

Giới hạn stroke 65536 pixel và 128 run/batch. Vượt giới hạn trả Error::Limit, caller hủy toàn stroke; không chia thành nhiều undo group. Eraser dùng [0,0,0,0] và giữ nguyên byte pixel ngoài stroke. Chưa có selection/transform/brush pressure.

flood_fill nhận snapshot/layer/seed/RGBA8, nối bốn hướng và so đúng cả hidden RGB. FillPlan trả một WritePixels bounding rectangle giữ nguyên lỗ, hoặc None khi cùng màu. Session gọi trên worker và kiểm tra Version trước commit. Fill hỗ trợ toàn canvas 1024×1024, không chịu giới hạn run của stroke. Hợp đồng và ngân sách bộ nhớ: [0015](../../docs/decisions/0015-exact-flood-fill.md).

Test kiểm tra pixel/hidden RGB chính xác, line interpolation, lifted segments, eraser, giới hạn và một lần undo/redo cho cả stroke. Hợp đồng: [0007](../../docs/decisions/0007-desktop-pixel-editor.md).

Stroke::with_region và flood_fill_in hỗ trợ mask Rect tùy chọn, validate trong canvas và không chấp nhận vùng rỗng. Stroke lọc từng pixel nội suy, flood chỉ duyệt trong vùng và từ chối seed ngoài vùng trước no-op. Giữ nguyên byte ngoài mask, kể cả RGB ẩn. Hợp đồng: [0017](../../docs/decisions/0017-rectangle-mask.md).

flip_region nhận Document/layer/Rect/FlipAxis, trả FlipPlan gồm command tùy chọn và changed_pixels. Horizontal/Vertical đảo đúng byte trong rectangle, không đổi vùng ngoài/layer khác; đối xứng trả None. Session gọi trên worker và kiểm tra Version trước commit; test dùng hoán vị độc lập và hidden RGB. Xem [0018](../../docs/decisions/0018-region-flip.md).

copy_region trả RasterBlock bất biến, clear_region/paste_region trả RegionPlan cho tối đa một WritePixels. cut_paste_region trả command batch: cùng layer clear/paste snapshot hỗ trợ overlap, khác layer tối đa hai commands. Paste thay byte; vùng ngoài hai rectangle giữ nguyên. Không còn API move_region riêng. Rect và buffer sai bị từ chối, không clip; no-op không có command. Session sở hữu clipboard và commit, tools không giữ clipboard global hoặc truy cập OS. Hợp đồng: [0020](../../docs/decisions/0020-deferred-cut.md).
