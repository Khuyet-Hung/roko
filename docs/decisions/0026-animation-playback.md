# 0026 — Playback animation của UI client

Đã hoàn tất local Windows ngày 2026-12-11, sau frame/cel/timing 0025.

`roko-ui` sở hữu Play/Pause và Loop trong timeline. Play bắt đầu từ frame đang chọn; Pause giữ frame hiện tại, Play tiếp theo bắt đầu lại đủ thời lượng của frame đó. Loop mặc định bật và đi qua cuối về đầu; tắt Loop dừng ở frame cuối sau đủ thời lượng. Đồng hồ monotonic tính theo tổng duration, bỏ qua frame đã trôi qua nếu UI chậm, không cộng sai lệch mỗi repaint. Thời lượng dưới chu kỳ màn hình có thể không hiển thị từng frame; không cam kết realtime.

Trước khi chạy đồng hồ, UI yêu cầu tuần tự preview mọi frame qua Action::OnFrame/Preview và poll owner hiện có. Cache pin đúng Version/frame, chỉ giữ RGBA, bỏ PNG; tổng RGBA tối đa 64 MiB. Vượt ngân sách từ chối Play với thông báo, không nới giới hạn document; tài liệu không layer vẫn chịu ngân sách preview này. Không chạy đồng hồ khi còn tải và không hiển thị ảnh frame khác. Texture canvas hiện tại vẫn dùng nearest. Không đổi core/session API, project v3, MCP hoặc dependency policy.

Đổi document/revision, đóng document, mất focus hoặc lỗi preview dừng playback. Mutation/file action và chọn frame bằng tay cũng dừng; canvas không nhận nét vẽ khi chuẩn bị/phát. Kết quả worker cũ không được chèn vào cache revision mới. Cancel chuẩn bị chỉ dừng UI; tối đa một preview đã gửi có thể kết thúc qua poll/forget hiện có. Không sửa document, dirty, history hoặc frame của client khác.

Nghiệm thu gồm test ranh giới duration/loop/one-shot/nhảy thời gian, cache/budget/stale/failure/pause, session thật với các frame có RGBA khác nhau và revision giữ nguyên, baseline bắt buộc và native Play/Pause/Loop/timing. Dùng fixture ba frame 100/250/50 ms từ 0025; kiểm tra hình ảnh và thời gian riêng. Chỉ cập nhật hoàn tất từ bằng chứng thực tế.

## Kết quả nghiệm thu

Doctor đạt Rust 1.100.1/MSVC/SDK/fmt/Clippy. Baseline cuối 230 test pass, 0 fail, 1 benchmark ignored; policy 186 Rust file, comment/file size/dependency boundaries, PowerShell parser, fmt và Clippy đạt. Log `.local/checks/0becabb9bd604e68be6f459ee561a0b4/`, elapsed 42,9 s. Không đổi dependency/package/storage policy. Tách xử lý owner response sang UI responses.rs để giữ giới hạn 350 dòng.

Năm test mới kiểm tra mốc 99/100/349/350/399/400 ms, loop từ frame đang chọn, one-shot và frame 1 ms, nhảy nhiều vòng không cộng drift; preview ba frame màu khác nhau từ GatewayHost/session thật, cache bỏ PNG, Play/Pause/chọn frame không dirty/revision; revision mới bỏ cache và preview cũ, mutation/đóng document dừng, hủy chuẩn bị và từ chối cache vượt trần trước request. Test egui mất focus và unit error STALE_REVISION dừng/resync cũng đạt; error unit không được coi là bằng chứng transport mới. Session/MCP API không đổi; baseline vẫn chạy các kiểm tra transport headless/attached hiện có.

Native cua-driver trên DX12/display 125%, integer zoom 12×: Play/Pause/Loop, màu đỏ/xanh lá/xanh dương và checkerboard/alpha đúng; canvas không còn dim trong playback. Fixture gốc 100/250/50 ms có 70 mẫu UIA trong 4938 ms, frame counts [17,45,8], revision luôn 3. Đây là quan sát đủ cả ba frame, không phải phép đo chính xác presentation 50 ms. Pause giữ frame 1 qua 10 lần lấy mẫu tiếp theo và document không có dấu dirty.

Fixture timings nhân 10 thành 1000/2500/500 ms giúp đo chuyển frame bằng UIA mà không mất frame giữa các lần đọc. 120 mẫu/12095 ms ghi nhận chín transition, đủ tám khoảng frame hoàn chỉnh và ba vòng về đầu. Ước lượng midpoint: frame 1 [1060,5; 994; 993] ms, frame 2 [2449,5; 2501,5; 2465,5] ms, frame 3 [510; 495,5] ms. Khoảng sai số từ trước/sau capture và chu kỳ polling đều bao gồm duration mong đợi; raw samples/bounds ở `.local/playback-evidence/slow-timing.json`. Không suy ra photon timing, FPS hoặc SLA. Tắt Loop/chọn frame đầu/Play báo Playback finished sau wait quan sát 4076 ms, giữ frame 3 và revision 3. Các screenshot ba màu và contact sheet đã được xem.

GUI xuất frame cuối thành `after-playback.png`, SHA-256 `a9eb65eda7c12135a6c5e0e21aa17337aa0350c6cca6d070b8a2597654958439`, trùng byte PNG tham chiếu 0025 đã có oracle độc lập. GUI Save `after-playback.roko` trùng từng byte fixture slow.roko, SHA-256 `8be6c8a7a03bb8cd0040922e1a6f75f9979b2385acb2fef7f03e0e785f9184ba`; mọi frame/cel/timing/revision giữ nguyên. Artifact, fast-timing.json và contact-sheet.png ở `.local/playback-evidence/`. Build GUI SHA-256 `e9851fc9a8b7dbe9861517d38638c26fc7798aab3a586929fcdbf55e3f6de9f9`. Cửa sổ kiểm thử đã đóng và session cua-driver đã kết thúc.

Serena dùng overview/body/references và sửa symbol; RTK dùng Git/Cargo được hỗ trợ, baseline qua wrapper gốc theo hướng dẫn. GUI đợt này chỉ cần cua-driver, không chuyển sang computer-use. Cache 64 MiB là ngân sách RGBA, không phải tổng RSS; còn preview job hiện hành, metadata/texture và chi phí render. Mất focus và lỗi có test tự động, chưa tạo lỗi worker/mất focus trên cửa sổ native. Onion skin, tag và spritesheet còn lại của M4 chưa triển khai.
