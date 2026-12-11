# Giai đoạn 0: chuẩn bị và chứng minh nền tảng

## Mục tiêu

Cho Codex đủ ngữ cảnh, công cụ và tiêu chí nghiệm thu để thực hiện dự án theo từng lát cắt chạy được. Codex phụ trách triển khai; người dùng quyết định phạm vi sản phẩm và đánh giá chất lượng trải nghiệm, mỹ thuật.

## Workflow context ngày 2026-12-09

Cập nhật gate Godot ngày 2026-12-12: đã tìm đúng project/runtime 4.7.2 .NET hiện có, làm addon SpriteFrames riêng và kiểm bằng MCP/engine thật; không sửa game. Import/reimport 1536 texture pixels exact, runtime ANGLE 131072 pixels max error 0, timing/tag/alpha/nearest đạt trong phạm vi ghi nhận. Sửa timebase 1000 để giữ 1 ms trước min-clamp của Godot, test serialize/load cả 1/60000 ms. Godot CI Windows/Ubuntu xanh cho source 6035224, baseline đầy đủ 269 pass/0 fail/1 ignored; artifact và giới hạn native OpenGL/clock ở [nghiệm thu Godot](godot-acceptance.md). Đây là gate trước mở rộng engine/VFX, không hoàn tất M6.

Trạng thái mới nhất M4/M5 ngày 2026-12-11: M4 đã có hosted CI Windows/Ubuntu xanh ở run 48821387027. M5 đã triển khai autosave/recovery qua shared gateway, golden v1–v4, workload animation release và gói portable. Baseline mới 268 pass/0 fail/1 ignored, policy 215 Rust file/fmt/Clippy/parser đạt. Desktop crash → recovery → Save/Export đã kiểm đúng pixel và project byte, file gốc giữ nguyên. Package smoke local qua CLI và MCP stdio thật đạt; hosted Windows/Ubuntu và portable smoke trên Windows runner mới đã đạt ở run 48826390830. Chi tiết và giới hạn ở [nghiệm thu M5](m5-acceptance.md). Các kết quả bên dưới là lịch sử từng đợt, không thay thế trạng thái mới nhất.

Đã thêm `scripts/check-summary.ps1` chạy baseline gốc với stdout/stderr đầy đủ trong `.local/checks/`, giữ exit code và giới hạn console. Fixture process kiểm tra thành công, thất bại và terminating error được chạy trong baseline. Lượt baseline thật ngoài sandbox đạt 151 test, một benchmark ignored, policy 124 Rust file, parser PowerShell/fmt/Clippy. RTK OSS 1.3.0 cài local, xác minh checksum và thử Cargo thành công/lỗi; chưa bật proxy, global hook hoặc thêm dependency sản phẩm. Serena 2.1.0 và rust-analyzer đã cài theo yêu cầu người dùng, có cấu hình MCP theo repo và rule dùng symbol tools; kiểm chứng transport và giới hạn được ghi trong [workflow context](context-efficiency.md). Đây là cải thiện tooling, không thay trạng thái milestone.

## Trạng thái ngày 2026-12-08

Cập nhật sau nghiệm thu M2b: người dùng xác nhận MCP Roko kết nối native Codex thành công và toàn bộ workflow hướng dẫn chạy đúng. Đây là bằng chứng do người dùng báo; chưa thu transcript native trong lần cập nhật này. Các ghi chú chưa kiểm chứng native bên dưới mô tả trạng thái trước xác nhận này.

M3a gateway, M3b IPC và M3c desktop pixel/event ring đã triển khai. Cửa sổ Windows wgpu DX12 chạy thật tại display 125%; raw MCP stdio sửa đúng document đang hiển thị. Native Codex attached, IME/tablet và đo UI thuộc M3d; M3 chưa hoàn thành toàn bộ. Chi tiết ở quyết định 0007.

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

