"""Build a fully offline demo; no bundler, HTTP server or CDN is needed."""
import argparse
import base64
import json
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
TARGET = HERE.parents[1] / 'target'
BINDINGS = TARGET / 'desktop-bindings'
WEB = TARGET / 'web'


def compile_bridge():
    engine = HERE / 'engine'
    manifest = str(engine / 'Cargo.toml')
    metadata = json.loads(subprocess.check_output([
        'cargo', 'metadata', '--no-deps', '--locked', '--format-version=1', '--manifest-path', manifest
    ], cwd=engine))
    lib = next(t for t in metadata['packages'][0]['targets'] if 'cdylib' in t['crate_types'])
    subprocess.run(['cargo', 'build', '--locked', '--target', 'wasm32-unknown-unknown',
                    '--release', '--manifest-path', manifest], cwd=engine, check=True)
    module = Path(metadata['target_directory']) / 'wasm32-unknown-unknown' / 'release' / (lib['name'].replace('-', '_') + '.wasm')
    subprocess.run(['wasm-bindgen', '--target', 'no-modules', '--out-dir', str(BINDINGS),
                    '--out-name', 'desk', str(module)], cwd=engine, check=True)
    subprocess.run(['wasm-bindgen', '--target', 'web', '--out-dir', str(WEB),
                    '--out-name', 'engine', str(module)], cwd=engine, check=True)
    for name in ('index.js', 'index.d.ts', 'package.json', 'README.md'):
        shutil.copyfile(HERE.parents[1] / 'web' / name, WEB / name)
    for name in ('LICENSE-MIT', 'LICENSE-APACHE'):
        shutil.copyfile(HERE.parents[1] / name, WEB / name)


def b64(path):
    return base64.b64encode(path.read_bytes()).decode('ascii')


def bundle():
    assets = {}
    for path in sorted((HERE / 'assets').iterdir()):
        if path.suffix not in {'.jpg', '.png'}:
            continue
        mime = 'jpeg' if path.suffix == '.jpg' else 'png'
        assets[path.stem] = f'data:image/{mime};base64,{b64(path)}'
    html = (HERE / 'shell.html').read_text(encoding='utf-8')
    sections = {
        'STYLE': '\n'.join((HERE / f).read_text(encoding='utf-8') for f in ('desktop.css', 'pictures.css', 'accessories.css', 'splits.css')),
        'WASM_GLUE': (BINDINGS / 'desk.js').read_text(encoding='utf-8'),
        'SCRIPT': '\n'.join((HERE / f).read_text(encoding='utf-8') for f in ('controls.js', 'accessories.js', 'pictures.js', 'splits.js', 'desktop.js')),
        'ICON': assets['pc'], 'ASSETS': json.dumps(assets), 'WASM': b64(BINDINGS / 'desk_bg.wasm')
    }
    for key, text in sections.items():
        marker = f'@@{key}@@'
        assert html.count(marker) == 1, marker
        html = html.replace(marker, text)
    dest = TARGET / 'meadow' / 'NSH-Desktop.html'
    dest.parent.mkdir(exist_ok=True, parents=True)
    dest.write_text(html, encoding='utf-8')
    print(dest)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--bundle-only', action='store_true', help='Reuse the last local WASM build')
    if not parser.parse_args().bundle_only:
        compile_bridge()
    bundle()
