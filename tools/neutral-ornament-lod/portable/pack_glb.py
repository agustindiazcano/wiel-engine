"""Portable core glTF packer for a local, single-buffer mesh + JPEG/PNG images.

No image transcoding, quantization, renderer or game runtime changes.
"""
from __future__ import annotations
import argparse, copy, hashlib, json, struct
from pathlib import Path


def align4(buf: bytearray, value: int = 0) -> None:
    buf.extend(bytes([value]) * (-len(buf) % 4))


def pack(input_path: Path, output_path: Path, asset_root: Path | None = None) -> dict:
    input_path = input_path.resolve()
    asset_root = (asset_root or input_path.parent).resolve()
    if not input_path.is_relative_to(asset_root):
        raise ValueError('input outside asset root')
    source = json.loads(input_path.read_text())
    document = copy.deepcopy(source)
    buffers = document.get('buffers', [])
    if len(buffers) != 1 or 'uri' not in buffers[0] or document.get('extensionsUsed'):
        raise ValueError('expected unextended, single external binary buffer')
    def local(uri: str) -> bytes:
        if not isinstance(uri, str) or '://' in uri or uri.startswith(('/', 'data:')) or '\\' in uri:
            raise ValueError('only relative local files supported')
        path = (input_path.parent / uri).resolve()
        if not path.is_relative_to(asset_root):
            raise ValueError('resource outside asset root')
        return path.read_bytes()
    payload = local(buffers[0]['uri'])
    if len(payload) != buffers[0]['byteLength']:
        raise ValueError('incorrect buffer length')
    blob = bytearray(payload)
    views = document.setdefault('bufferViews', [])
    for view in views:
        start, count = view.get('byteOffset', 0), view['byteLength']
        if view.get('buffer', 0) != 0 or start < 0 or count < 0 or start+count > len(payload):
            raise ValueError('buffer view out of bounds')
    images = []
    for image in document.get('images', []):
        if 'uri' not in image or 'bufferView' in image:
            raise ValueError('expected external image')
        raw = local(image.pop('uri'))
        mime = image.get('mimeType')
        if mime == 'image/jpeg' and not raw.startswith(b'\xff\xd8'):
            raise ValueError('bad JPEG')
        if mime == 'image/png' and not raw.startswith(b'\x89PNG\r\n\x1a\n'):
            raise ValueError('bad PNG')
        if mime not in ('image/jpeg','image/png'):
            raise ValueError('unsupported MIME')
        align4(blob)
        image['bufferView'] = len(views)
        views.append({'buffer': 0,'byteOffset':len(blob),'byteLength':len(raw)})
        blob.extend(raw)
        images.append({'name':image.get('name'), 'sha256':hashlib.sha256(raw).hexdigest(),'bytes':len(raw)})
    document['buffers'] = [{'byteLength':len(blob)}]
    align4(blob)
    txt = bytearray(json.dumps(document, separators=(',', ':'), ensure_ascii=True).encode('utf8'))
    align4(txt, 0x20)
    out = struct.pack('<4sII',b'glTF',2,12+8+len(txt)+8+len(blob)) + struct.pack('<I4s',len(txt),b'JSON')+txt+struct.pack('<I4s',len(blob),b'BIN\x00')+blob
    output_path.write_bytes(out)
    # Independent round-trip syntax and exact source bytes (no lossy transform).
    magic,ver,length = struct.unpack_from('<4sII',out)
    assert (magic,ver,length)==(b'glTF',2,len(out))
    jl,kind=struct.unpack_from('<I4s',out,12); assert kind==b'JSON'
    parsed=json.loads(out[20:20+jl]); bl,kind=struct.unpack_from('<I4s',out,20+jl); assert kind==b'BIN\0'
    data=out[28+jl:]; assert len(data)==bl and data[:len(payload)]==payload
    for im,expected in zip(parsed['images'],images, strict=True):
        view=parsed['bufferViews'][im['bufferView']]; offset=view['byteOffset']; raw=data[offset:offset+view['byteLength']]
        assert hashlib.sha256(raw).hexdigest()==expected['sha256']
    for name in ('asset','scene','scenes','nodes','materials','meshes','textures','accessors','samplers'):
        assert parsed.get(name)==source.get(name)
    return {'glb_bytes':len(out),'mesh_buffer_bytes':len(payload),'images':images,'file_sha256':hashlib.sha256(out).hexdigest(),'exact_roundtrip':True}

if __name__=='__main__':
    ap=argparse.ArgumentParser(); ap.add_argument('source',type=Path);ap.add_argument('output',type=Path);ap.add_argument('--asset-root',type=Path);a=ap.parse_args();print(json.dumps(pack(a.source,a.output,a.asset_root),indent=2))