M3c đã kiểm chứng local Windows ngày 2026-12-08: desktop eframe/egui 0.38, wgpu DX12, canvas physical integer zoom/nearest, pencil/eraser run batch, màu/layer/shared history, file jobs và local event ring 256 entry. Baseline 104 test, 13 test mới M3c; fmt/Clippy/policy 91 Rust file/parser PowerShell đạt. Không nới file-size hoặc bỏ check.

Cửa sổ thật ở DPI 125% đã được thao tác New/draw/erase/undo/redo/layer Unicode/save/export/open/zoom/pan/grid và đóng exit 0. Raw MCP stdio sidecar sửa cùng document hiển thị, revision 7→8; UI export, MCP preview và export có cùng SHA256, không đổi sau zoom/pan. Assets/transcript ở .local/desktop-smoke và .local/desktop-evidence. Chi tiết backend workaround, điều đã thử và phần M3d chưa thử nằm trong quyết định 0007. Các đoạn M3a/M3b dưới đây là lịch sử bằng chứng của từng đợt.

M3b đã kiểm chứng local Windows ngày 2026-12-08: roko-bridge authenticated TCP loopback, descriptor private, resume credential, bounded frames/connections và --connect ở MCP sidecar. roko-session-host là process owner không GUI; không coi là desktop. Baseline tổng 91 test, fmt/Clippy/parser/policy 76 Rust file đạt, gồm 12 test mới M3b. SDK sidecar và IPC client độc lập sửa cùng owner, PNG pixel đúng; cancel/file/replay, raw auth/version/frame/limits/deadline và reconnect sau commit đều kiểm tra thật. Chi tiết ở quyết định 0006.

Baseline chạy với CARGO_TARGET_DIR=.local/target-m3a-check ngoài sandbox vì sandbox tự thêm ACE làm endpoint fail closed; không nới DACL user/SYSTEM. Native config/kết nối headless đang dùng được giữ nguyên. Còn M3c GUI/event ring và M3d nghiệm thu người/AI trong editor; native Codex attached, hosted CI/Unix và đo UI chưa kiểm chứng.

M3a đã kiểm chứng local Windows ngày 2026-12-08: Gateway multi-client cấp ID nội bộ, cache retry/conflict/expired, giữ high-water mark và quota 16 client; GatewayHost chạy owner thread với queue 32 request/32 MiB. FileRoot và mã lỗi session dùng chung với MCP headless. Thêm 12 test cho gateway/mailbox: hai nguồn đồng thời cùng revision chỉ một commit, history chung, mất response rồi retry, giới hạn count/byte/cache/counter, lỗi path được cache và replay open sau khi xóa source.

Baseline hiện tại đạt 79 test toàn workspace, fmt, Clippy warnings-as-errors, policy 59 Rust file và parser PowerShell. Workflow MCP SDK/legacy và failure tests vẫn chạy qua executable process thật. Lệnh kiểm chứng: đặt CARGO_TARGET_DIR vào .local/target-m3a-check rồi chạy ./scripts/check.ps1; target/debug/roko-mcp-server.exe đang được native client sử dụng nên Windows chặn ghi đè ở target mặc định. Không dừng server đang kết nối. Chưa kiểm chứng IPC/auth/resume, event ring, desktop GUI, peak RSS/độ trễ UI, hosted CI hoặc Unix symlink test.

Thử eframe/egui với backend wgpu: canvas, zoom/pan, pencil/eraser, layer và undo. MCP sửa đúng document đang hiển thị. Kiểm tra DPI, tọa độ, bàn phím và nhập tiếng Việt; thử pressure nếu có thiết bị.

Nghiệm thu: sửa bằng tay và MCP cho kết quả nhất quán, preview phản ánh thay đổi, UI vẫn phản hồi khi có job nền.

### M4 — Pixel animation MVP

