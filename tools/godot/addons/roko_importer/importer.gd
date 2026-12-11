@tool
extends EditorImportPlugin

const Validation = preload("validation.gd")
const Frames = preload("frames.gd")

func _get_importer_name() -> String:
	return "roko.spriteframes"

func _get_format_version() -> int:
	return 1

func _get_visible_name() -> String:
	return "Roko SpriteFrames"

func _get_recognized_extensions() -> PackedStringArray:
	return PackedStringArray(["rokosheet"])

func _get_save_extension() -> String:
	return "res"

func _get_resource_type() -> String:
	return "SpriteFrames"

func _get_preset_count() -> int:
	return 1

func _get_preset_name(_index: int) -> String:
	return "Pixel animation"

func _get_import_options(_path: String, _preset: int) -> Array[Dictionary]:
	return [{"name": "animation/loop", "default_value": true}]

func _import(source_file: String, save_path: String, options: Dictionary, _platform_variants: Array[String], _gen_files: Array[String]) -> Error:
	var file := FileAccess.open(source_file, FileAccess.READ)
	if file == null:
		return FileAccess.get_open_error()
	if file.get_length() > Validation.MAX_METADATA_BYTES:
		return reject("Metadata exceeds 64 KiB")
	var parser := JSON.new()
	if parser.parse(file.get_as_text()) != OK:
		return reject("Malformed metadata JSON")
	var error: String = Validation.validate(parser.data)
	if not error.is_empty():
		return reject(error)
	var data: Dictionary = parser.data
	var image_path: String = source_file.get_base_dir().path_join("sheet.png")
	var png := FileAccess.open(image_path, FileAccess.READ)
	if png == null:
		return FileAccess.get_open_error()
	if png.get_length() < 33 or png.get_length() > 134217728:
		return reject("Invalid PNG byte budget")
	var header := png.get_buffer(33)
	if header.slice(0, 8) != PackedByteArray([137, 80, 78, 71, 13, 10, 26, 10]) or header.slice(12, 16).get_string_from_ascii() != "IHDR":
		return reject("Invalid PNG header")
	var width: int = 0
	var height: int = 0
	for offset in range(16, 20):
		width = (width << 8) | header[offset]
		height = (height << 8) | header[offset + 4]
	if width != int(data.layout.width) or height != int(data.layout.height) or header[24] != 8 or header[25] != 6:
		return reject("PNG dimensions/format disagree with metadata")
	png.seek(0)
	var image := Image.new()
	if image.load_png_from_buffer(png.get_buffer(png.get_length())) != OK:
		return reject("Corrupt PNG")
	if image.get_format() != Image.FORMAT_RGBA8 or image.has_mipmaps():
		return reject("PNG must decode to RGBA8 without mipmaps")
	var frames: SpriteFrames = Frames.build(data, image, bool(options.get("animation/loop", true)))
	return ResourceSaver.save(frames, save_path + ".res")

func reject(message: String) -> Error:
	push_error("Roko import: " + message)
	return ERR_FILE_CORRUPT
