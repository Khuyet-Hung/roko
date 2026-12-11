extends RefCounted

const Validation = preload("res://addons/roko_importer/validation.gd")
const Importer = preload("res://addons/roko_importer/importer.gd")
const Frames = preload("res://addons/roko_importer/frames.gd")
var failures: Array[String] = []

func check(condition: bool, message: String) -> void:
	if not condition:
		failures.append(message)
		push_error(message)

func run(revision: int) -> Dictionary:
	var frames := load("res://assets/character/sheet.rokosheet") as SpriteFrames
	check(frames != null, "Actual Godot imported resource must be SpriteFrames")
	if frames == null:
		return {"failures": failures, "verified_pixels": 0}
	var data: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://assets/character/sheet.rokosheet"))
	check(Validation.validate(data).is_empty(), "Export metadata validates")
	check(frames.get_animation_names() == PackedStringArray(["all_frames", "tag_5"]), "Animation names retain stable tag ID")
	check(frames.get_meta("roko_source").revision == str(revision), "Updated source revision")
	check(frames.get_meta("roko_tags")[0].name == ("walk" if revision == 1 else "bước"), "Tag display name updates")
	check(frames.get_meta("roko_frames").map(func(frame): return frame.frame_id) == ["1", "4", "9"], "Sparse IDs preserve timeline order")
	var durations: Array = [100, 250 if revision == 1 else 180, 50]
	var frame_ids: Array = [1, 4, 9]
	check(frames.get_frame_count("all_frames") == 3, "Three full timeline frames")
	check(frames.get_frame_count("tag_5") == (2 if revision == 1 else 3), "Inclusive tag range updates")
	check(is_equal_approx(frames.get_animation_speed("all_frames"), 1000.0), "Duration uses one millisecond base")
	check(frames.get_animation_loop_mode("all_frames") == SpriteFrames.LOOP_LINEAR, "Loop defaults true")
	var verified_pixels := 0
	for index in 3:
		check(is_equal_approx(frames.get_frame_duration("all_frames", index), float(durations[index])), "Exact per-frame milliseconds")
		var texture := frames.get_frame_texture("all_frames", index) as AtlasTexture
		check(texture != null, "Frame uses native AtlasTexture")
		if texture == null:
			continue
		check(texture.region == Rect2(index % 2 * 16, int(index / 2) * 16, 16, 16), "Exact row-major atlas rectangle")
		var image := texture.get_image()
		check(image != null, "Native imported texture retains image")
		if image == null:
			continue
		image.convert(Image.FORMAT_RGBA8)
		var expected := FileAccess.get_file_as_bytes("res://expected/frame-%d.rgba" % frame_ids[index])
		check(image.get_data() == expected, "Every texture RGBA byte equals independently decoded Roko preview")
		verified_pixels += image.get_width() * image.get_height()
	var tag_offset := 1 if revision == 1 else 0
	for index in frames.get_frame_count("tag_5"):
		check(frames.get_frame_texture("tag_5", index).region == frames.get_frame_texture("all_frames", index + tag_offset).region, "Tag frame order")
	check_failure_paths(data)
	check_duration_boundaries(data)
	var report := {"engine": Engine.get_version_info(), "revision": revision, "verified_pixels": verified_pixels, "failures": failures, "animations": frames.get_animation_names()}
	var output := FileAccess.open("res://verification-%d.json" % revision, FileAccess.WRITE)
	output.store_string(JSON.stringify(report, "\t"))
	return report

