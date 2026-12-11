@tool
extends RefCounted

static func build(data: Dictionary, image: Image, loop: bool) -> SpriteFrames:
	var texture := ImageTexture.create_from_image(image)
	var atlas_frames: Array[AtlasTexture] = []
	for frame in data.frames:
		var atlas := AtlasTexture.new()
		atlas.atlas = texture
		atlas.region = Rect2(frame.rect.x, frame.rect.y, frame.rect.width, frame.rect.height)
		atlas.filter_clip = true
		atlas_frames.append(atlas)
	var result := SpriteFrames.new()
	result.remove_animation("default")
	add_animation(result, "all_frames", 0, data.frames.size() - 1, data.frames, atlas_frames, loop)
	for tag in data.tags:
		add_animation(result, "tag_" + tag.tag_id, int(tag.from), int(tag.to), data.frames, atlas_frames, loop)
	result.set_meta("roko_source", data.source.duplicate(true))
	result.set_meta("roko_frames", data.frames.duplicate(true))
	result.set_meta("roko_tags", data.tags.duplicate(true))
	return result

static func add_animation(result: SpriteFrames, name: StringName, first: int, last: int, frames: Array, textures: Array[AtlasTexture], loop: bool) -> void:
	result.add_animation(name)
	result.set_animation_speed(name, 1.0)
	result.set_animation_loop_mode(name, SpriteFrames.LOOP_LINEAR if loop else SpriteFrames.LOOP_NONE)
	for index in range(first, last + 1):
		result.add_frame(name, textures[index], float(frames[index].duration_ms) / 1000.0)
