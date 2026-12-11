# roko-mcp-server

Spritesheet (0029): `roko_file` nhận action `{"op":"export_spritesheet","target":{...},"path":"hero.spritesheet","columns":0}`; columns mặc định 0=Auto, hoặc 1..số frame. Xuất mọi frame/tag, không nhận envelope frame_id. Đường dẫn portable relative trong root, parent phải tồn tại và destination mới. Poll job để công bố cả thư mục chứa `sheet.png`/`sheet.json`; cancel trước owner commit không xuất file. Replay exact envelope trả cùng job kể cả thư mục đã xuất xong; request ID mới đến đích đã có trả job failed/DESTINATION_EXISTS. Layout sai trả INVALID_SPRITESHEET, format/path sai theo policy chung. Session limits có `max_sheet_dimension`=8192, `max_sheet_bytes`=67108864, `max_sheet_metadata_bytes`=65536.

Job output kind `spritesheet` trả Version, path/image/metadata, width/height/columns/rows/frame_count; không đưa PNG lớn vào MCP stdout. JSON asset schema `roko.spritesheet` version 1 dùng tọa độ top-left, grid full-canvas row-major, RGBA8 sRGB straight alpha; frames có frame_id decimal string/index/rect/duration_ms, tags có tag_id/name/start_frame_id/end_frame_id/from/to inclusive zero-based. Source document_id/revision pin snapshot; sửa document sau khi start không thay nội dung job đã nhận. Không sửa document/history hoặc project v4. Xem [0029](../../docs/decisions/0029-spritesheet-export.md).

Tag animation (0028): `roko_document`/snapshot/changes trả `last_tag_id` và `tags:[{"tag_id":"5","name":"walk","start_frame_id":"4","end_frame_id":"9"}]`. Batch hỗ trợ `create_tag`/`update_tag` với bốn trường đó, `delete_tag` với tag_id. ID mới phải vượt watermark; tên duy nhất, tối đa 128 byte; range inclusive theo thứ tự frame, có thể chồng nhau, không được đảo hai đầu. Giới hạn 64 tag, session limits trả `max_tags`/`max_tag_name_bytes`; response có `affected_tag_ids`. Xóa frame mốc báo `TAG_FRAME_IN_USE`; có thể đổi/xóa tag trước trong cùng batch. Undo không hạ watermark, stale/replay/error theo session chung. Save project v4 giữ tags; reader v1–v3 dùng rỗng. Playback theo tag là UI client, không có MCP playback mutation. Ví dụ command: `{"op":"create_tag","tag_id":"5","name":"walk","start_frame_id":"4","end_frame_id":"9"}`.

Frame/cel (0025): document metadata trả `frames:[{"frame_id":"1","duration_ms":100}]` và `last_frame_id`. Edit/Preview/Export nhận `frame_id` tùy chọn trên envelope; thiếu frame_id nhắm frame đầu theo thứ tự. Scope pin ID, không đổi frame của client khác. Batch có `create_frame` (frame_id mới, after_frame_id, source_frame_id tùy chọn để duplicate, duration_ms), `delete_frame`, `set_frame_duration` và `write_cel_pixels` (frame_id, layer_id, rect, pixels như write_pixels). WritePixels trong Edit có frame_id sẽ nhắm cel đó; pixel jobs, clipboard, preview và export dùng cùng scope. Save/Open không nhận scope, Save luôn lưu cả animation v4. Reader hỗ trợ v1/v2/v3. Preview output có frame_id; so cả Version và frame trước dùng ảnh. Limits: 64 frame, thời lượng 1..60000 ms, tổng raster logic 64 MiB/document. Clipboard metadata có source_frame_id. Playback/onion skin thuộc UI; tag qua batch được mô tả ở trên; spritesheet qua roko_file/export_spritesheet được mô tả ở trên.

Palette: roko_document và snapshot/change resources trả `palette` dạng danh sách RGBA8. Trong `roko_edit` action `batch`, command `{"op":"set_palette","colors":[[7,8,9,0],[1,2,3,128]]}` thay toàn bộ bảng, tối đa 256 màu (có thể rỗng/trùng). Batch yêu cầu Version hiện tại, retry exact envelope, một undo group và không đổi raster. Session limits có `max_palette_colors`. Save ghi project v4, giữ palette từ v2; Open hỗ trợ v1/v2/v3/v4. `affected_layer_ids` rỗng với batch chỉ sửa palette.

