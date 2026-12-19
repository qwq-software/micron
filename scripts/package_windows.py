"""Ship the native Windows executable directly. Notices are a separate release link."""
import hashlib
import json
import shutil
from pathlib import Path


def notices(root):
    return (root / 'NOTICE.txt').read_bytes()


def validate(data):
    offset = int.from_bytes(data[60:64], 'little')
    if data[:2] != b'MZ' or data[offset:offset+6] != b'PE\0\0\x64\x86':
        raise ValueError('Expected a Windows x64 PE image')


if __name__ == '__main__':
    root = Path(__file__).resolve().parents[1]
    version = json.loads((root / 'apps/desktop/nsh.json').read_text())['version']
    output = root / f'target/Micron-{version}-Windows-x64.exe'
    source = root / 'target/release/micron.exe'
    validate(source.read_bytes())
    shutil.copyfile(source, output)
    print(output.name, output.stat().st_size, hashlib.sha256(output.read_bytes()).hexdigest())
