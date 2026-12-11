import argparse
import json
import os
import pathlib
import shutil
import subprocess
import sys

import mcp_fixture


def execute(command, log, environment, marker=None):
    result = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding='utf-8', errors='replace', env=environment, timeout=180)
    log.write_text(result.stdout, encoding='utf-8')
    if result.returncode or (marker and marker not in result.stdout) or 'SCRIPT ERROR:' in result.stdout:
        raise RuntimeError(f'Command failed ({result.returncode}); inspect {log}\n{result.stdout[-2500:]}')
    return result.stdout


def run(arguments):
    repository = pathlib.Path(__file__).resolve().parents[3]
    root = pathlib.Path(arguments.output).resolve()
    root.mkdir(parents=True, exist_ok=False)
    environment = os.environ.copy()
    environment['DOTNET_CLI_HOME'] = str(root / 'dotnet-home')
    environment['DOTNET_SKIP_FIRST_TIME_EXPERIENCE'] = '1'
    environment['DOTNET_CLI_TELEMETRY_OPTOUT'] = '1'
    environment['APPDATA'] = str(root / 'appdata')
    environment['LOCALAPPDATA'] = str(root / 'localappdata')
    if arguments.dotnet:
        environment['DOTNET_ROOT'] = str(pathlib.Path(arguments.dotnet).resolve())
        environment['PATH'] = environment['DOTNET_ROOT'] + os.pathsep + environment['PATH']
    godot = str(pathlib.Path(arguments.godot).resolve())
    version = execute([godot, '--version'], root / 'engine-version.log', environment).strip()
    if not version.startswith('4.7.2.'):
        raise RuntimeError(f'Use the pinned Godot 4.7.2 verification runtime: {version}')
    mcp_fixture.generate(str(pathlib.Path(arguments.server).resolve()), root / 'source')
    project = root / 'project'
    project.mkdir()
    shutil.copytree(repository / 'tools/godot/addons', project / 'addons')
    shutil.copytree(repository / 'tools/godot/tests/verification', project / 'addons/roko_verification')
    for source in (repository / 'tools/godot/tests').iterdir():
        if source.suffix in ['.gd', '.tscn', '.godot']:
            shutil.copy2(source, project / source.name)
    asset = project / 'assets/character'
    asset.mkdir(parents=True)
    expected = project / 'expected'
    expected.mkdir()
    reports = []
    for revision in [1, 2]:
        source = root / 'source' / f'v{revision}'
        shutil.copy2(source / 'character.spritesheet/sheet.png', asset / 'sheet.png')
        shutil.copy2(source / 'character.spritesheet/sheet.json', asset / 'sheet.rokosheet')
        for image in source.glob('*.rgba'):
            shutil.copy2(image, expected / image.name)
        command = [godot, '--headless', '--editor', '--path', str(project), '--import', '--quit']
        execute(command, root / f'import-{revision}.log', environment)
        command = [godot, '--headless', '--editor', '--path', str(project), '--', f'--verify={revision}']
        execute(command, root / f'verify-{revision}.log', environment, 'ROKO_GODOT_VERIFICATION')
        report = json.loads((project / f'verification-{revision}.json').read_text(encoding='utf-8'))
        if report['failures'] or report['verified_pixels'] != 768:
            raise RuntimeError(f'Godot assertions failed: {report}')
        reports.append(report)
    result = dict(engine=version, reports=reports, resource_path='res://assets/character/sheet.rokosheet', mcp_transport='subprocess stdio 2025-11-25', project=str(project))
    (root / 'report.json').write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding='utf-8')
    print(f'PASS: Roko MCP to Godot import/reimport; 1536 texture pixels, timing/tag/schema failures verified; {root}/report.json')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--godot', required=True)
    parser.add_argument('--dotnet')
    parser.add_argument('--server', required=True)
    parser.add_argument('--output', required=True)
    run(parser.parse_args())
