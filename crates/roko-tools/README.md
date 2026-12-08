# roko-tools

Trạng thái: active M3c. Thuật toán stroke pencil/eraser tạo Command; không commit document, không có UI/filesystem/transport hoặc document owner.

Stroke::new pin kích thước, layer ID và RGBA8. sample nối Bresenham giữa hai điểm trong canvas; lift ngắt segment khi con trỏ rời canvas. Tọa độ sai bị từ chối, không clip vào biên. pixels/color/layer chỉ phục vụ overlay gesture. finish tạo các run ngang chỉ gồm pixel đã chạm, không fill bounding rectangle. Caller gửi toàn bộ command bằng một Action::Edit với Version đã pin từ lúc bắt đầu.

Giới hạn 65536 pixel và 128 run/batch. Vượt giới hạn trả Error::Limit, caller hủy toàn stroke; không chia thành nhiều undo group. Eraser dùng [0,0,0,0] và giữ nguyên byte pixel ngoài stroke. Chưa có fill/selection/transform/brush pressure.

Test kiểm tra pixel/hidden RGB chính xác, line interpolation, lifted segments, eraser, giới hạn và một lần undo/redo cho cả stroke. Hợp đồng: [0007](../../docs/decisions/0007-desktop-pixel-editor.md).
