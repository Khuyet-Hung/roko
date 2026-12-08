# Giai đoạn 0: chuẩn bị và chứng minh nền tảng

## Mục tiêu

Cho Codex đủ ngữ cảnh, công cụ và tiêu chí nghiệm thu để thực hiện dự án theo từng lát cắt chạy được. Codex phụ trách triển khai; người dùng quyết định phạm vi sản phẩm và đánh giá chất lượng trải nghiệm, mỹ thuật.

## Trạng thái ngày 2026-12-08

- [x] Kiểm tra thư mục dự án: trống trước khi chuẩn bị.
- [x] Tìm thấy Git và ripgrep.
- [x] Tạo AGENTS.md và ba skill riêng cho repository.
- [x] Tạo script kiểm tra môi trường.
- [x] Chạy doctor bình thường và kiểm tra chế độ Strict phát hiện prerequisite thiếu.
- [x] Kiểm tra cấu trúc frontmatter cơ bản và đường dẫn tài nguyên của ba skill.
- [x] Cài hoặc xác nhận Rust MSVC toolchain, rustfmt và clippy.
- [x] Cài hoặc xác nhận MSVC C++ build tools và Windows SDK.
- [x] Biên dịch và chạy chương trình Rust tối thiểu để kiểm chứng linker.
- [x] Khởi tạo Git repository nếu chưa có, không ghi đè cấu hình người dùng.
- [x] Pin Rust 1.100.1 đã build kiểm chứng trong rust-toolchain.toml.
- [x] Chọn dependency tương thích và tạo Cargo.lock từ lần build workspace thực tế.
- [x] Tạo Cargo workspace và baseline kiểm tra tự động.
- [x] Kiểm chứng MCP với client SDK/process stdio thật; cấu hình Codex dự án đã tạo, tool call native chưa kiểm chứng.

Validator skill chính thức đã được thử nhưng chưa chạy được vì Python runtime thiếu PyYAML. Kiểm tra cấu trúc cơ bản không thay thế đầy đủ validator; chạy lại `quick_validate.py` của skill-creator khi có PyYAML. Ba skill đã xuất hiện trong danh mục skill của phiên tiếp theo.

M0: đã cài Rust 1.100.1 (MSVC x64), rustfmt/clippy, Visual Studio Build Tools 2022 17.14.45 và Windows SDK (library directory 10.0.26100.0). `doctor.ps1 -Strict` thành công. `smoke-rust.ps1` chạy thành công fmt, clippy với warnings-as-errors, compile, MSVC link và thực thi EXE. Không có yêu cầu reboot từ installer Microsoft.

## Thứ tự thực hiện

Quy mô đầy đủ và mốc kế tiếp được quản lý trong [product-scope.md](product-scope.md), [repository-layout.md](repository-layout.md) và [roadmap.md](roadmap.md). Session đã active tại M2a; tools, UI, MCP, VFX và rig còn planned, chưa được coi là implementation.

A0 đã hoàn thành local: executable chuyển vào apps, code tách module theo trách nhiệm, bỏ comment Rust, kiểm tra ranh giới dependency/vị trí package/comment tự động. Baseline đạt 27 test (23 sản phẩm, 4 policy), format và Clippy. Project/PNG demo sau refactor giống từng byte với kết quả trước đó. CI hosted chưa chạy.

### M0 — Môi trường build

Chạy doctor, chuẩn bị Rust và bộ linker Windows. Nghiệm thu bằng một chương trình Rust biên dịch và chạy được, không chỉ bằng `rustc --version`. Cài fmt/clippy. Nếu sandbox hạn chế tải hoặc cài ngoài workspace, thực hiện qua cơ chế cấp quyền phù hợp và ghi rõ trạng thái.

### M1 — Document core không có GUI

Document RGBA8 nhỏ, layer có ID, lệnh tạo layer và chỉnh vùng pixel, revision, một nhóm undo/redo, lưu/mở project phiên bản đầu và xuất PNG. Chốt quy ước tọa độ/alpha trong kiến trúc trước khi viết renderer.

Nghiệm thu: cùng chuỗi lệnh cho cùng kết quả; batch lỗi không để lại sửa đổi một phần; undo/redo phục hồi đúng pixel; lưu/mở không mất dữ liệu; phát hiện revision cũ.

Đã triển khai M1: bốn crate core/render/io/cli, command API có revision và atomic batch, delta history, project v1 và PNG. `scripts/check.ps1` chạy fmt, Clippy và test workspace. CLI demo tạo sprite 32×32 hai layer, lưu/mở `.roko`, xuất PNG và preview nearest-neighbor 8x trên checkerboard. Đã xem preview; PNG xuất lại từ project có cùng SHA256. Workflow Windows/Ubuntu đã tạo nhưng chưa chạy trên GitHub; kiểm chứng hiện tại là local Windows. Chưa có GUI, MCP, frame animation hoặc benchmark GPU.

