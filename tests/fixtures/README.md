# Fixture dùng chung

`projects/v1.roko` đến `v4.roko` là golden binary được commit, tự tạo cho Roko theo hợp đồng format, không chứa dữ liệu bên thứ ba. `scripts/generate-project-fixtures.py` đóng framing little-endian/JSON/raw RGBA trực tiếp, không gọi writer Rust. `manifest.json` ghi SHA256, metadata và raw raster hex độc lập.

Tất cả là canvas 2×1, revision 7, layer ID 3/watermark 5, tên `nét`, gồm hidden RGB `[1,2,3,0]`. V1 không palette/animation/tag; v2 thêm ba swatch gồm alpha 0 và 128; v3 thêm frame 4/75 ms và 9/130 ms, watermark 12; v4 thêm tag 6 `đi`, range 4–9, watermark 8. IO tests đối chiếu literal pixel/metadata, migrate sang v4 và từ chối mọi truncation/version lạ/trailing byte. Không tái sinh fixture để che regression. Output chạy thử nằm trong `.local/`.
