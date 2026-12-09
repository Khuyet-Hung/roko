# Workflow tiết kiệm context

## Quyền sở hữu và tiêu chí

Đây là tooling phát triển trong `scripts/` và hướng dẫn agent trong `AGENTS.md`, `.agents/skills/`; không thay command/session, protocol MCP, project format, package hoặc dependency sản phẩm. Baseline vẫn do `scripts/check.ps1` sở hữu.

`scripts/check-summary.ps1` chạy baseline bằng PowerShell con cùng phiên bản, kế thừa environment và dùng root repository làm working directory. Mỗi lần chạy tạo thư mục riêng trong `.local/checks/`, lưu đầy đủ stdout/stderr, báo thời gian, kích thước log và tổng test được Cargo báo. Khi thất bại, chỉ in 60 dòng cuối mỗi luồng, giới hạn 1200 ký tự mỗi dòng; phần bị rút gọn vẫn còn trong log gốc. Hai log giữ thứ tự riêng từng luồng, không biểu diễn thứ tự xen kẽ stdout/stderr. Exit code giữ nguyên; lỗi khởi chạy phải thất bại rõ ràng.

Nghiệm thu tooling: kiểm chứng process thành công/thất bại, giữ log và exit code khác không; chạy baseline thật. Test fixture cho wrapper chỉ kiểm tra cơ chế process/log, không chứng minh baseline sản phẩm đạt. Thay đổi này không hoàn tất milestone sản phẩm nào.

## Đọc mã và kiểm chứng