### M2a — Session owner

Đã triển khai SessionId UUID, DocumentRef có generation và Version có revision. Create/edit/undo/redo/close và job lifecycle dùng Request/Action chung. Cache giữ kết quả chính xác, từ chối conflict/expired thay vì thực thi lại. CLI chỉ phụ thuộc session.

Open/preview/save/export chạy qua worker nhận snapshot copy-on-write. Session poll nhận kết quả và publish staged file; cancel trước commit giữ nguyên file đích. Job có trạng thái, giới hạn và khả năng forget/dọn output. Hợp đồng trong [quyết định 0003](decisions/0003-session-requests-and-jobs.md).

Nghiệm thu local Windows đã đạt: 27 test session và một test core bổ sung cho snapshot, tổng baseline 55 test; format, Clippy, no-comment/dependency policy đều đạt. CLI demo/save/open/preview/export và lệnh re-export đã chạy thật. potion.roko, potion.png, potion-preview.png có cùng SHA256 với bản M1. Chưa kiểm chứng GUI, IPC, MCP transport hoặc hosted CI.

### M2b — Vòng thao tác AI qua MCP

MCP stdio cung cấp đọc document, chỉnh sửa có schema, render preview và undo. Bridge phải kết nối đúng document owner; không để editor và server mỗi bên sửa một bản sao riêng.

Nghiệm thu: Codex/client thật tạo sprite 32×32, tạo layer, vẽ hình đơn giản, nhận preview, đổi màu, undo và xuất PNG đúng pixel. Ghi lại request/result và artifact có thể kiểm tra. Thử revision cũ và gọi lại request để kiểm tra chống thực thi trùng. Mock/unit test chưa đủ chứng minh kết nối thật.

Đã triển khai roko-mcp và executable roko-mcp-server. Sáu tool typed vào session, bounded stdio input, pixel solid/base64 và PNG image content; file chỉ trong root chỉ định. Preview encode trên IO/session worker. Request replay giữ nguyên ngay cả khi source file của open đã bị xóa sau khi request được nhận.

Nghiệm thu local Windows đã đạt: client rmcp 3.12.1 chạy process server riêng với discovery protocol 2026-07-28; client JSON-RPC stdio độc lập kiểm tra legacy 2025-11-25 và stdout sạch. Workflow tạo/sửa/preview/undo/save/open/export kiểm tra PNG pixel bằng decoder độc lập, đồng thời kiểm tra retry/conflict/expired/stale, schema/payload/path/cancel và line quá lớn. Baseline tổng 67 test, format/Clippy/policy đạt. Transcript cùng project/PNG được tạo ở .local/mcp-evidence khi bật ROKO_MCP_EVIDENCE=1; đã xem ảnh preview thực tế.

Descriptor launch ở config/mcp-launch.example.json, cấu hình dự án ở .codex/config.toml và hướng dẫn trong apps/roko-mcp-server/README.md. File TOML đã parse, executable/root có thật; native host cần nạp lại cấu hình và chưa có bằng chứng tool call từ phiên AI. Chưa có IPC tới GUI; hosted CI/Linux và test symlink dành riêng Unix chưa được chạy tại máy Windows này.

### M3 — Editor desktop tối thiểu

Thử eframe/egui với backend wgpu: canvas, zoom/pan, pencil/eraser, layer và undo. MCP sửa đúng document đang hiển thị. Kiểm tra DPI, tọa độ, bàn phím và nhập tiếng Việt; thử pressure nếu có thiết bị.

Nghiệm thu: sửa bằng tay và MCP cho kết quả nhất quán, preview phản ánh thay đổi, UI vẫn phản hồi khi có job nền.

### M4 — Pixel animation MVP

Thêm palette, selection/fill, frame/cel, timing, onion skin và spritesheet + metadata. Đưa CI vào cùng lúc Cargo workspace xuất hiện; tăng kiểm tra theo tính năng thực tế.

## Phân vai công việc

Architecture: ranh giới module và quyết định kỹ thuật. Core: dữ liệu/lệnh/history. UI: thao tác và preview. MCP: giao thức và kết nối AI. Verification: kiểm chứng artifact và hồi quy.

Đây là các vai công việc; một Codex có thể thực hiện tuần tự. Chưa tạo cấu hình multi-agent. Chỉ cân nhắc chia agent khi có module độc lập và nhu cầu thực tế.

## Chưa cần ở giai đoạn này

API key sinh ảnh, GPU AI chuyên dụng, ComfyUI, vector database, cloud backend, hệ plugin tổng quát, runtime rig trong game và giao diện chat tích hợp. Chúng không phải điều kiện để editor nhận lệnh từ một MCP client bên ngoài.