Thêm palette, selection/fill, frame/cel, timing, onion skin và spritesheet + metadata. Đưa CI vào cùng lúc Cargo workspace xuất hiện; tăng kiểm tra theo tính năng thực tế.

Chốt local ngày 2026-12-11: danh sách chức năng M4 và native Resize Shift/Esc/preview giữ chuột đã đạt. Baseline mới nhất 257 pass/0 fail/1 ignored, policy 206 Rust file/fmt/Clippy/parser đạt; PNG/project sau Esc đúng toàn bộ pixel và không commit muộn. Hosted CI Windows/Ubuntu đã đạt ở run 48821387027 cho SHA 5b21fb5; M4 hoàn tất phạm vi đã chốt. Bảng đối chiếu và evidence ở [nghiệm thu M4](m4-acceptance.md); các đoạn bên dưới là diễn tiến lịch sử từng đợt.

Đợt đầu M4 ngày 2026-12-08 đã có Fill/G: bốn hướng, đúng RGBA8 trên layer được chọn, worker tính plan rồi owner poll kiểm tra revision và commit một undo group. UI/MCP dùng chung Action::Fill; no-op giữ history/redo, stale/cancel không sửa. Baseline 134 test đạt, một benchmark ignored; MCP stdio headless/attached thật, desktop DX12 125% G/click/undo/redo/save/export và zoom 12→13/pan đã kiểm chứng. PNG UI/MCP cùng hash và đúng từng pixel. Planning toàn canvas 1024×1024 release đo một lần 48.2907 ms; chưa phải latency desktop. Chi tiết và artifact ở [0015](decisions/0015-exact-flood-fill.md). Đợt tiếp có Rectangle/R, Fill/Clear region qua session và Esc; desktop/PNG/MCP cùng hash đã kiểm chứng, baseline hiện tại 138 test đạt (0016). Đợt 0017 đã thêm mask chữ nhật cho Pencil/Eraser/flood Fill, giữ vùng qua tool/revision; baseline hiện tại 144 test đạt. UI thật và MCP headless/attached đã kiểm chứng, PNG đúng từng pixel. Đợt 0018 đã thêm lật ngang/dọc rectangle qua worker/session/UI/MCP, 151 test đạt và PNG đúng từng pixel. Vùng chọn vẫn là overlay tạm; đã có copy/cut/paste trong phiên qua UI/MCP; Cut chờ paste, nguồn nét đứt và click chọn đích, đã bỏ Move riêng (0020); Paste thành công tự bỏ vùng chọn, UI tests và kiểm tra trực quan bổ sung đã đạt; computer-use được người dùng cho phép đã xác nhận Copy/Cut bỏ chọn, vẽ ngoài vùng Paste và Undo đúng pixel, baseline hiện tại 170 test đạt và PNG/project đúng từng pixel; rotate 90° và resize được cập nhật ở các đợt 0021/0022 bên dưới. Palette có lưu trong project, frame/cel/timing, onion skin, tag và spritesheet chưa triển khai; M4 chưa hoàn thành toàn bộ.

Đợt Rotate 90° ngày 2026-12-09 (0021) thêm hai hướng, giữ góc trên trái và đổi width/height; worker tính plan, owner poll commit một undo group, no-op giữ redo, stale/cancel/đích vượt canvas không sửa. UI có hai nút và selection theo đích; MCP op=rotate. Doctor đạt; baseline hiện tại 180 test pass, 0 fail, 1 benchmark ignored, policy 147 Rust file/fmt/Clippy/parser đạt. MCP SDK/process stdio thật headless/attached kiểm tra success/failure và PNG/project đúng pixel. GUI đã chốt ngày 2026-12-10 bằng computer-use sau khi người dùng yêu cầu tiếp tục bước chuyển công cụ: xoay phải/trái, selection đổi chiều, undo/redo, lỗi vượt biên và zoom/pan đạt; project/PNG so độc lập đủ pixel. Cua-driver không tạo selection bằng drag nên không dùng làm bằng chứng GUI Rotate. Chi tiết và evidence ở 0021. Palette lưu project và animation vẫn chưa triển khai; resize được cập nhật ở đợt 0022 bên dưới. M4 chưa hoàn tất.