- Dùng `rg -n` trong crate sở hữu hoặc `rg -l` để tìm file, sau đó đọc phạm vi liên quan. Tái sử dụng nội dung chưa thay đổi đã có trong hội thoại.
- Đọc các hợp đồng bắt buộc trước feature work; chỉ nạp skill và decision liên quan. Không bỏ kiểm tra để giảm output.
- Chạy test hẹp khi phát triển, sau đó `./scripts/check-summary.ps1` cho baseline đầy đủ. Khi lỗi, đọc diagnostic trong log trước khi chạy lại.
- Nếu binary sản phẩm đang chạy hoặc ACL sandbox không phù hợp IPC, dùng target kiểm chứng riêng và môi trường được cấp quyền; không dừng server native hoặc nới DACL để làm test đạt.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD '.local/target-m3a-check'
./scripts/check-summary.ps1
```

## RTK tùy chọn

Binary Windows cài riêng tại `.local/tools/rtk/rtk.exe`, không sửa PATH hoặc thêm dependency Cargo. Dùng trực tiếp với lệnh được binary hỗ trợ; đọc `--help` trước khi sử dụng flag mới. Không chạy `rtk init -g`, bật proxy API hoặc tự ghi đè hướng dẫn agent.

```powershell
& ./.local/tools/rtk/rtk.exe git status
& ./.local/tools/rtk/rtk.exe gain
```

RTK chỉ rút gọn output; baseline đầy đủ vẫn dùng wrapper trên. Dùng Git/Cargo trực tiếp khi cần diff chính xác hoặc diagnostic đầy đủ. Không đưa RTK vào stdout MCP. Thống kê `gain` là ước lượng của công cụ, không phải tổng token hoặc hóa đơn Codex. Nguồn và phiên bản binary được ghi trong `installation.json` cùng thư mục local.

## Serena cho mã Rust

Theo yêu cầu người dùng, Serena được cài bằng `uv tool install -p 3.13 serena-agent`; phiên bản local hiện tại là 2.1.0. `rust-analyzer` được cài bằng `rustup component add rust-analyzer` cho toolchain 1.100.1. Không thêm dependency Cargo hoặc thay command/session của sản phẩm.

`.codex/config.toml` đăng ký MCP stdio riêng cho repo, dùng đường dẫn executable tuyệt đối vì `~/.local/bin` chưa nằm trong PATH. Launch chọn context `codex`, giao diện `tools`, project Roko bằng đường dẫn tường minh và không tự mở dashboard. Đường dẫn Windows trong cấu hình này cần sửa khi chuyển máy hoặc checkout. Timeout khởi động là 120 giây, tool là 240 giây: truy vấn toàn bộ tham chiếu Session đầu tiên mất 137 giây, vì vậy cần ưu tiên symbol cụ thể thay vì truy vấn rộng.

`.serena/project.yml` chọn Rust/LSP, dùng gitignore, bỏ `target/`, `.local/` và `.git/`. Cache và override cá nhân được ignore; memory onboarding được giữ trong repo. Serena có thể tự chuẩn hóa/bổ sung cấu hình khi chạy, vì vậy không chỉnh project.yml đồng thời với quá trình index/server đang khởi tạo.

Đầu phiên gọi `initial_instructions`, kiểm tra project qua `get_current_config` và xem `list_memories`; nếu thiếu thì activate đúng checkout và làm `onboarding`. Serena 2.1.0 dùng `list_memories`, không có tool `check_onboarding_performed` của các hướng dẫn cũ. Dùng `get_symbols_overview` để xác định cấu trúc file, `find_symbol` để đọc symbol cần thiết, `find_referencing_symbols` trước khi thay hợp đồng và các tool sửa theo symbol khi phù hợp. Dùng scoped `rg` cho Markdown/config hoặc khi Serena lỗi. Memory chỉ dẫn đường; mã và tài liệu hiện tại là nguồn chuẩn.

Sau khi thêm server, restart kết nối MCP hoặc mở lại Codex để nạp công cụ, rồi kiểm tra `/mcp` và gọi `get_current_config`. MCP client stdio độc lập kiểm chứng được server, nhưng không thay bằng chứng Codex đã nạp tool native trong phiên chat. Serena phục vụ sửa repository; MCP Roko phục vụ sửa asset/document qua owner, hai công cụ có mục đích khác nhau. Baseline, skill và kiểm chứng GUI/graphics vẫn bắt buộc.

Nguồn: [Serena chính thức](https://github.com/oraios/serena), [workflow project](https://oraios.github.io/serena/02-usage/040_workflow.html), [MCP Codex](https://learn.chatgpt.com/docs/extend/mcp?surface=cli).

## MCP và bàn giao

Gom sửa liên quan trong atomic batch theo giới hạn session; dùng `solid` cho vùng đồng màu. Base64 lớn vẫn tốn context. Attached snapshot/change feed dùng cho metadata tăng dần; RESYNC_REQUIRED bắt buộc đọc snapshot mới. Preview ở các mốc cần kiểm chứng; poll vẫn cần cho job commit và file publication. Giữ revision, request ID, exact-envelope retry và kiểm tra pixel theo hợp đồng hiện tại.

Bàn giao gồm mục tiêu, file đã sửa, quyết định, bằng chứng kiểm chứng và việc còn lại; dẫn đường tới log/artifact thay vì dán log đầy đủ hoặc base64.

Nguồn: [RTK](https://github.com/rtk-ai/rtk), [Codex skills](https://learn.chatgpt.com/docs/build-skills).

## Bằng chứng local ngày 2026-12-09

- `doctor.ps1`: Rust 1.100.1, MSVC/SDK, Git, ripgrep, fmt và Clippy sẵn sàng.
- Baseline qua wrapper ngoài sandbox, target `.local/target-m3a-check`: exit 0, 151 test pass, 1 ignored, policy 124 Rust file, PowerShell/parser, fmt và Clippy đạt. Log gốc 24.080 byte, console 10 dòng; `.local/checks/72088a8bc3804086a45b04ad051b1c99/`.
- Fixture process kiểm tra thành công, exit 7 và terminating error exit 1; stdout/stderr đầy đủ, tail và dòng dài được rút gọn có chỉ dẫn. Fixture nằm dưới đường dẫn có khoảng trắng.
- RTK OSS 1.3.0: SHA256 archive khớp `checksums.txt` của release chính thức, `--version`, `git status` và `gain` chạy được. Cargo core thật: raw và RTK cùng exit 0; RTK báo 14 test pass. Output raw 1.724 ký tự, RTK 41 ký tự, giảm 97,6% ký tự ở riêng phép thử này. Package không tồn tại trả exit 101 và giữ diagnostic. Log/report ở `.local/tools/rtk/verification/`; không suy thành tỷ lệ giảm token toàn phiên.
- Hai skill được sửa phần thân, giữ nguyên metadata và rà thủ công. Đã thử validator `quick_validate.py` nhưng Python local thiếu PyYAML nên chưa có kết quả validator tự động.

Các artifact local được Git ignore. Chưa đo tổng token Codex hoặc hiệu quả của Serena; không coi các số byte/ký tự là số token chính xác.

## Bằng chứng Serena ngày 2026-12-09

- Cài thành công serena-agent 2.1.0 bằng uv 0.13.8, Python 3.13.18; rust-analyzer 1.100.1 từ đúng Rust toolchain.
- MCP client subprocess stdio thật đọc chính cấu hình launch của repo, initialize protocol 2025-11-25 và tools/list. Có 24 tool trong context codex/tools; không expose execute_shell_command. get_current_config báo project roko và LSP ready.
- initial_instructions, onboarding, overview owner.rs, find_symbol Session và find_referencing_symbols thực thi thật. Kết quả tham chiếu có CLI, bridge và test; vượt ngân sách 16.000 ký tự nên Serena trả dạng rút gọn. Chưa kiểm chứng tool sửa/rename trên mã sản phẩm.
- File không tồn tại trả isError với FileNotFoundError. write_memory tạo onboarding; memory được tổ chức thành core, development_workflow và memory_maintenance. Report đầy đủ: `.local/serena-verification.json`, log `.local/serena-mcp-check-2.log` và `.local/serena-mcp-stderr.log`.
- Lần index đầu gặp readiness timeout và symbol rỗng, không được coi là bằng chứng thành công. Lần cuối index đủ 140 file Rust, không có WARNING/ERROR trong `.local/serena-index-final.log`.
- Baseline hiện tại exit 0: 170 test pass, 0 fail, 1 ignored; policy 140 Rust file, parser PowerShell, fmt và Clippy đạt. Log `.local/checks/d521334247ea4b348b97e1cc27671f61/`.
- Tool Serena chưa xuất hiện trong danh sách tool native của phiên chat đang chạy; cần nạp lại MCP/Codex và kiểm tra riêng. Không tuyên bố raw client là bằng chứng kết nối native, giảm token hoặc tăng tốc tổng thể.
