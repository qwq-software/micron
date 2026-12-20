"""Create a reproducible source distribution without local state or build outputs."""
from hashlib import sha256
import os
from pathlib import Path
import re
import tempfile
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]
NAME = 'micron'
TOP = {'Cargo.toml', 'Cargo.lock', 'README.md', 'index.html', 'NOTICE.txt', '.gitignore', '.gitattributes'}
FOLDERS = {'apps', 'crates', 'scripts', 'tests', 'tools', 'docs'}
FOLDERS.add('.github')
SITE = {'assets/site/main.css', 'assets/site/main.js', 'assets/readme/micron.png', 'assets/readme/editor.png'}
EXCLUDE = {'.git', '.nsh', 'target', 'node_modules', '__pycache__', 'dist', 'build-output'}
SUFFIXES = {
    '.rs', '.rc', '.m', '.swift', '.ts', '.tsx', '.py', '.sh', '.mjs', '.js',
    '.md', '.toml', '.tsv', '.svg', '.ico', '.icns', '.ttf', '.png', '.yml', '.Dockerfile',
}
DATA = {
    'apps/desktop/app.json', 'apps/desktop/nsh.json', 'apps/desktop/tests/fixtures/clip.mp4',
    'crates/micron-fig/src/empty.fig', 'tests/ui/catalog.json', 'tests/ui/nsh.json',
    'tests/ui/tsconfig.json', 'tools/fig/package.json', 'tools/fig/package-lock.json',
}


VENDOR_FILES = {
    'vendor/nsh-platform-linux/Cargo.toml', 'vendor/nsh-platform-linux/LICENSE-APACHE',
    'vendor/nsh-platform-linux/README.md',
    'vendor/nsh-platform-macos/Cargo.toml', 'vendor/nsh-platform-macos/LICENSE-APACHE',
    'vendor/nsh-platform-macos/README.md', 'vendor/nsh-platform-macos/src/lib.rs',
    'vendor/svg2pdf/Cargo.toml', 'vendor/svg2pdf/LICENSE-APACHE',
    'vendor/svg2pdf/LICENSE-MIT', 'vendor/svg2pdf/NOTICE',
    'vendor/svg2pdf/src/icc/sGrey-v4.icc', 'vendor/svg2pdf/src/icc/sRGB-v4.icc',
    'vendor/svg2pdf/src/lib.rs',
}


def sources():
    required = TOP | DATA | VENDOR_FILES | SITE
    for name in required:
        if not (ROOT / name).is_file() or (ROOT / name).is_symlink():
            raise FileNotFoundError(name)
    for name in sorted(SITE):
        yield name, ROOT / name
    for name in sorted(VENDOR_FILES | {
            path.relative_to(ROOT).as_posix()
            for crate in ('svg2pdf', 'nsh-platform-macos', 'nsh-platform-linux')
            for path in (ROOT / 'vendor' / crate / 'src').rglob('*') if path.suffix in {'.rs', '.py'} and not path.is_symlink()}):
        yield name, ROOT / name
    for directory, children, files in os.walk(ROOT):
        folder = Path(directory)
        children[:] = [n for n in children if n not in EXCLUDE and
                       (n in FOLDERS if folder == ROOT else not n.startswith('.'))]
        for name in files:
            path = folder / name
            key = path.relative_to(ROOT).as_posix()
            if path.is_symlink():
                continue
            if key not in required and (
                    folder == ROOT or name.startswith('.') or path.suffix not in SUFFIXES):
                continue
            yield key, path


def package():
    version = re.search(r'^version = "([0-9.]+)"$', (ROOT / 'Cargo.toml').read_text(), re.M)[1]
    prefix = f'{NAME}-{version}'
    output = ROOT / 'target' / f'{prefix}-source.zip'
    output.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as temp:
        staged = Path(temp) / output.name
        with ZipFile(staged, 'w') as archive:
            for key, path in sorted(sources()):
                data = path.read_bytes()
                if re.search(rb'-----BEGIN [A-Z ]*PRIVATE KEY-----', data):
                    raise ValueError(f'Private key found in {key}')
                entry = ZipInfo(f'{prefix}/{key}')
                entry.create_system = 3
                entry.external_attr = (0o100755 if path.suffix == '.sh' else 0o100644) << 16
                archive.writestr(entry, data, compress_type=ZIP_DEFLATED)
        with ZipFile(staged) as archive:
            failed = archive.testzip()
            if failed:
                raise ValueError(f'Invalid ZIP member {failed}')
        staged.replace(output)
    print(sha256(output.read_bytes()).hexdigest(), output.name)


if __name__ == '__main__':
    package()