Đợt Resize ngày 2026-12-10 (0022) đã hoàn tất local Windows: nearest-neighbor theo tâm pixel, width/height độc lập, giữ góc trên trái/canvas, clear nguồn rồi thay đích, một undo group qua worker/poll owner. UI/MCP dùng Action::Resize và output destination chung; identity/no-op giữ redo, stale/cancel/đích sai không sửa. Doctor và baseline 191 test pass, 0 fail, 1 benchmark ignored, policy 155 Rust file/fmt/Clippy/parser đạt. MCP process stdio headless/attached thật đạt success/failure, GUI DX12/display 125% đã nhập kích thước/phóng/thu/undo/redo/no-op/lỗi vượt biên/zoom/pan; project/PNG so độc lập đủ raw RGBA/pixel. Chi tiết/evidence trong [0022](decisions/0022-region-resize.md). Palette lưu project và frame/cel/timing/onion skin/tag/spritesheet chưa triển khai; M4 chưa hoàn tất.

Đợt kéo góc Resize ngày 2026-12-10 ([0023](decisions/0023-resize-handles.md)) đã có bốn handle trong Rectangle/R, giữ góc đối diện, mặc định giữ tỉ lệ, Shift tự do và Esc hủy. Preview worker không sửa document; thả gửi một ResizeTo qua session. Doctor và baseline hiện tại 198 test pass, 0 fail, 1 benchmark ignored, policy 164 Rust file/fmt/Clippy/parser đạt. MCP headless/attached thật đạt preview/commit/cancel/stale/replay. GUI DX12/125% kéo phóng/thu bằng hai góc đối diện và undo/redo đạt; project/PNG đúng từng pixel. Preview khi giữ chuột và Shift/Esc giữa gesture có test tự động, chưa quan sát native do giới hạn API GUI. Palette lưu project và animation vẫn chưa triển khai; M4 chưa hoàn tất.

Đợt Palette ngày 2026-12-10 ([0024](decisions/0024-project-palette.md)) đã hoàn tất local Windows: tối đa 256 swatch RGBA8 trong document; UI thêm/thay/xóa/chọn màu, Command::SetPalette qua session batch/history chung với MCP. Sửa bảng màu giữ nguyên raster; stale/lỗi batch không đổi state hoặc mất redo. Project writer v2 lưu palette, reader mở v1 với tám màu mặc định. Doctor và baseline hiện tại 209 test pass, 0 fail, 1 benchmark ignored; policy 170 Rust file/fmt/Clippy/parser đạt. MCP process stdio headless/attached thật và GUI cua-driver DX12/125% đạt; palette/project raw raster được so độc lập sau save/open/undo/redo. Frame/cel/timing, onion skin, tag và spritesheet chưa triển khai; M4 chưa hoàn tất.

Đợt Frame/cel/timing ([0025](decisions/0025-frame-cel-timing.md)) triển khai ngày 2026-12-10, hoàn tất GUI/artifact ngày 2026-12-11: timeline thêm/chọn/duplicate/delete frame, duration 1..60000 ms, cel theo layer và frame ID ổn định, undo/redo/session/MCP chung. Tối đa 64 frame và tổng raster logic 64 MiB; duplicate dùng Arc/COW nhưng sửa độc lập. Project writer v3 giữ mọi cel/timing/high-water, reader hỗ trợ v1/v2. Baseline hiện tại 225 test pass, 0 fail, 1 benchmark ignored; policy 182 Rust file/fmt/Clippy/parser đạt. MCP process stdio headless/attached và GUI DX12/125% đạt; native save/open/undo/redo và đủ RGBA/PNG được đối chiếu độc lập. Chọn frame không dirty, preview kiểm tra cả Version/frame ID. Playback, onion skin, tag và spritesheet chưa triển khai; M4 chưa hoàn tất.

