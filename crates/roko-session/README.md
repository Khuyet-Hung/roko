# roko-session

Trạng thái: planned, kích hoạt tại M2a. Sở hữu document đang mở, lifecycle, dispatch command, request deduplication, revision, jobs và preview/export orchestration qua core/render/io. Cung cấp hợp đồng chung cho CLI/UI/MCP; adapter không được giữ owner cạnh tranh. Nghiệm thu cả stale write, retry, cancel và lỗi IO.
