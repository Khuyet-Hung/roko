# Môi trường và tài nguyên

## Kết quả kiểm tra ban đầu

Ngày 2026-12-08: Git và rg có trong PATH. Không tìm thấy rustup/rustc/cargo trong PATH hoặc rustup/cargo ở vị trí mặc định của tài khoản. Không tìm thấy vswhere ở vị trí chuẩn của Visual Studio Installer. Đây không phải bằng chứng toàn máy không có bản cài tùy chỉnh.

Node/npm/npx và winget không tìm thấy trong PATH phiên hiện tại. Runtime Node/Python đi kèm Codex có thể phục vụ tác vụ chuẩn bị, nhưng không phải dependency sản phẩm.

## Kết quả sau cài đặt bước 1

Đã kiểm chứng ngày 2026-12-08 trên Windows x64:

| Thành phần | Phiên bản/trạng thái |
| --- | --- |
| Rust/rustc | 1.100.1, x86_64-pc-windows-msvc |
| Cargo | 1.100.1 |
| rustup | 1.29.3 |
| rustfmt | 1.11.0-stable |
| clippy | 0.1.100 |
| Visual Studio Build Tools 2022 | 17.14.45, có MSVC x64/x86 |
| Windows SDK | Library directory 10.0.26100.0; installer 10.1.26100.9457 |

Winget có sẵn khi kiểm tra lại và đã được dùng để cài `Microsoft.VisualStudio.2022.BuildTools` và `Rustlang.Rustup` từ nguồn winget. Installer đã xác minh hash. Microsoft installer báo hoàn tất, không yêu cầu reboot.

Đã chạy thành công `./scripts/doctor.ps1 -Strict` và `./scripts/smoke-rust.ps1`. Smoke tạo một package thử trong `.local/toolchain-smoke` (được gitignore), kiểm tra fmt/clippy và compile/link/run bằng MSVC; không có dependency bên ngoài. Trong M1, `cargo fetch` đã tải crates và tạo Cargo.lock; workspace đã build/test thành công. GPU, GUI và MCP chưa được kiểm chứng.

Nếu terminal cũ chưa nhận Cargo qua PATH, mở lại terminal/Codex. Hai script có fallback tới thư mục Cargo mặc định để vẫn chạy được trong phiên hiện tại.

## Bắt buộc để bắt đầu code

1. Rust qua rustup, target `x86_64-pc-windows-msvc` nếu máy Windows x64; xác nhận kiến trúc trước khi cài.
2. MSVC linker/C++ tools và Windows SDK phù hợp. Dùng hướng dẫn chính thức; kiểm tra điều kiện license phù hợp với người dùng/tổ chức.
3. `rustfmt`, `clippy`, Git và khả năng tải crates qua mạng khi setup.
4. Một MCP client có thể đăng ký server local và nhận ảnh preview. Dùng Codex hiện có để kiểm chứng nếu cấu hình phiên hỗ trợ.

Nguồn: [Rust installation](https://rust-lang.org/tools/install/), [MSVC prerequisites](https://rust-lang.github.io/rustup/installation/windows-msvc.html).

Sau khi cài, mở lại terminal nếu PATH chưa cập nhật rồi chạy:

```powershell
./scripts/doctor.ps1 -Strict
rustup component add rustfmt clippy
```

Doctor chỉ là chẩn đoán. Dùng `./scripts/smoke-rust.ps1` để kiểm chứng compile/link/run. Không có script tự cài hệ thống; lần cài đã thực hiện trực tiếp sau khi xác nhận kiến trúc và nguồn installer.

## Thư viện cho dự án

Dependency M1 đã được resolve/build và ghi trong Cargo.lock: thiserror, serde/serde_json, png và tempfile. M2a thêm uuid v4 cho namespace session; worker/channel dùng thư viện chuẩn Rust. M2b thêm rmcp 3.12.1, tokio, schemars và base64; chỉ bật server/macros/schema/stdio cần dùng, client/child-process dùng trong test. Dùng crate png trực tiếp thay image. egui/wgpu vẫn chưa thêm vào dependency graph.

| Nhu cầu | Lựa chọn ban đầu | Ghi chú |
| --- | --- | --- |
| UI desktop | egui + eframe | Prototype input/DPI/IME trước khi chốt |
| GPU | wgpu qua backend eframe | Giữ version tương thích, chưa thêm renderer phức tạp |
| MCP | rmcp | SDK Rust chính thức; chỉ bật transport cần dùng |
| Serialize/schema | serde, serde_json, schemars nếu cần | Theo yêu cầu schema của rmcp đã chọn |
| PNG | image với feature cần thiết | Tránh bật tất cả codec mặc định |
| Async adapter | tokio | Giới hạn ở IO/jobs, core không phụ thuộc runtime |
| Error/log | thiserror, tracing, tracing-subscriber | Log MCP stdio đi stderr |
| Test | cargo test; proptest khi có invariant phù hợp | Benchmark thêm khi có workload thực tế |

Toolchain đã pin và Cargo.lock đã tạo từ lần build thực tế. Khi thêm dependency mới, kiểm tra docs/API, resolve và build tương thích trước khi cập nhật lockfile.

Nguồn: [eframe](https://docs.rs/eframe/latest/eframe/), [wgpu](https://wgpu.rs/), [rmcp](https://github.com/modelcontextprotocol/rust-sdk), [serde](https://serde.rs/).

## Skills và agents

`AGENTS.md` chứa quy tắc lâu dài cho repository. `.agents/skills/` chứa workflow chỉ đọc khi liên quan:

- `roko-core-editing`: sửa document, pixel, command/history và persistence.
- `roko-mcp-integration`: nối tool/schema/transport vào document owner.
- `roko-graphics-verification`: kiểm tra hình ảnh, animation và kết quả xuất.

Không cài skill bên thứ ba trong lần chuẩn bị này. Các workflow ở trên được viết riêng cho hợp đồng dữ liệu của Roko. Nếu thêm skill ngoài, đọc nội dung và nguồn trước, kiểm tra nó phù hợp Rust desktop thay vì chỉ dựa vào lượt cài.

Không tạo agent TOML hoặc đổi global Codex config ở bước này. Các vai trong phase-0 là phân công trách nhiệm, không phải cấu hình thực thi tự động.

Nguồn cấu hình: [Customization](https://learn.chatgpt.com/docs/customization/overview), [Build skills](https://learn.chatgpt.com/docs/build-skills).

## Tài nguyên kiểm chứng cần tạo cùng code

Fixture tự tạo: sprite 32×32, pixel ở bốn góc, layer chồng có alpha, hai frame khác timing, palette nhỏ và một project round-trip. Ghi rõ origin của asset bên ngoài nếu bổ sung. Dùng fixture để so sánh dữ liệu pixel và xem ảnh thực tế.

Chưa cần cài Docker, Node/npm, Python hệ thống, AI image backend hoặc MCP server filesystem bao quát chỉ để chạy Rust editor.