Playback ([0026](decisions/0026-animation-playback.md)) hoàn tất local Windows ngày 2026-12-11: Play/Pause/Loop trong timeline, tải trước preview pin Version/frame, cache RGBA tối đa 64 MiB, đồng hồ monotonic theo tổng duration và tự dừng khi document/revision đổi. Không sửa dirty/history/project/session API. Baseline mới nhất 230 test pass, 0 fail, 1 benchmark ignored; policy 186 Rust file/fmt/Clippy/parser đạt. Native cua-driver DX12/125% đã kiểm tra ba màu, Pause giữ frame, loop và one-shot; sampling timings 100/250/50 và 1000/2500/500 ms, PNG/project sau playback trùng byte tham chiếu. Timing UIA có sai số polling, không phải presentation/photon timing. Artifact `.local/playback-evidence/`, chi tiết tại 0026. Onion skin, tag và spritesheet còn lại chưa triển khai; M4 chưa hoàn tất toàn bộ.

Onion skin ([0027](decisions/0027-onion-skin.md)) hoàn tất local Windows ngày 2026-12-11: một frame trước/sau không wrap, đỏ/xanh, Previous/Next và opacity 0..100%; overlay dưới frame hiện tại, ẩn khi playback/preview resize dự đoán. Preview qua session và cache context/Version tối đa hai RGBA/8 MiB; đổi opacity không tải lại pixel. Baseline mới nhất 236 test pass, 0 fail, 1 benchmark ignored; policy 190 Rust file/fmt/Clippy/parser đạt. Native cua-driver kiểm tra ghost/direction/opacity/endpoints; computer-use đã được phép xác nhận foreground Play/Pause, zoom/pan và bật/tắt. Screenshot blend có sai số tối đa 1 mức/channel; PNG 1024 pixel đúng oracle exact và project trùng byte sau save, revision 3 không đổi. Artifact `.local/onion-evidence/`; chi tiết ở 0027. Tag và spritesheet còn lại chưa triển khai; M4 chưa hoàn tất toàn bộ.

Tag animation ([0028](decisions/0028-animation-tags.md)) hoàn tất local Windows ngày 2026-12-11: core/session/UI/MCP CRUD tag có stable ID, tên duy nhất, hai frame mốc inclusive; tối đa 64 tag/128 byte tên, batch/history/stale/replay chung. Project writer v4 lưu tags/watermark, đọc v1–v3; UI chọn phát All frames hoặc riêng tag. Baseline mới nhất 247 test pass, 0 fail, 1 benchmark ignored; policy 198 Rust file/fmt/Clippy/parser đạt. MCP SDK process stdio headless/attached thật đã đạt; GUI CRUD/undo/redo/save-open/lỗi endpoint qua cua-driver và playback range foreground qua computer-use đã được phép. Raster 12288 byte giữ nguyên qua các project native; PNG cuối trùng tham chiếu pixel/byte. Evidence `.local/tags-evidence/`; spritesheet còn lại chưa triển khai, M4 chưa hoàn tất toàn bộ.

Spritesheet + metadata ([0029](decisions/0029-spritesheet-export.md)) hoàn tất local Windows ngày 2026-12-11: Export sheet trên UI và roko_file/export_spritesheet qua session; all frames/full-canvas/Auto hoặc số cột tùy chọn, PNG+JSON/timing/tags trong thư mục mới, worker stage/owner poll publish và cancel không công bố dở. Baseline mới nhất 257 test pass, 0 fail, 1 benchmark ignored; policy 206 Rust file/fmt/Clippy/parser đạt. MCP SDK stdio headless/attached, UI Auto/custom/refuse-existing/cancel job 64 MiB đạt; decoder độc lập so đủ 27648 pixel của tám bundle và metadata đúng, UI/MCP PNG/JSON trùng byte. Năng lực trong phạm vi M4 đã có triển khai/bằng chứng local Windows; chưa chứng minh adapter/import engine cụ thể hoặc CI remote. Artifact `.local/spritesheet-evidence/`; M3d tablet/full photon timing và M5 recovery/packaging còn là mục riêng, không được suy thành đã hoàn tất sản phẩm.

