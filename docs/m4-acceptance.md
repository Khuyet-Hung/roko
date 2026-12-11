# Nghiệm thu M4 — Pixel animation MVP

Ngày 2026-12-11. Chức năng, nghiệm thu local Windows và hosted CI Windows/Ubuntu đã đạt. M4 hoàn tất trong phạm vi đã chốt; M3d tablet/optical timing, M5 và engine import vẫn là các mục riêng.

## Đối chiếu phạm vi

| Hạng mục | Bằng chứng | Trạng thái |
| --- | --- | --- |
| Pencil/eraser/fill, selection và mask | 0015–0017; exact RGBA, batch/history/stale/cancel và UI/MCP thật | Đạt local Windows |
| Flip, clipboard, rotate, resize | 0018–0023; project/PNG oracle, shared session, undo/redo và failure paths | Đạt local Windows |
| Resize Shift, Esc giữa gesture và preview khi giữ chuột | Bổ sung native ở 0023; revision/dirty/Redo và pixel kiểm tra bên dưới | Đạt local Windows |
| Palette lưu project | 0024; CRUD/history, v2 reader/writer và raster giữ nguyên | Đạt local Windows |
| Frame/cel/timing | 0025; timeline/CRUD/history, project v3, frame-scoped preview/edit/export và giới hạn 64 frame/64 MiB | Đạt local Windows |
| Playback | 0026; duration clock/cache, Loop/one-shot/Pause native, project và PNG giữ nguyên | Đạt local Windows |
| Onion skin | 0027; adjacency/direction/opacity, blend tolerance riêng với exact document pixels, cache/stale isolation | Đạt local Windows |
| Tag | 0028; CRUD/history, stable IDs, project v4, phát riêng tag và export pixel không đổi | Đạt local Windows |
| Spritesheet + metadata | 0029; UI/MCP Auto/custom, PNG/JSON/frame/timing/tag, staged publication/replay/cancel, tám bundle đúng 27648 pixel | Đạt local Windows |
| Repository checks và hosted CI | Baseline dưới đây; Windows/Ubuntu push/PR, pinned toolchain, fmt/policy/parser/Clippy/tests; run 48821387027 cho SHA 5b21fb5f91b0ae2c1b6298709d9129acfd12f755 | Đạt local và hosted |

Các quyết định nằm trong `docs/decisions/`. Trạng thái chưa triển khai trong phần kết quả cũ là lịch sử tại thời điểm đó; bảng này và kết quả mới trong phase-0 là trạng thái hiện tại.

## Kiểm tra mới trong lần chốt

Doctor đạt Rust 1.100.1/MSVC/Windows SDK. `scripts/check-summary.ps1` đạt 257 test, 0 fail, 1 benchmark ignored; 206 Rust file đạt comment/size/dependency policy, PowerShell parser, fmt và Clippy. Elapsed 49,4 s; logs `.local/checks/bfa96589d31644f6adffa27fb057fec3/{stdout,stderr}.log`. Không có thay đổi Rust trong lần chốt này; đã dùng Serena overview/body để đối chiếu gesture/overlay và RTK cho Git summaries/diff check. Full baseline dùng wrapper theo hướng dẫn dự án.

Native kiểm tra bằng executable đã build cho 0029, SHA-256 `292e3f0d3930d00d09a1c2eef2e83bc49971498296a3e2a8a03327dd1ea3a543`, DX12/display 125%/zoom nguyên 12×, fixture 32×32 của 0023. Computer-use tạo selection 6×4; cua-driver foreground drag với Shift thành 12×6, revision 4→5, một commit. Không dùng default giữ tỉ lệ 12×8 làm bằng chứng Shift.

Để quan sát giữa gesture, các MCP calls thông thường bị serialize đến sau mouse-up; những lần đó không được tính là bằng chứng preview/Esc. CLI cua-driver chạy drag 10 giây trên đúng cửa sổ riêng; computer-use cùng workflow quan sát và gửi Escape trước khi CLI thả chuột. Đã thấy hình preview và nhãn 14×7 ở revision 13, không dirty, Redo vẫn bật. Run Esc riêng thấy preview 13×7 ở revision 15; Escape khôi phục hình nguồn/outline 12×6. Sau mouse-up và worker settle vẫn revision 15, không dirty, Redo vẫn bật; không có commit muộn. Text status cuối còn nhãn resize gần nhất; kết luận dựa trên hình, revision, history và file, không dựa vào thông báo thành công giả.

Save/Export sau Esc: đủ 4096 byte RGBA project và 1024 pixel PNG đúng oracle nearest-neighbor độc lập cho 6×4→12×6, gồm hidden RGB và transparent composite. Project trước/sau Esc cùng revision 15 và raster giống nhau. PNG SHA-256 `ad8b054157f1746d738e535fd92cd03376e8615511efa8f4b4f0a8ae44ecbec3`. Evidence `.local/m4-acceptance/`: `native-cancel.json`, `pixel-verification.json`, `verify.py`, `before-cancel.roko`, CLI log/script. File native cuối ở `.local/handle-evidence/desktop/m4-after-cancel.{roko,png}`. Ảnh preview native đã được xem trong chat; các file `m4-held-preview.png`/`m4-script-held.png` của thử nghiệm serialize không phải bằng chứng giữ chuột.

## Mục còn chờ và giới hạn

Người dùng đã chỉ định `https://github.com/Khuyet-Hung/roko.git`; remote origin được cấu hình và source M4 đã push. [Hosted run 48821387027](https://github.com/Khuyet-Hung/roko/actions/runs/48821387027) ứng với SHA `5b21fb5f91b0ae2c1b6298709d9129acfd12f755`: Windows job 150110865901 và Ubuntu job 150110865553 đều success, gồm fmt/policy/Clippy/tests. Đây là bằng chứng remote riêng, không suy từ baseline Windows. Các thay đổi sau M4 cần CI theo SHA riêng.

Import engine cụ thể thuộc gate trước phát hành trong roadmap; schema Roko trung lập của spritesheet không tự chứng minh adapter engine. M3d IME/tablet/photon timing, M5 autosave/recovery/packaging, VFX và rig vẫn giữ milestone riêng. Không nâng các trần dữ liệu hoặc hứa realtime/FPS từ lần nghiệm thu này.
