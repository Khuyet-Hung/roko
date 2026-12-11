@tool
extends RefCounted

const MAX_METADATA_BYTES = 65536
const MAX_SHEET_BYTES = 67108864
const MAX_DIMENSION = 8192

static func integer(value: Variant, minimum: int, maximum: int) -> bool:
	return (typeof(value) == TYPE_INT or typeof(value) == TYPE_FLOAT) and is_finite(float(value)) and float(value) == floor(float(value)) and value >= minimum and value <= maximum

static func decimal(value: Variant, allow_zero: bool = false) -> bool:
	if not value is String or value.is_empty() or value.length() > 20:
		return false
	if value == "0":
		return allow_zero
	if value.begins_with("0") or (value.length() == 20 and value > "18446744073709551615"):
		return false
	for character in value:
		if character < "0" or character > "9":
			return false
	return true

static func keys(value: Variant, expected: Array) -> bool:
	if not value is Dictionary or value.size() != expected.size():
		return false
	for key in expected:
		if not value.has(key):
			return false
	return true

static func label(value: Variant) -> bool:
	if not value is String or value.is_empty() or value.to_utf8_buffer().size() > 128:
		return false
	for index in value.length():
		var code: int = value.unicode_at(index)
		if code < 32 or (code >= 127 and code <= 159):
			return false
	return true

static func validate(data: Variant) -> String:
	if not keys(data, ["schema", "version", "image", "pixel_format", "origin", "layout", "source", "frames", "tags"]):
		return "Invalid metadata fields"
	if data.schema != "roko.spritesheet" or not integer(data.version, 1, 1):
		return "Unsupported Roko spritesheet schema/version"
	if data.image != "sheet.png" or data.origin != "top_left" or data.pixel_format != "rgba8_srgb_straight_alpha":
		return "Unsupported image path, origin or pixel format"
	if not keys(data.source, ["document_id", "revision"]) or not label(data.source.document_id) or not decimal(data.source.revision, true):
		return "Invalid source identity"
	if not data.frames is Array or data.frames.is_empty() or data.frames.size() > 64 or not data.tags is Array or data.tags.size() > 64:
		return "Frame/tag limit exceeded"
	var layout: Variant = data.layout
	if not keys(layout, ["width", "height", "columns", "rows", "cell_width", "cell_height"]):
		return "Invalid layout fields"
	for key in ["width", "height", "columns", "rows", "cell_width", "cell_height"]:
		if not integer(layout[key], 1, MAX_DIMENSION):
			return "Invalid layout dimensions"
	if layout.cell_width > 1024 or layout.cell_height > 1024 or layout.columns > data.frames.size():
		return "Invalid cell/grid dimensions"
	if layout.width != layout.columns * layout.cell_width or layout.height != layout.rows * layout.cell_height or layout.rows != ceili(float(data.frames.size()) / layout.columns) or layout.width * layout.height * 4 > MAX_SHEET_BYTES:
		return "Layout/grid/byte budget mismatch"
	var ids: Dictionary = {}
	for index in data.frames.size():
		var frame: Variant = data.frames[index]
		if not keys(frame, ["index", "frame_id", "rect", "duration_ms"]) or not integer(frame.index, index, index) or not decimal(frame.frame_id) or ids.has(frame.frame_id) or not integer(frame.duration_ms, 1, 60000):
			return "Invalid frame index/ID/duration"
		ids[frame.frame_id] = true
		var rect: Variant = frame.rect
		if not keys(rect, ["x", "y", "width", "height"]):
			return "Invalid frame rectangle"
		var expected: Array = [index % int(layout.columns) * int(layout.cell_width), int(index / int(layout.columns)) * int(layout.cell_height), int(layout.cell_width), int(layout.cell_height)]
		var fields: Array = ["x", "y", "width", "height"]
		for position in fields.size():
			if not integer(rect[fields[position]], expected[position], expected[position]):
				return "Frame rectangle does not match full-canvas grid"
	var tag_ids: Dictionary = {}
	var names: Dictionary = {}
	for tag in data.tags:
		if not keys(tag, ["tag_id", "name", "start_frame_id", "end_frame_id", "from", "to"]) or not decimal(tag.tag_id) or tag_ids.has(tag.tag_id) or not label(tag.name) or names.has(tag.name):
			return "Invalid tag identity/name"
		if not integer(tag.from, 0, data.frames.size() - 1) or not integer(tag.to, int(tag.from), data.frames.size() - 1):
			return "Invalid tag range"
		if tag.start_frame_id != data.frames[int(tag.from)].frame_id or tag.end_frame_id != data.frames[int(tag.to)].frame_id:
			return "Tag endpoints do not match frame IDs"
		tag_ids[tag.tag_id] = true
		names[tag.name] = true
	return ""
