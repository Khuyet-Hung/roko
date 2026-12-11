import hashlib
import json
import pathlib
import struct

destination = pathlib.Path(__file__).resolve().parents[1] / 'tests' / 'fixtures' / 'projects'
destination.mkdir(parents=True, exist_ok=True)
manifest = {}
for version in range(1, 5):
    metadata = dict(document_id='golden', width=2, height=1, revision=7,
                    last_layer_id=5, layers=[dict(id=3, name='nét')])
    raster = bytes([1, 2, 3, 0, 255, 0, 0, 255])
    if version >= 2:
        metadata['palette'] = [[7, 8, 9, 0], [255, 0, 0, 255], [0, 255, 0, 128]]
    if version >= 3:
        metadata['animation'] = dict(last_frame_id=12, frames=[dict(id=4, duration_ms=75), dict(id=9, duration_ms=130)])
        raster += bytes([0, 255, 0, 128, 7, 8, 9, 0])
    if version >= 4:
        metadata['tags'] = dict(last_tag_id=8, tags=[dict(id=6, name='đi', start_frame=4, end_frame=9)])
    encoded = json.dumps(metadata, ensure_ascii=False, separators=(',', ':')).encode()
    data = b'ROKO2D\r\n' + struct.pack('<II', version, len(encoded)) + encoded + raster
    name = f'v{version}.roko'
    (destination / name).write_bytes(data)
    manifest[name] = dict(sha256=hashlib.sha256(data).hexdigest(), bytes=len(data), metadata=metadata, raster_hex=raster.hex())
(destination / 'manifest.json').write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