## Phân vai công việc

Architecture: ranh giới module và quyết định kỹ thuật. Core: dữ liệu/lệnh/history. UI: thao tác và preview. MCP: giao thức và kết nối AI. Verification: kiểm chứng artifact và hồi quy.

Đây là các vai công việc; một Codex có thể thực hiện tuần tự. Chưa tạo cấu hình multi-agent. Chỉ cân nhắc chia agent khi có module độc lập và nhu cầu thực tế.

## Chưa cần ở giai đoạn này

API key sinh ảnh, GPU AI chuyên dụng, ComfyUI, vector database, cloud backend, hệ plugin tổng quát, runtime rig trong game và giao diện chat tích hợp. Chúng không phải điều kiện để editor nhận lệnh từ một MCP client bên ngoài.

### Tiến độ M3d ngày 2026-12-08

IPC snapshot/change feed và attached MCP resources đã triển khai; thêm 4 integration test chạy subprocess thật. Baseline 108 test đạt Windows; fmt, Clippy -D warnings, policy 93 Rust file và parser/no-comment PowerShell đạt. Kiểm tra freshness cùng URI, metadata UI/AI, replay/close, session/cursor sai, ring hết hạn và snapshot recovery. Chưa coi native Codex attached, IME composition/tablet hoặc đo hiệu năng là đạt. Quyết định 0008 ghi hợp đồng và lifetime cấu hình phiên desktop.

Cập nhật native M3d: đã gọi trực tiếp sáu tool roko_editor trong phiên Codex và đọc MCP resources; tạo/vẽ/preview, UI undo → native đọc revision 2 → native redo revision 3, save/export/poll/forget thành công. PNG preview/export cùng hash. Chi tiết và lỗi read đầu tiên đã resume nằm ở quyết định 0008; còn IME/tablet/workload hiệu năng.

Cập nhật workload/input M3d: 111 test và policy 95 Rust file đạt; đã gõ Telex ánh bằng từng phím qua UniKey, test egui preedit/commit/cancel và focus/shortcut. Thêm harness scripts/measure-desktop.ps1; bốn workload debug/release có raw latency/memory/binary hash. Release cuối 1024×1024/16 layer: edit ack median 1.74 ms, preview PNG median 2085.04 ms, sampled working set 480.46 MiB. Sửa race StartPreview khi AI sửa/đóng/mở lại document; không replay mutation hoặc che lỗi thao tác người dùng. Report cuối cleanup thành công sau exact-envelope retry. Chi tiết và giới hạn ở 0009; M3 còn thiết bị/candidate IME và phép đo frame/input-to-photon.

Cập nhật profiling UI M3d: opt-in --profile-output ghi bounded report lúc exit; metadata/current preview observation không expose GPU hoặc mutable state. Baseline 115 test/policy 98 Rust file đạt. Release run-2 đo đủ revision cuối bốn workload: 1024×1024/16 layer callback p95 1.022 ms, metadata-callback-to-CPU-paint-queue revision 28 là 4801.29 ms (một observation). Đếm riêng revision invalidated, không quy callback gap idle thành FPS. Xem quyết định 0010 cho raw/hash/sample counts và giới hạn; không coi là GPU/input-to-photon latency.