Trạng thái: active tại M2b/M3b. Entry point stdio nối roko-mcp với session headless hoặc host IPC được chỉ định. Không có HTTP listener, GUI hoặc thực thi shell từ tool.

## Chạy từ client MCP

Build trước khi cấu hình client:

```powershell
cargo build --locked -p roko-mcp-server
New-Item -ItemType Directory -Path .local/mcp-workspace -Force
```

Client cần launch executable bằng command và args tương ứng:

```text
command: D:/Projects/MyProjects/roko/target/debug/roko-mcp-server.exe
args: --root D:/Projects/MyProjects/roko/.local/mcp-workspace
```

[mcp-launch.example.json](../../config/mcp-launch.example.json) là descriptor command/args cho workspace hiện tại; đổi đường dẫn nếu di chuyển checkout. `.codex/config.toml` đã được tạo để cấu hình server ở phạm vi dự án này, không thay cấu hình toàn cục hoặc chính sách phê duyệt. File TOML đã parse thành công, executable/root có thật. Cần Codex nạp lại kết nối và tin cậy cấu hình dự án trước khi kiểm chứng gọi tool native; chưa xác nhận bằng phiên AI hiện tại. Mỗi lần launch tạo một phiên headless mới; cache/document đang mở không tồn tại xuyên restart.

Root phải tồn tại. Tool chỉ nhận đường dẫn tương đối forward-slash trong root, parent phải tồn tại; .roko dành cho open/save, .png cho export. File startup root là cấu hình tin cậy của client; canonical path policy không thay sandbox hệ điều hành trước thay đổi filesystem có chủ ý từ process khác.

Stdout chỉ chứa protocol; lỗi startup ghi stderr. Client bắt đầu bằng roko_session, lấy session_id/next_request_id, đọc metadata rồi gửi mutation theo thứ tự. Poll job để commit và nhận ảnh; trước khi poll có thể cancel để tránh publish.

roko_edit nhận action {"op":"fill","target":Version,"layer_id":"1","x":0,"y":0,"rgba":[75,195,255,255]}. Giữ session_id/client_id/request_id như mutation khác. Fill trả job, poll roko_job mới commit; output kind=filled có version/layer_id/changed_pixels. Nối bốn hướng và so đúng RGBA8, kể cả RGB ẩn; no-op không đổi revision/history. Stale trước commit là lỗi, không tự retry với target mới. Schema vẫn có sáu tool. Bằng chứng stdio thật và desktop: [0015](../../docs/decisions/0015-exact-flood-fill.md).

Fill nhận thêm region tùy chọn {"x":1,"y":1,"width":3,"height":3}; seed phải nằm trong vùng, cả rect phải nằm trong canvas. Bỏ region hoặc null là toàn canvas. Vùng rỗng/vượt biên/overflow và seed ngoài vùng làm job failed INVALID_RECT trước no-op. Region thuộc từng request, không đặt selection shared giữa client. Xem [0017](../../docs/decisions/0017-rectangle-mask.md).

roko_edit thêm action {"op":"flip","target":Version,"layer_id":"1","region":{"x":1,"y":1,"width":3,"height":2},"axis":"horizontal"}. Axis nhận horizontal hoặc vertical; region bắt buộc trong canvas. Poll trả kind=flipped, version/layer_id/region/axis/changed_pixels. Pixel RGBA được giữ chính xác, no-op giữ revision/history/redo, stale/cancel/replay như Fill. Hợp đồng và transport tests: [0018](../../docs/decisions/0018-region-flip.md).

Xoay 90° dùng action {"op":"rotate","target":Version,"layer_id":"1","region":{"x":1,"y":1,"width":3,"height":2},"direction":"clockwise"}. Direction nhận clockwise/counterclockwise. Giữ góc trên trái, đổi width/height, xóa nguồn rồi thay byte đích; đích phải nằm trọn canvas. Poll trả kind=rotated, version/layer_id/region/destination/direction/changed_pixels. Một undo group, giữ RGBA ẩn, no-op không tăng revision, stale/cancel không sửa. Chi tiết: [0021](../../docs/decisions/0021-region-rotate.md).

