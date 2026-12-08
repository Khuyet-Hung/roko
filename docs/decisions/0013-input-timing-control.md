# 0013 — Đối chứng input timing

Ngày: 2026-12-08. Trạng thái: đã thu input timing software hợp lệ bằng lượt người dùng bắt đầu với F9; chưa đo photon quang học.

## Vấn đề và phạm vi

0012 có dữ liệu GPU/DWM thật nhưng hai input metric toàn NA. Mã nguồn [PresentMon v2.6.1](https://github.com/GameTechDev/PresentMon/blob/v2.6.1/PresentData/PresentMonTraceConsumer.cpp) cho thấy input association lấy timestamp/type từ InputDeviceRead_Stop, gắn theo ProcessId khi RetrieveInputMessage_Info, và mouse click còn cần OnInputXformUpdate_Info trước ghép vào present. CLI mặc định bật mTrackInput. Chưa chứng minh việc thiếu sự kiện nào gây NA trên máy này.

Các click của đợt trước đi qua computer-use (SendInput/UI Automation), chưa phải đối chứng thiết bị vật lý. Không kết luận Roko hoặc driver hỏng từ dữ liệu đó. Phép thử tiếp theo cần người dùng click Pencil/Eraser và bấm B/E bằng chuột/bàn phím thật trên cửa sổ/root riêng, collector có quyền ETW và input tracking bật. Không nhập dữ liệu cá nhân hoặc vẽ trong phép thử này.

Không thay core/session/UI để tạo input giả hoặc đổi timing metric. Verification script sở hữu guard tùy chọn RequireInputSamples: chỉ chấp nhận nghiệm thu input khi cả AllInputToPhotonLatency và ClickToPhotonLatency có ít nhất một sample số trên row displayed. Thiếu cột hoặc toàn NA phải báo lỗi trước tạo summary. Report GPU-only mặc định vẫn đếm NA như cũ. Guard không xác nhận số mẫu đủ làm SLA, nguyên nhân event, tính đúng document/revision hoặc photon timing đo quang học.

Nghiệm thu đợt này cần lưu launch/exit receipt, raw CSV, số sample numeric/NA và metadata phần thao tác do người dùng xác nhận. Fixture parser chỉ kiểm tra guard, không làm bằng chứng input thật. Nếu người dùng chưa sẵn sàng hoặc collector vẫn không có input data, giữ phần này chưa nghiệm thu và ghi rõ thay vì sửa trạng thái M3.

## Bằng chứng guard và chuẩn bị

Test parser đã bổ sung: toàn NA, thiếu input columns và chỉ có input trên non-displayed row đều bị từ chối; fixture numeric displayed được tổng hợp đúng 5.5/7.5 ms. Các con số fixture này không phải số đo Roko. Chạy RequireInputSamples trên chính raw CSV thật của 0012/run-2 cũng từ chối AllInputToPhotonLatency, không tạo output; thông báo lưu `.local/input-timing-evidence/previous-capture-rejection.txt`.

Cửa sổ release/root riêng chuẩn bị ở `.local/input-timing-evidence/manual-control`, PID 3684. Copy sprite.roko evidence M2b thành fixture.roko, mở bằng UI: 32×32 revision 3, một layer, checkerboard và physical integer zoom 12× tại display 125%. Chưa khởi chạy collector hoặc ghi nhận input vật lý trước khi người dùng sẵn sàng. PID là bằng chứng của lần chuẩn bị này, không phải cấu hình cố định hoặc endpoint discovery cho production.

Doctor và check.ps1 đạt: 117 Rust tests, một benchmark ignored, parser regression validation, policy 101 Rust file, PowerShell parser/no-comment, fmt và Clippy -D warnings. Log `.local/input-timing-evidence/baseline.txt`; diff --check đạt. SHA256 fixture copy và nguồn cùng `7F5BA0E858B6B521BC1911B738A16D5148835D4B3D63C664122A0684317885F2`. Không có input latency mới để báo cáo; câu hỏi sẵn sàng thao tác vật lý còn chờ trả lời, cửa sổ fixture sạch được giữ cho lượt đối chứng tiếp theo.

## Lượt thu và đối chứng thực tế

Các đoạn chuẩn bị trên ghi trạng thái trước phép thử. Người dùng sau đó xác nhận sẵn sàng. Lượt timed 60 giây/delay 10 tại `manual-control/` thoát 0, 1009 row (754 displayed), cả hai input field toàn NA. Người dùng xác nhận **chưa thao tác trong cửa sổ thu**, nên đây không phải đối chứng input vật lý đã thực hiện; không dùng để kết luận collector/driver/Roko không hỗ trợ input. Raw SHA256 `4054A7026E1C826A46C34683ED94817EAC048B7E9EDDD355F740C5CCACBC0C9A` giữ nguyên cùng receipt và summary/rejection.

Lượt mới `hotkey-control/` dùng đúng binary/PID 3684, ETW session riêng, --hotkey F9 --timed 30 --terminate_after_timed. Collector chờ người dùng tự bấm F9, thay vì đo theo thời điểm AI gửi thông báo. Receipt launch/exit được lưu, collector exit 0; file tạo theo hotkey là capture-1.csv. Không gửi input automation trong cửa sổ thu. Người dùng đã thao tác rộng hơn đổi công cụ: sau lượt thử UI có màu/nét vẽ, zoom 22× và document revision 82 (ban đầu 3). Đây là workload tương tác thực, không phải phép đo chỉ hai nút hoặc tương quan từng stroke với present.

CSV có 1691 row, một swapchain, toàn bộ Composed: Flip; 1685 displayed và 6 không có DisplayedTime. Số liệu input dưới đây đều trên displayed rows, không có numeric input trên non-displayed row:

| Metric software ETW | Numeric | NA | Median ms | P95 nearest-rank ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| AllInputToPhotonLatency | 1554 | 137 | 68.4910 | 72.7942 | 88.2007 |
| ClickToPhotonLatency | 65 | 1626 | 71.2169 | 80.8832 | 81.9501 |

RequireInputSamples chấp nhận raw CSV thật, input-summary.json có input_samples_required=true. Không coi 1554 mẫu là 1554 click độc lập; đây là số row có association input của collector, có thể gồm input liên tục. Không suy được từng stroke commit, đúng revision cuối hoặc camera/scanout từ các số này. Không có optical sensor, nên chỉ hoàn tất phần input-to-display software estimate, không tuyên bố full hardware photon latency. Kết quả mới thu hẹp giới hạn của các lượt automation/không thao tác trước; chưa chẩn đoán riêng sự kiện nào bị thiếu trong từng lượt cũ.

Raw capture-1.csv SHA256 `006FF11626570C22DC7A9E787DC12B324B9D9CB36954B9FA97A69BDE059ABBB5`; strict input-summary.json SHA256 `8528E85ABA6E4779584C82F419969E5DE2ACD94B5F0626C278D8C00D17C15078`. Raw và receipt ở `.local/input-timing-evidence/hotkey-control/`. File fixture nguồn trên disk vẫn giữ hash ban đầu; document người dùng đã vẽ được lưu riêng qua UI/session thành `.local/input-timing-evidence/manual-control/root/input-result.roko`, revision 82, UI báo Project saved. Không bỏ hoặc hoàn tác nét vẽ.

Đã export input-result.png qua UI/session. Decoder System.Drawing đọc PNG; trình kiểm tra riêng đọc header/metadata/raw pixels của project v1 một layer. Cả 1024 pixel RGBA khớp từng byte sau chuẩn hóa RGB 0 cho alpha 0 của composite, đúng 32×32/revision 82. `artifact-verification.json` lưu kết quả, project SHA256 `B557D79AE5264B3A7F08BCC3DACE39A0B5CAFF3471E21E73D5D78F249777072E` và PNG SHA256 `F21091244E76FF84BD7CB3DB806D46D81344FCC60168F5BFE57A437E37EDBA42`. Kiểm tra này chứng minh artifact cuối, không ghép từng pixel với ETW frame hoặc từng action.
