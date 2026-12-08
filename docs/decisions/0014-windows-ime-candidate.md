# 0014 — Windows IME candidate trong desktop

Ngày: 2026-12-08. Trạng thái: đã kiểm chứng Windows Japanese IME preedit/candidate/commit/cancel trong desktop thật ở display 125%.

## Phạm vi và tiêu chí

Người dùng đã cho phép thêm Microsoft Japanese IME để kiểm tra. Cài riêng Language.Basic~~~ja-JP~0.0.1.0 bằng cmdlet Windows, thêm ja-JP sau en-US/vi hiện có, không đổi display language hoặc yêu cầu restart tự động. Trạng thái trước và receipt cài nằm trong `.local/input-ime-evidence`. Đây là thay đổi môi trường được người dùng cho phép, không là dependency của Roko.

Nghiệm thu dùng New pixel document/Name của editor production: gửi từng phím để tạo preedit, mở cửa sổ conversion candidate của Windows, chọn/commit Unicode và thử cancel. Chỉ text field thay đổi; không bấm Create. Kiểm tra document đã lưu revision 82 và history không bị shortcut hoặc commit IME thay đổi. Quan sát OS candidate thật là bằng chứng riêng với các test ImeEvent egui đã có.

[Hướng dẫn Microsoft](https://learn.microsoft.com/en-us/globalization/input/japanese-ime) mô tả chọn Japanese Microsoft IME, hiragana, Space để chuyển kanji, mũi tên/Enter chọn và Esc hủy. Không dùng paste/type_text hoặc set_value để thay phép thử composition/candidate bằng một chuỗi Unicode có sẵn. Chỉ dùng set_value/selection để chuẩn bị field nếu cần, sau đó gõ từng phím.

Lần cài đầu thất bại trước Add vì script dùng nhầm tham số NoRestart không tồn tại trên Add-WindowsCapability. Đã đọc cú pháp cmdlet thực tế, bỏ tham số đó và chạy lại. Giữ receipt lỗi attempt-1; không coi đó là thành công cài hoặc lỗi sản phẩm. Script không gọi Restart-Computer hoặc thay chính sách Windows Update.

## Môi trường sau cài

Receipt capability-install.json ghi NotPresent → Installed, success=true, restart_needed=false, installer exit 0. Cài qua Windows servicing/UAC do người dùng cho phép; không cài package ngoài Microsoft. File languages-before.json đúng được lấy bằng foreach từng language object trước thay đổi danh sách; bản serialization ban đầu sai (null fields do list không được expand) được giữ riêng languages-before-invalid.json, không dùng làm baseline.

Set-WinUserLanguageList tự thêm Vietnamese Telex vào mục vi vốn có InputMethodTips trống và chuẩn hóa ja-JP thành tag ja. Thử Clear() rồi Set vẫn bị Windows thêm lại. Đã backup rồi xóa duy nhất value Telex vừa tự thêm trong HKCU/Control Panel/International/User Profile/vi, không xóa language hoặc key. Value backup ở auto-added-vietnamese-tip.json. Sau đó Get-WinUserLanguageList xác nhận nguyên thứ tự en-US/vi cùng tips cũ (en-US 0409:00000409, vi trống), thêm ja với Microsoft Japanese IME TIP. Không dựa vào việc Set thành công để giả vờ mọi setting được giữ nguyên.

Display-language-before/after.json đều current_ui_culture=en-US và override_name=null. Không thay display language hoặc default input override; cuối phép thử đã chuyển cửa sổ về input Latin bằng Alt+Shift, gõ x được ASCII x và không mở candidate.

## Luồng UI đã quan sát

Dùng cùng release binary SHA256 `5225F47BDC4CDDA403FB22EF6EF9B9AB7E36D420AD73C81807C072766DBBEB6D`, cửa sổ/root fixture riêng của 0013. Nét vẽ người dùng đã lưu input-result.roko và PNG, revision 82. New pixel document/Name được chuẩn bị trống bằng set_value, sau đó click/focus và gửi từng phím qua computer-use; không paste/type_text Unicode để làm bằng chứng composition.

Trong lúc chọn profile, một lượt còn input Latin và một call bị helper chặn vì phát hiện user input; đã reobserve rồi tiếp tục, không retry bằng geometry cũ. Alt+Shift chọn profile tiếp theo và Ctrl+CapsLock bật Hiragana. Lượt được nghiệm thu có chuỗi sau:

1. n/i → に; h/o → にほ; n/g/o → にほんご. Screenshot và accessibility cùng phản ánh preedit, native prediction window xuất hiện dưới field.
2. Space → 日本語; Space lần nữa mở conversion list thật có 日本語 / にほんご / ニホンゴ. Popup nằm cạnh field đang focus, hiển thị được chữ Nhật trong app và popup.
3. Up chọn 日本語, Enter commit. Field chỉ có một chuỗi 日本語, candidate đóng, dialog vẫn mở và không tạo document mới.
4. k/a tạo phần preedit mới か sau chuỗi đã commit: 日本語か. Escape hủy phần đang compose, trả về đúng 日本語 và đóng candidate.
5. Alt+Shift rồi x → 日本語x với input Latin. Bấm Cancel dialog, không bấm Create; UI trở lại canvas, một document sprite đã lưu, revision vẫn 82, Undo còn enabled/Redo disabled như trước, không có dirty marker mới. Đóng sạch cửa sổ kiểm thử.

Đây là bằng chứng native OS IME trên cửa sổ thật, bổ sung cho test ImeEvent/shortcut egui đã có. Không kiểm chứng mọi IME, nhiều màn hình/DPI khác hoặc tablet; không dùng text-only test thay native candidate. Không sửa source UI/core để vượt qua phép thử.

## Evidence và giới hạn còn lại

`.local/input-ime-evidence/` giữ installer script/receipt, language snapshots và ui-verification.json tổng hợp quan sát. Screenshot/accessibility được quan sát qua computer-use trong phiên; ui-verification.json là biên bản, không phải raw OS event trace. Artifact input-result.roko/PNG vẫn có hash B557D79A… và F2109124… từ 0013 sau thử IME; document revision không đổi. Phép thử text không tạo project có tên Nhật hoặc ghi đè file người dùng.

Phần candidate IME M3d đã có bằng chứng local Windows. M3 vẫn còn tablet thực tế (người dùng hiện không có) và full hardware/optical photon timing; software input ETW đã có số đo theo 0013. Không xóa các tiêu chí còn thiếu hoặc coi một IME là mọi hệ input đều đạt.

Kiểm chứng cuối sau cài/thử IME: doctor đạt; check.ps1 đạt với 117 Rust tests, một benchmark ignored, parser validation, policy 101 Rust file, PowerShell syntax/no-comment, fmt và Clippy -D warnings. Log ở `.local/input-ime-evidence/baseline-final.txt`; git diff --check đạt. ui-verification.json SHA256 `A3594D90065B3BDAEC03E2F0230009E9A3EAC12CD4C90DB8DB189DA652DED041`. Inventory xác nhận cửa sổ Roko kiểm thử đã đóng, không restart phiên native hoặc đổi cấu hình Codex. Thay đổi repository chưa commit.