Clipboard phiên giữ trong owner, dùng chung giữa client và giữa document; roko_session.clipboard trả metadata hoặc null, không có raster JSON. roko_edit nhận copy/cut với target/layer_id/region; paste với target/layer_id/x/y/clipboard_id decimal. Các thao tác này trả job và phải poll. Copy/cut chỉ chụp snapshot, changed_pixels=0; cut chỉ xóa nguồn khi paste thành công. clear_clipboard với clipboard_id trả receipt; không còn op move. Clipboard cũ trả STALE_CLIPBOARD, chưa có trả EMPTY_CLIPBOARD. Copy paste đã admission giữ payload cũ; Cut paste kiểm tra lại clipboard ID và Source Version trước commit. Paste replace RGBA; cut hỗ trợ overlap/cross-layer, cùng document một undo group. Khác document preflight cả hai, undo riêng từng document. Output pasted bổ sung cut/source_version/source_changed_pixels. Lỗi/stale/cancel không xóa nguồn. Cần restart/rebuild owner và sidecar cùng build khi dùng schema mới. Chi tiết: [0020](../../docs/decisions/0020-deferred-cut.md).

Resize dùng action {"op":"resize","target":Version,"layer_id":"1","region":{"x":1,"y":1,"width":3,"height":2},"width":5,"height":3}. Giữ góc trên trái/canvas; nearest-neighbor theo tâm pixel, không pha màu. Clear nguồn rồi thay byte đích, không clip. Poll kind=resized trả version/layer_id/region/destination/changed_pixels. Width/height phải dương và đích trong canvas; no-op giữ revision/history/redo, stale/cancel không sửa. Chi tiết: [0022](../../docs/decisions/0022-region-resize.md).

Resize tới vị trí khác dùng op=resize_to với target/layer_id/region/destination; destination là rectangle đầy đủ. Op=preview_resize nhận cùng các trường, trả job chỉ đọc; poll có kind=resize_preview, source version/layer/region/destination, kích thước canvas và PNG image content. Đây là ảnh dự đoán, không phải document đã commit; preview không tăng revision/history/change cursor. Poll vẫn cần để nhận kết quả; cancel/forget giữ quy tắc jobs hiện có. Chi tiết [0023](../../docs/decisions/0023-resize-handles.md).

## Kiểm chứng

Attached tests cần host binary cùng target directory: chạy cargo build --locked -p roko-session-host trước khi test riêng package MCP. cargo test --workspace tự build cả hai binary. Trên Windows không ghi đè server EXE đang được client giữ mở; có thể đặt CARGO_TARGET_DIR=.local/target-m3a-check. Test DACL cần ngữ cảnh user ngoài sandbox tự thêm ACE, không cần quyền administrator.

```powershell
cargo test --locked -p roko-mcp-server
$env:ROKO_MCP_EVIDENCE = '1'
cargo test --locked -p roko-mcp-server --test workflow
```

Test SDK chạy executable riêng, discovery và tool call qua stdin/stdout; workflow kiểm tra pixel PNG, retry, undo, save/open/export và generation. Failure test kiểm tra schema/base64/batch/size/path/revision/cancel/expired và line quá lớn. Legacy test dùng client JSON-RPC stdio độc lập để kiểm tra initialize 2025-11-25 và stdout sạch. Không dùng mock handler để tuyên bố đạt transport.

Khi bật cờ evidence, workflow ghi transcript metadata cùng project/PNG vào .local/mcp-evidence. Test client SDK được cấu hình discovery protocol 2026-07-28; legacy kiểm tra 2025-11-25. Cấu hình native Codex đã chuẩn bị nhưng tool call native chưa kiểm chứng; desktop IPC và cùng document GUI là M3. Hosted CI/Linux chưa chạy trong kiểm chứng local Windows.

