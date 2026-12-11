# Nghiệm thu M5 — Độ tin cậy và gói portable

Ngày 2026-12-11. Hợp đồng trong [0030](decisions/0030-recovery-and-release-verification.md). Autosave/recovery, golden binary v1–v4, workload animation release và gói Windows portable đã triển khai và nghiệm thu. Hosted Windows/Ubuntu cùng portable smoke trên Windows runner riêng đều đạt. Không suy smoke local thành máy sạch hoặc phát hành sản phẩm đầy đủ.

## Implementation và kiểm tra dữ liệu

RecoveryService dùng client nội bộ shared gateway, Save/PollState/Cancel/Forget chuẩn. Desktop autosave 30 giây, một job, không đổi dirty/revision/history. Danh sách recovery chỉ đọc status clone; Open snapshot dùng Action::Open và giữ trạng thái chưa saved tới explicit Save. Lỗi IO/quota hiển thị và giữ snapshot cũ. Trần 128 file/1 GiB tính cả staged debris; không xóa âm thầm. Không có recovery undo history/replay cache hoặc cam kết chống mất điện/hostile filesystem race.

Baseline mới nhất: 268 pass, 0 fail, 1 benchmark ignored; fmt/Clippy warnings-as-errors, policy 215 Rust files và parser PowerShell đạt. Log `.local/checks/304318555bbd4d95ab825db93a0a25bb/{stdout,stderr}.log`. Lượt sandbox từng bị ACL access denied; baseline được chạy ngoài sandbox, giữ nguyên DACL security checks. Schema policy và initializer test được sửa sau diagnostic thật, không bỏ check.

Test mới kiểm tra kill process thật sau checkpoint, owner mới Open và Save phục hồi đúng frame/palette/tag/ID watermark/hidden RGBA; autosave giữ revision/history và không ghi lại Version không đổi. Cancel checkpoint đã prepare trước owner poll không publish, tempfile được dọn. Corrupt/truncated/staged debris/quota và startup directory conflict giữ file cũ, báo lỗi. Unix CI bổ sung symlink case; không suy kết quả Unix từ Windows.

Golden fixtures commit ở `tests/fixtures/projects/`, generator Python framing độc lập writer Rust. IO tests đối chiếu literal metadata/pixels cho v1–v4, migrate/rewrite v4 và từ chối mọi truncation/version lạ/trailing byte. Manifest có checksum và nguồn gốc.

## Desktop crash/recovery thật

Cua-driver 0.73.7, DX12, display 125%, zoom 12×. Background text không đổi field nên xin và nhận quyền foreground, không đổi sang công cụ khác. Mở potion bằng UI, vẽ pixel (4,4) RGBA [75,195,255,255], revision 1→2; snapshot checkpoint giữ đúng một pixel thay đổi trên Highlights, raw index 1156. Dừng đột ngột riêng process thử nghiệm sau khi đọc được revision 2 trong snapshot; mở process mới, Recovery snapshots → Open snapshot khôi phục đúng hình/blue pixel, revision 2 và dấu `*`. Save ra recovered.roko bỏ `*`; Export PNG và đóng cửa sổ bình thường.

Project gốc SHA256 `8b2a405e84a46c1e971deac465ae5b1aab37bacf25d5a331c7b7c216e7b988e6` không đổi. Snapshot trước/sau restart và recovered.roko cùng SHA256 `814b26f8149b127a5a0c465aee311d8cbfdd630d71d569595a19ac05fe074626`. Decoder PNG Python dùng stdlib zlib/CRC/unfilter độc lập kiểm tra đủ 1024 pixel: chỉ (4,4) khác tham chiếu, đúng RGBA dự kiến. Đã xem PNG và ảnh cửa sổ checkerboard/integer zoom. Evidence `.local/package-smoke-m5-dev/native-recovery.json`, `recovered.{roko,png}`, `.local/verify-native-recovery.py`. Lượt crash ban đầu dùng gói dev có source_dirty=true. Đã chạy lại Recovery/Open/Save/Export trên binary release cuối SHA256 `101359c7245433b54d15243570d8ac4accc54167e878311481dd73f80efa7ebf`; project và PNG trùng byte với oracle trước đó, PNG SHA256 `c006b9232d3a2fa92ed92d5f386a30dd71fa6468170a7df756b45ef0955883af`. Evidence riêng `.local/native-m5-final/`, gồm screenshot `recovered-window.png`. Đã đóng các cửa sổ thử nghiệm; không coi gói dev là artifact CI.

## Workload release và portable

`scripts/measure-animation.ps1` chạy example verification riêng qua Request/Action/session; không đưa fixture generator vào production. Windows NT 10.0.26300, Intel Family 6 Model 126, Rust 1.100.1, release binary SHA256 `3e49bec9cd7d81fbe7a38e336f05a934b91c3923ab603c0814969f9945baed8f`, sample working set mỗi 20 ms. Mỗi case một lần, không phải percentile/FPS/desktop input latency.

| Canvas / frame / layer | Raster logic | Save | Open | Preview tất cả frame | Sheet | Sampled peak WS |
| --- | --- | --- | --- | --- | --- | --- |
| 32×32 / 8 / 2 | 64 KiB | 16,047 ms | 20,093 ms | 152,566 ms | 36,199 ms | 5,05 MiB |
| 256×256 / 32 / 4 | 32 MiB | 92,350 ms | 32,770 ms | 300,692 ms | 112,989 ms | 30,83 MiB |
| 1024×256 / 64 / 1 | 64 MiB | 171,643 ms | 62,067 ms | 1702,390 ms | 1252,826 ms | 134,56 MiB |

Preview từng frame được so toàn bộ RGBA với expected pattern; open kiểm tra frame/layer count. Raw/hash/report ở `.local/animation-workload-m5/report.json`. Logical raster, committed physical pages và sampled WS khác nhau; không coi sample là peak tuyệt đối.

Portable ZIP chứa desktop/CLI/MCP release, launcher, smoke script, README, build manifest và SHA256SUMS. Smoke local kiểm checksum toàn payload, CLI demo/project reopen/export giữ PNG byte, MCP stdio initialize protocol 2025-11-25 và discovery đúng sáu tool; evidence `.local/package-smoke-m5-dev/smoke.json`. CI có Windows release/package artifact và job `portable-smoke` riêng chỉ tải ZIP/giải nén/chạy binary, bỏ cargo/rustup khỏi PATH, không checkout hoặc build ở smoke job.

[Hosted run 48826390830](https://github.com/Khuyet-Hung/roko/actions/runs/48826390830), source SHA `39340b47b2f9ff470405a1acffb41c9e323e4593`: Windows job 150128653061, Ubuntu job 150128653720 và portable-smoke job 150134676890 đều success. Package artifact `roko-windows-x64` ID 16546616011, 9.611.101 byte, digest `sha256:3847d61b80d401289ff7e6711832c1f101a0320418080109d8f2bd21cf88214f`; smoke evidence artifact ID 16545117674. Đây là smoke runtime CLI/MCP của gói trên runner mới; desktop tương tác/GPU được kiểm riêng trên Windows local, chưa tuyên bố chạy GUI trên mọi cấu hình máy sạch. Các commit tài liệu sau SHA này không thay mã sản phẩm đã kiểm chứng.

Không suy đây là installer/signing/updater, máy người dùng mọi cấu hình, engine import, tablet hoặc optical photon timing đã đạt. Những mục đó vẫn giữ trạng thái riêng trong roadmap.
