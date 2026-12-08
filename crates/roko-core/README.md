# roko-core

Trạng thái: active. Sở hữu model document/layer/region, command validation, revision và delta history. Public API được re-export từ lib.rs; state không mutable từ ngoài crate. Chỉ phụ thuộc thiserror. Hợp đồng byte, ID và history nằm ở docs/architecture.md; test trong tests/document.rs.
