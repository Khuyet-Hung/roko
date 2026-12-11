import json
import pathlib
import sys

from mcp_fixture import decode_png


def verify(project):
    report = json.loads((project / 'runtime-report.json').read_text(encoding='utf-8'))
    assert report['timing_passed'], report
    width, height, pixels = decode_png((project / 'runtime-capture.png').read_bytes())
    assert (width, height) == (960, 640)
    source = (project / 'expected/frame-4.rgba').read_bytes()
    maximum, checked = 0, 0
    for origin_x, panel_x in [(112, 64), (592, 544)]:
        for y in range(256):
            for x in range(256):
                source_offset = ((y // 16) * 16 + x // 16) * 4
                rgba = source[source_offset:source_offset + 4]
                actual_x, actual_y = origin_x + x, 192 + y
                gray = 82 if (((actual_x - panel_x) // 32) + ((actual_y - 144) // 32)) % 2 else 51
                expected = [(value * rgba[3] + gray * (255 - rgba[3]) + 127) // 255 for value in rgba[:3]] + [255]
                offset = (actual_y * width + actual_x) * 4
                error = max(abs(a - b) for a, b in zip(pixels[offset:offset + 4], expected))
                maximum = max(maximum, error)
                assert error <= 1, (actual_x, actual_y, list(pixels[offset:offset + 4]), expected)
                checked += 1
    result = dict(compared_pixels=checked, max_channel_error=maximum, tolerance=1, nearest_zoom=16, source_revision=report['source_revision'], transitions=len(report['samples']), timing_tolerance_ms=report['tolerance_ms'])
    (project / 'render-verification.json').write_text(json.dumps(result, indent=2), encoding='utf-8')
    print('PASS: actual Godot render, alpha checkerboard and nearest zoom: ' + json.dumps(result))


if __name__ == '__main__':
    verify(pathlib.Path(sys.argv[1]))
