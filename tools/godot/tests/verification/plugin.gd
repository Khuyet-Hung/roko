@tool
extends EditorPlugin

const Verify = preload("res://verify.gd")

func _enter_tree() -> void:
	for argument in OS.get_cmdline_user_args():
		if argument.begins_with("--verify="):
			run.call_deferred(int(argument.trim_prefix("--verify=")))

func run(revision: int) -> void:
	await get_tree().create_timer(0.5).timeout
	while EditorInterface.get_resource_filesystem().is_scanning():
		await get_tree().process_frame
	EditorInterface.get_resource_filesystem().reimport_files(PackedStringArray(["res://assets/character/sheet.rokosheet"]))
	await get_tree().process_frame
	var suite := Verify.new()
	var report: Dictionary = suite.run(revision)
	print("ROKO_GODOT_VERIFICATION ", JSON.stringify(report))
	get_tree().quit(0 if report.failures.is_empty() else 1)
