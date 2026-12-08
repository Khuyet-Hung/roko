# 0002 — Giới hạn của storage và định dạng M1

Trạng thái: áp dụng cho M1, cần đánh giá lại trước animation/canvas lớn. Ngày: 2026-12-08.

M1 dùng dense RGBA8 cho từng layer và delta history theo vùng pixel. Canvas tối đa 1024×1024, tối đa 16 layer và history có ngân sách 64 MiB. Các giới hạn giữ phạm vi dữ liệu có thể kiểm soát cho kiểm chứng nền móng, không đại diện quy mô tối đa của công cụ vẽ hoàn chỉnh.

Cập nhật M2a theo quyết định 0003: dense buffer được chia sẻ bất biến bằng Arc và mutation dùng copy-on-write để worker có snapshot rẻ. Giới hạn canvas/history và format v1 không đổi; dữ liệu xuất demo đã được so sánh byte với M1. Quyết định tile/chunk cho workload lớn vẫn chưa thực hiện.

Project v1 gồm metadata JSON có giới hạn và các block pixel nhị phân. Không nén, không lưu undo session và chưa có journal/recovery. Mở/lưu chính xác pixel/ID/revision đã có test; toàn bộ quy trình autosave và khôi phục sau crash chưa được triển khai.

Trước frame animation hoặc tăng độ phân giải, đánh giá tile/chunk, vùng dirty, snapshot và workload history. Chỉ nâng hằng số sẽ chưa giải quyết việc giữ nhiều bản raster trong bộ nhớ. Trước thay đổi format cần fixture tương thích và kế hoạch migration rõ ràng.

Giữ CPU compositor làm reference cho alpha/màu. Chưa dùng tốc độ bản tham chiếu để suy ra hiệu năng GPU hoặc độ trễ nét bút của sản phẩm.
