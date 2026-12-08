# roko-check

Trạng thái: active, công cụ developer. Đọc config/architecture.json và Cargo metadata để kiểm tra package location/lifecycle và dependency. Rust lexer phát hiện comment kể cả doc/block mà không nhầm với string literal. Quét source trong apps/crates/tools; giới hạn số dòng theo policy. Không liên kết checker hoặc lexer vào sản phẩm.
