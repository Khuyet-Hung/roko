import base64
import json
import pathlib
import queue
import struct
import subprocess
import sys
import threading
import time
import zlib


def decode_png(data):
    assert data[:8] == b'\x89PNG\r\n\x1a\n'
    offset, compressed = 8, bytearray()
    while offset < len(data):
        size = struct.unpack_from('>I', data, offset)[0]
        kind = data[offset + 4:offset + 8]
        payload = data[offset + 8:offset + 8 + size]
        assert zlib.crc32(kind + payload) == struct.unpack_from('>I', data, offset + 8 + size)[0]
        if kind == b'IHDR':
            width, height, depth, color, compression, filtering, interlace = struct.unpack('>IIBBBBB', payload)
            assert (depth, color, compression, filtering, interlace) == (8, 6, 0, 0, 0)
        if kind == b'IDAT':
            compressed += payload
        offset += 12 + size
    raw, result = zlib.decompress(compressed), bytearray()
    previous, stride = bytearray(width * 4), width * 4
    for row in range(height):
        mode = raw[row * (stride + 1)]
        current = bytearray(raw[row * (stride + 1) + 1:(row + 1) * (stride + 1)])
        for i in range(stride):
            a, b, c = (current[i - 4] if i >= 4 else 0), previous[i], (previous[i - 4] if i >= 4 else 0)
            p = a + b - c
            distances = [abs(p - a), abs(p - b), abs(p - c)]
            current[i] = (current[i] + [0, a, b, (a + b) // 2, [a, b, c][distances.index(min(distances))]][mode]) & 255
        result += current
        previous = current
    return width, height, bytes(result)


class Client:
    def __init__(self, executable, root):
        self.stderr = (root / 'mcp-stderr.log').open('w', encoding='utf-8')
        self.process = subprocess.Popen([executable, '--root', str(root)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.stderr, text=True, encoding='utf-8')
        self.responses, self.transcript = queue.Queue(), []
        self.rpc_id, self.request_id = 0, 0
        threading.Thread(target=self.read, daemon=True).start()
        self.rpc('initialize', dict(protocolVersion='2025-11-25', capabilities={}, clientInfo=dict(name='godot-integration', version='1')))
        self.send(dict(jsonrpc='2.0', method='notifications/initialized'))
        assert len(self.rpc('tools/list', {})['tools']) == 6
        self.session = self.tool('roko_session', {})['session_id']

    def read(self):
        for line in self.process.stdout:
            self.responses.put(json.loads(line))

    def send(self, value):
        self.process.stdin.write(json.dumps(value, ensure_ascii=False) + '\n')
        self.process.stdin.flush()

    def rpc(self, method, params):
        self.rpc_id += 1
        self.send(dict(jsonrpc='2.0', id=self.rpc_id, method=method, params=params))
        response = self.responses.get(timeout=30)
        assert response['id'] == self.rpc_id and 'error' not in response, response
        return response['result']

    def tool(self, name, arguments):
        result = self.rpc('tools/call', dict(name=name, arguments=arguments))
        assert not result.get('isError'), result
        data = result['structuredContent']
        self.transcript.append(dict(name=name, arguments=arguments, result=data))
        return data

    def mutation(self, name, action):
        self.request_id += 1
        if name == 'roko_job':
            return self.tool(name, dict(session_id=self.session, action=dict(action, request_id=str(self.request_id))))
        return self.tool(name, dict(session_id=self.session, request_id=str(self.request_id), action=action))

    def file(self, action):
        job = self.mutation('roko_file', action)['job']
        deadline = time.monotonic() + 30
        while True:
            result = self.tool('roko_job', dict(session_id=self.session, action=dict(op='poll', job_id=job['job_id'])))
            if result['settled']:
                assert result['status'] == 'succeeded', result
                self.mutation('roko_job', dict(op='forget', job_id=job['job_id']))
                return result
            assert time.monotonic() < deadline
            time.sleep(0.02)

    def close(self, root):
        self.process.stdin.close()
        try:
            self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
            raise
        self.stderr.close()
        (root / 'mcp-transcript.json').write_text(json.dumps(self.transcript, ensure_ascii=False, indent=2), encoding='utf-8')
        assert self.process.returncode == 0


def solid(frame, layer, x, y, width, height, rgba):
    return dict(op='write_cel_pixels', frame_id=str(frame), layer_id=str(layer), rect=dict(x=x, y=y, width=width, height=height), pixels=dict(encoding='solid', rgba=rgba))


def generate(executable, root):
    root.mkdir(parents=True, exist_ok=False)
    client = Client(executable, root)
    try:
        target = client.mutation('roko_edit', dict(op='create', document_id='godot-character', width=16, height=16))['document']['version']
        commands = [dict(op='create_layer', layer_id='1', name='body'), dict(op='create_layer', layer_id='2', name='light'),
                    solid(1, 1, 2, 4, 6, 6, [255, 0, 0, 255]), solid(1, 1, 0, 0, 1, 1, [7, 8, 9, 0]), solid(1, 2, 6, 6, 3, 3, [255, 255, 255, 128]),
                    dict(op='create_frame', frame_id='4', after_frame_id='1', source_frame_id=None, duration_ms=250),
                    dict(op='create_frame', frame_id='9', after_frame_id='4', source_frame_id=None, duration_ms=50),
                    solid(4, 1, 5, 4, 6, 6, [0, 255, 0, 128]), solid(9, 1, 5, 7, 6, 6, [0, 0, 255, 255]),
                    dict(op='create_tag', tag_id='5', name='walk', start_frame_id='4', end_frame_id='9')]
        target = client.mutation('roko_edit', dict(op='batch', target=target, commands=commands))['version']
        for revision in [1, 2]:
            if revision == 2:
                target = client.mutation('roko_edit', dict(op='batch', target=target, commands=[solid(4, 1, 5, 4, 6, 6, [255, 255, 0, 128]), dict(op='set_frame_duration', frame_id='4', duration_ms=180), dict(op='update_tag', tag_id='5', name='bước', start_frame_id='1', end_frame_id='9')]))['version']
            assert target['revision'] == str(revision), target
            folder = root / f'v{revision}'
            folder.mkdir()
            client.file(dict(op='save', target=target, path=f'v{revision}/source.roko'))
            client.file(dict(op='export_spritesheet', target=target, path=f'v{revision}/character.spritesheet', columns=2))
            for frame in [1, 4, 9]:
                client.request_id += 1
                arguments = dict(session_id=client.session, request_id=str(client.request_id), target=target, frame_id=str(frame))
                job = client.tool('roko_preview', arguments)['job']
                deadline = time.monotonic() + 30
                while True:
                    result = client.rpc('tools/call', dict(name='roko_job', arguments=dict(session_id=client.session, action=dict(op='poll', job_id=job['job_id']))))
                    status = result['structuredContent']
                    if status['settled']:
                        assert status['status'] == 'succeeded', status
                        images = [item for item in result['content'] if item['type'] == 'image']
                        png = base64.b64decode(images[0]['data'])
                        width, height, rgba = decode_png(png)
                        assert (width, height) == (16, 16)
                        (folder / f'frame-{frame}.png').write_bytes(png)
                        (folder / f'frame-{frame}.rgba').write_bytes(rgba)
                        break
                    assert time.monotonic() < deadline
                    time.sleep(0.02)
                client.mutation('roko_job', dict(op='forget', job_id=job['job_id']))
    finally:
        client.close(root)


if __name__ == '__main__':
    generate(sys.argv[1], pathlib.Path(sys.argv[2]).resolve())