Cập nhật tối ưu preview M3d: đo tách stage xác định compositor CPU chiếm phần lớn độ trễ stack lớn; dùng bảng decode sRGB 256 f64 và bỏ đóng góp alpha 0, giữ nguyên pixel/encode/rounding. Baseline hiện tại 117 test đạt, một benchmark opt-in ignored mặc định, policy 101 Rust file/fmt/Clippy/PowerShell đạt. Release desktop/MCP thật đủ bốn workload: 1024×1024/16 layer preview median 219.95 ms (baseline 0009: 2085.04 ms), metadata → CPU paint queue revision cuối 359.76 ms (một observation), cả bốn PNG giống hash trước tối ưu. Đã xem checkerboard/integer zoom qua UI và đóng sạch cửa sổ riêng; không đổi cấu hình native. Chi tiết và giới hạn ở 0011; M3 còn OS IME candidate/tablet và GPU/input-to-photon.

Cập nhật GPU/presentation M3d: PresentMon portable có chữ ký Intel/SHA256 xác minh; probe thiếu quyền ETW thất bại rõ ràng, sau đó người dùng đồng ý UAC cho collector. Hai cửa sổ/root riêng chạy workload thật, raw và report ở .local/presentation-evidence. Run-2 exit 0 có 1597 row Composed: Flip; case 1024×1024/16 layer có 56 row displayed trong QPC window, GPUBusy p95 3.4285 ms. Không quy DisplayLatency hoặc khoảng idle thành input-to-photon/FPS; hai input metric toàn NA. Bốn PNG khớp 0011. Parser được kiểm tra NA/identity/invalid data/grouping/output lifecycle. Người dùng xác nhận không có tablet/bút; chưa cài candidate IME vì chưa nhận xác nhận. Chi tiết 0012; M3 vẫn còn candidate IME, tablet và input-to-photon.

Cập nhật đối chứng input M3d: đã đọc đường ghép Win32k input của PresentMon đúng tag và thêm guard RequireInputSamples. Guard từ chối raw CSV thật toàn NA của 0012, không tạo report yêu cầu input; test bổ sung kiểm tra missing columns, non-displayed samples và numeric displayed. Baseline 117 Rust tests/parser validation/fmt/Clippy/policy đạt. Cửa sổ fixture riêng đã chuẩn bị; đang chờ người dùng sẵn sàng thao tác chuột/bàn phím vật lý, chưa thu số input mới. Không kết luận nguyên nhân NA chỉ từ automation; xem 0013.

Cập nhật lượt input F9: lượt timed đầu toàn NA được người dùng xác nhận chưa thao tác, không coi là đối chứng vật lý đã làm. Lượt mới do người dùng bấm F9 bắt đầu 30 giây, collector exit 0: 1691 row/1685 displayed, all-input 1554 mẫu median/p95 68.4910/72.7942 ms; click 65 mẫu 71.2169/80.8832 ms. Strict RequireInputSamples đạt; đây là software ETW estimate, không phải optical photon latency. Người dùng đã vẽ/pan/đổi màu, document cuối revision 82 được lưu riêng input-result.roko bằng UI. Chi tiết và hash ở 0013. Người dùng đã cho phép thêm Japanese IME; đang cài Language.Basic để nghiệm thu candidate. Tablet vẫn chưa có thiết bị.

Cập nhật Windows IME candidate: người dùng cho phép cài Japanese Basic; Windows báo Installed, không cần restart. Đã giữ en-US/vi cùng input tips gốc và display language en-US, thêm Japanese IME; xử lý và lưu evidence việc Windows tự thêm Vietnamese Telex khi Set language list. Cửa sổ thật ở DPI 125% đã gõ từng phím にほんご, mở native conversion list, chọn/commit 日本語, hủy preedit か trả về 日本語, chuyển lại input Latin rồi Cancel dialog. Document vẫn revision 82, không tạo document mới; artifact project/PNG không đổi hash. Chi tiết 0014. M3 còn thiết bị tablet và phép đo photon quang học, không coi software ETW là phép đo phần cứng đầy đủ.