Nguồn cấu hình Codex: [MCP project configuration](https://learn.chatgpt.com/docs/extend/mcp?surface=app). Project MCP configuration chỉ áp dụng cho dự án được tin cậy; host cần nạp lại kết nối. Lệnh quản lý `codex mcp get roko --json` trong lần kiểm tra này báo chưa tìm thấy entry; không dùng kết quả SDK để tuyên bố native host đã kết nối.

## Attached M3b

Các ghi chú native chưa kiểm chứng ở phần M2b trên là lịch sử: người dùng sau đó xác nhận headless native và workflow thành công. Attached SDK/process đã kiểm chứng M3b; native Codex attached và GUI vẫn chưa kiểm chứng. Cấu hình native headless hiện tại không bị thay đổi.

Build cả host và sidecar trong cùng target directory:

```powershell
cargo build --locked -p roko-session-host -p roko-mcp-server
```

Launch roko-session-host --root <existing-directory>, giữ stdin mở. Host in đúng đường dẫn endpoint.json private, không in token. Client MCP launch roko-mcp-server --connect <đường-dẫn-đó>; --root và --connect loại trừ nhau. Root/owner do host giữ, sidecar không tạo Session dự phòng. Descriptor thay đổi theo mỗi lần launch host; không tự dò editor khác. Không copy nội dung descriptor vào chat hoặc config.

roko_session trả mode=attached, session_id, client_id, next_request_id theo client. Dùng client_id cho edit/preview/file và job cancel/forget. Request ID tăng riêng từng client; revision/history vẫn chung. Retry giữ nguyên session/client/request/action. OUTCOME_UNKNOWN không có nghĩa đã cancel; retry sau reconnect giữ credential cũ trong bộ nhớ sidecar. Restart sidecar mất credential thì cần đọc/hòa giải trạng thái, không tự gửi lại mutation đang nghi ngờ trên client mới.

91 test toàn workspace đạt Windows, gồm 3 attached SDK tests và 7 host subprocess transport tests; xem [0006](../../docs/decisions/0006-attached-bridge-implementation.md) để biết bằng chứng và giới hạn.

## Desktop attached M3d

Desktop thật đã kiểm chứng cùng raw MCP ở M3c. Change feed/resources M3d đã kiểm chứng bằng SDK/IPC subprocess, baseline 108 test; native Codex attached vẫn chờ tool call trực tiếp.

Attached mode quảng bá resource roko://session/snapshot và template roko://session/changes{?cursor}. Đọc snapshot trước, lưu cursor rồi đọc changes sau cursor đó. RESYNC_REQUIRED trong error.data.error.code yêu cầu lấy snapshot mới; không gửi lại edit chỉ để phục hồi feed. Metadata không có pixel; dùng preview tool khi cần ảnh. Không có subscription/push; mỗi lần đọc có TTL 0/private. Headless không quảng bá resources.

Để kết nối Codex với cửa sổ đang mở: build desktop và sidecar; mở roko-desktop --root <existing-directory>, lấy đường dẫn descriptor từ panel MCP hoặc stdout launcher. Đăng ký tên riêng để giữ server headless:

```powershell
codex mcp add roko_editor -- <absolute-path-to-roko-mcp-server.exe> --connect <absolute-path-to-endpoint.json>
codex mcp get roko_editor --json
```

Trong Codex: Settings → MCP servers → Restart; giữ cửa sổ Roko đang mở. Gọi roko_session của roko_editor, phải có mode=attached và session_id trùng desktop. Sau đó đọc document, thử edit/preview/undo với version hiện tại và xác nhận canvas thay đổi. Sáu tool stdio test không chứng minh native đã nạp server.

Descriptor chỉ dùng cho lifetime phiên desktop hiện tại. Sau khi mở lại desktop, đăng ký đường dẫn mới và restart MCP. Không ghi token/nội dung descriptor vào config. Khi muốn build lại EXE bị native giữ mở, dừng riêng roko_editor trước hoặc dùng target directory khác; giữ roko headless hiện có.

Cập nhật nghiệm thu M3d: native Codex attached đã được gọi trực tiếp trong phiên AI, bao gồm cả sáu tool và snapshot/change resources; UI undo và native redo dùng cùng owner, preview/export cùng PNG hash. Xem [bằng chứng 0008](../../docs/decisions/0008-attached-change-resources.md). Các ghi chú native chờ kiểm chứng phía trên mô tả trạng thái trước lần nghiệm thu này. Giữ cửa sổ desktop đang chạy; descriptor còn trên đĩa không đủ để xác nhận owner sống.
