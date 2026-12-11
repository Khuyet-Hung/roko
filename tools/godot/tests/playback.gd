extends Node2D

var animation: AnimatedSprite2D
var tagged: AnimatedSprite2D
var status: Label
var previous_frame: int = 0
var previous_time: int
var samples: Array[Dictionary] = []
var frames: SpriteFrames
var finished: bool = false

func _ready() -> void:
	frames = load("res://assets/character/sheet.rokosheet") as SpriteFrames
	texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	DisplayServer.window_set_title("Roko → Godot | SpriteFrames integration")
	var heading := Label.new()
	heading.text = "ROKO → GODOT  ·  Native SpriteFrames"
	heading.position = Vector2(64, 36)
	heading.add_theme_font_size_override("font_size", 28)
	add_child(heading)
	var description := Label.new()
	description.text = "All frames                                   Tag 5 · " + str(frames.get_meta("roko_tags")[0].name)
	description.position = Vector2(96, 112)
	description.add_theme_font_size_override("font_size", 20)
	add_child(description)
	animation = make_sprite(Vector2(240, 320), "all_frames")
	tagged = make_sprite(Vector2(720, 320), "tag_5")
	status = Label.new()
	status.position = Vector2(64, 528)
	status.add_theme_font_size_override("font_size", 18)
	add_child(status)
	previous_time = Time.get_ticks_usec()
	animation.frame_changed.connect(frame_changed)
	animation.play("all_frames")
	tagged.play("tag_5")

func make_sprite(position_value: Vector2, animation_name: String) -> AnimatedSprite2D:
	var sprite := AnimatedSprite2D.new()
	sprite.sprite_frames = frames
	sprite.animation = animation_name
	sprite.position = position_value
	sprite.scale = Vector2(16, 16)
	add_child(sprite)
	return sprite

func _draw() -> void:
	for panel in [Vector2(64, 144), Vector2(544, 144)]:
		for y in 11:
			for x in 11:
				var color := Color(0.32, 0.32, 0.32) if (x + y) % 2 else Color(0.2, 0.2, 0.2)
				draw_rect(Rect2(panel + Vector2(x, y) * 32, Vector2(32, 32)), color)

func _process(_delta: float) -> void:
	if not finished:
		status.text = "Frame %s · %.0f ms   |   Source revision %s\nTiming samples %d/12 · nearest 16× · straight alpha over checkerboard" % [str(frames.get_meta("roko_frames")[animation.frame].frame_id), frames.get_frame_duration("all_frames", animation.frame) * 1000, str(frames.get_meta("roko_source").revision), samples.size()]

func frame_changed() -> void:
	if finished:
		return
	var now := Time.get_ticks_usec()
	var expected := frames.get_frame_duration("all_frames", previous_frame) * 1000.0
	var elapsed := float(now - previous_time) / 1000.0
	samples.append({"frame": previous_frame, "expected_ms": expected, "observed_ms": elapsed})
	previous_frame = animation.frame
	previous_time = now
	if samples.size() >= 12:
		finished = true
		finish.call_deferred()

func finish() -> void:
	animation.pause()
	tagged.pause()
	animation.set_frame_and_progress(1, 0)
	tagged.set_frame_and_progress(0 if frames.get_frame_count("tag_5") == 2 else 1, 0)
	var tolerance_ms := 50.0
	var passed := true
	for sample in samples.slice(3):
		passed = passed and abs(sample.expected_ms - sample.observed_ms) <= tolerance_ms
	status.text = "Timing %s · paused on source frame 4\n12 transitions captured · nearest 16× · source revision %s" % ["PASS" if passed else "FAIL", frames.get_meta("roko_source").revision]
	await RenderingServer.frame_post_draw
	var screenshot := get_viewport().get_texture().get_image()
	screenshot.save_png("res://runtime-capture.png")
	var report := {"engine": Engine.get_version_info(), "source_revision": frames.get_meta("roko_source").revision, "samples": samples, "warmup_transitions": 3, "tolerance_ms": tolerance_ms, "timing_passed": passed, "capture": "runtime-capture.png"}
	var file := FileAccess.open("res://runtime-report.json", FileAccess.WRITE)
	file.store_string(JSON.stringify(report, "\t"))
	print("ROKO_GODOT_PLAYBACK ", JSON.stringify(report))
	if "--auto-exit" in OS.get_cmdline_user_args():
		await get_tree().create_timer(8.0).timeout
		get_tree().quit(0 if passed else 1)
