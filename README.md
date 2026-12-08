# Roko

Công cụ desktop viết bằng Rust để tạo asset game 2D, ưu tiên khả năng người dùng và AI cùng chỉnh sửa project qua MCP.

**Trạng thái:** có Cargo workspace, document core và CLI demo không có GUI. MCP server, animation và editor desktop chưa được triển khai.

- [Kế hoạch giai đoạn đầu](docs/phase-0.md)
- [Môi trường và thư viện](docs/environment.md)
- [Kiến trúc dự kiến](docs/architecture.md)
- [Phạm vi sản phẩm](docs/product-scope.md)
- [Cấu trúc thư mục và ranh giới module](docs/repository-layout.md)
- [Roadmap và điều kiện nghiệm thu](docs/roadmap.md)
- [Hướng dẫn Codex](AGENTS.md)

Kiểm tra môi trường từ PowerShell:

```powershell
./scripts/doctor.ps1
```

Build và kiểm tra (cần tải dependency lần đầu bằng `cargo fetch`):

```powershell
./scripts/check.ps1
cargo run --locked -p roko-cli -- demo
cargo run --locked -p roko-cli -- export .local/demo/potion.roko .local/demo/reexport.png
```

Nếu terminal cũ chưa nhận Cargo, dùng `& "$env:USERPROFILE\.cargo\bin\cargo.exe"` thay cho `cargo` hoặc mở lại terminal. Script check đã có fallback này.

Demo sinh project `.roko` hai layer, PNG trong suốt 32×32 và preview 8x trên nền ô vuông trong `.local/demo/`. Mẫu được tạo bằng command core, lưu rồi mở lại trước khi xuất. Đây là fixture kiểm chứng kỹ thuật, không phải ảnh do AI sinh.

| Crate | Chức năng hiện tại |
| --- | --- |
| `roko-core` | Layer, chỉnh vùng RGBA8, revision, batch nguyên tử, undo/redo dạng delta |
| `roko-render` | CPU reference compositor: source-over trong linear light |
| `roko-io` | Project v1 gồm metadata + pixel nhị phân; lưu thay thế qua file tạm; PNG |
| `roko-cli` | Tạo demo và xuất PNG từ project |

Giới hạn ban đầu: canvas tối đa 1024×1024, 16 layer, 128 lệnh/batch, payload pixel 16 MiB/batch; history 128 nhóm và ngân sách 64 MiB. History không lưu vào project. Xem [hợp đồng kiến trúc](docs/architecture.md) trước khi mở rộng các giới hạn.

Workflow GitHub Actions kiểm tra trên Windows và Ubuntu khi repository được đưa lên GitHub; việc chạy local không thay thế kết quả CI hosted.

Mã viết tay không có comment, kể cả Rust doc comment. Giải thích kỹ thuật nằm trong docs/ và README của module. `scripts/check.ps1` kiểm tra quy tắc này, dependency và vị trí module trước khi chạy baseline Rust. `config/architecture.json` phân biệt package active/planned; các thư mục planned chưa có tính năng chạy được.

Executable CLI nằm ở `apps/roko-cli`; thư viện dùng chung ở `crates/`; công cụ kiểm tra ở `tools/`. Các thư mục session/tools/ui/mcp/vfx/rig và desktop/MCP executable đã có vị trí cùng phạm vi trách nhiệm để triển khai theo roadmap.

Skills riêng của repository nằm trong `.agents/skills/`. Đây là hướng dẫn làm việc cho Codex, không phải các agent tự chạy hoặc thư viện của ứng dụng.