func check_duration_boundaries(data: Dictionary) -> void:
	var bounded := data.duplicate(true)
	bounded.frames[0].duration_ms = 1
	bounded.frames[1].duration_ms = 60000
	check(Validation.validate(bounded).is_empty(), "Roko duration endpoints validate")
	var image := Image.load_from_file("res://assets/character/sheet.png")
	var resource := Frames.build(bounded, image, false)
	check(resource.get_animation_speed("all_frames") == 1000.0, "One millisecond timebase")
	check(resource.get_frame_duration("all_frames", 0) == 1.0, "Minimum 1 ms does not clamp to 10 ms")
	check(resource.get_frame_duration("all_frames", 1) == 60000.0, "Maximum 60000 ms stays exact")
	check(resource.get_animation_loop_mode("all_frames") == SpriteFrames.LOOP_NONE, "One-shot import option")
	var path := "res://.godot/roko-negative/boundaries.res"
	check(ResourceSaver.save(resource, path) == OK, "Serialize boundary resource")
	var restored := ResourceLoader.load(path, "SpriteFrames", ResourceLoader.CACHE_MODE_IGNORE) as SpriteFrames
	check(restored != null and restored.get_frame_duration("all_frames", 0) / restored.get_animation_speed("all_frames") == 0.001, "Serialized minimum duration is one millisecond")
	check(restored != null and restored.get_frame_duration("all_frames", 1) / restored.get_animation_speed("all_frames") == 60.0, "Serialized maximum duration is sixty seconds")

func check_failure_paths(data: Dictionary) -> void:
	var invalid: Array[Dictionary] = []
	var changed := data.duplicate(true)
	changed.version = 2
	invalid.append(changed)
	changed = data.duplicate(true)
	changed.image = "../escape.png"
	invalid.append(changed)
	changed = data.duplicate(true)
	changed.frames[1].frame_id = changed.frames[0].frame_id
	invalid.append(changed)
	changed = data.duplicate(true)
	changed.frames[1].duration_ms = 0
	invalid.append(changed)
	changed = data.duplicate(true)
	changed.frames[0].rect.x = 0.5
	invalid.append(changed)
	changed = data.duplicate(true)
	changed.tags[0].to = 50
	invalid.append(changed)
	changed = data.duplicate(true)
	changed.layout.width = 8193
	invalid.append(changed)
	changed = data.duplicate(true)
	changed.source.revision = "18446744073709551616"
	invalid.append(changed)
	changed = data.duplicate(true)
	changed.tags[0].start_frame_id = "999"
	invalid.append(changed)
	changed = data.duplicate(true)
	changed.frames[0].duration_ms = "100"
	invalid.append(changed)
	for value in invalid:
		check(not Validation.validate(value).is_empty(), "Malformed metadata rejected")
	check(Validation.decimal("18446744073709551615"), "Maximum u64 ID stays an exact string")
	check(not Validation.decimal("01") and not Validation.decimal("-1") and not Validation.decimal(1), "Noncanonical decimal IDs rejected")
	DirAccess.make_dir_recursive_absolute("res://.godot/roko-negative")
	var importer := Importer.new()
	var base := "res://.godot/roko-negative/preserve"
	var sentinel := FileAccess.open(base + ".res", FileAccess.WRITE)
	sentinel.store_string("previous resource")
	sentinel.close()
	for value in invalid:
		var file := FileAccess.open("res://.godot/roko-negative/source.rokosheet", FileAccess.WRITE)
		file.store_string(JSON.stringify(value))
		file.close()
		check(importer._import("res://.godot/roko-negative/source.rokosheet", base, {}, [], []) == ERR_FILE_CORRUPT, "Importer returns failure before publication")
		check(FileAccess.get_file_as_string(base + ".res") == "previous resource", "Validation failure preserves existing resource bytes")
	var file := FileAccess.open("res://.godot/roko-negative/source.rokosheet", FileAccess.WRITE)
	file.store_string(JSON.stringify(data))
	file.close()
	file = FileAccess.open("res://.godot/roko-negative/sheet.png", FileAccess.WRITE)
	file.store_string("corrupt PNG")
	file.close()
	check(importer._import("res://.godot/roko-negative/source.rokosheet", base, {}, [], []) == ERR_FILE_CORRUPT, "Corrupt PNG rejected")
	check(FileAccess.get_file_as_string(base + ".res") == "previous resource", "Corrupt PNG preserves previous resource")
