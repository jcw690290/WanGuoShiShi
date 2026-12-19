"""Verify the complete distribution and rejection paths via the public host CLI."""
from hashlib import sha256
import json
from pathlib import Path
from subprocess import run
import sys
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile

host = Path(sys.argv[1]).resolve()
packages = Path(__file__).resolve().parent / 'packages'
expected = {'map.earth': 'data', 'scenario.1913': 'data', 'population': 'mixed',
            'ui': 'mixed', 'calendar': 'code', 'world': 'code', 'ai': 'code'}


def call(*args, ok=True):
    result = run([host, *args], capture_output=True, text=True)
    assert (result.returncode == 0) == ok, (args, result.stderr)
    if ok:
        return json.loads(result.stdout)


def variant(name, change):
    with ZipFile(packages / (name + '.wgss-plugin')) as src:
        files = {key: src.read(key) for key in src.namelist()}
    manifest = json.loads(files.pop('manifest.json'))
    change(manifest, files)
    path = root / 'changed.wgss-plugin'
    with ZipFile(path, 'w', ZIP_DEFLATED) as out:
        out.writestr('manifest.json', json.dumps(manifest))
        for key, data in files.items():
            out.writestr(key, data)
    return path


def replace_year(m, files):
    files['data/year.json'] = b'1914'
    m['resources']['data/year.json']['sha256'] = sha256(b'1914').hexdigest()


with TemporaryDirectory() as tmp:
    root = Path(tmp)
    installed = root / 'plugins'
    for package in sorted(packages.glob('*.wgss-plugin')):
        identity = call('check', package)['identity']
        with ZipFile(package) as src:
            m = json.loads(src.read('manifest.json'))
            assert m['package_format'] == 2 and m['version'] == '3.1.0'
            assert m['tag']
            assert m['id'].startswith('official.')
            assert identity['kind'] == expected.pop(m['id'][9:])
            for key, decl in m.get('resources', {}).items():
                assert sha256(src.read(key)).hexdigest() == decl['sha256']
        call('install', installed, package)
    assert not expected
    call('check', variant('calendar', lambda m, f: m.pop('tag')))
    for tag in ['经济', '模式', '军事', 'custom_1']:
        call('check', variant('calendar', lambda m, f: m.update(tag=tag)))
    for tag in ['', ' ', 'a' * 17, 'bad/tag', None, ['经济']]:
        call('check', variant('calendar', lambda m, f: m.update(tag=tag)), ok=False)
    for change in [
        lambda m, f: f.update({'data/year.json': b'1914'}),
        lambda m, f: f.update({'assets/undeclared': b'x'}),
        lambda m, f: f.update({'data/../escape': b'x'}),
        lambda m, f: f.pop('data/year.json'),
        lambda m, f: m.update(updates=True),
        lambda m, f: m.update(package_format=1),
    ]:
        call('check', variant('opening', change), ok=False)
    call('check', variant('calendar', lambda m, f: m.update(requires=[])), ok=False)
    changed = variant('opening', replace_year)
    call('check', changed)
    call('install', installed, changed, ok=False)
    print('All seven format 2 packages and resource rejection checks passed.')

    # A data-only session needs no guest. The same files can then supply a guest
    # through an exact dependency, unless the provider restricts access.
    def replay(folder, ids, ok=True, year=None):
        profile = dict(config={key: {} for key in ids}, seed=42,
                       update_order=['official.calendar'] if 'official.calendar' in ids else [],
                       max_queue=256, max_payload=4096, max_work=1024)
        if year:
            profile['config']['official.calendar']['year'] = year
        spec = dict(format=1, profile=profile, frames=[[]], queries=[],
                    versions=dict.fromkeys(ids, '3.1.0'))
        path = root / 'run.json'
        path.write_text(json.dumps(spec))
        call('replay', folder, path, ok=ok)

    ids = ['official.map.earth', 'official.scenario.1913']
    replay(installed, ids)
    ids.append('official.calendar')
    replay(installed, ids)
    replay(installed, ids, ok=False, year=1820)
    for access in ['private', 'display']:
        folder = root / access
        for name in ['earth', 'calendar']:
            call('install', folder, packages / (name + '.wgss-plugin'))
        restricted = variant('opening', lambda m, f: m['resources']['data/year.json'].update(access=access))
        call('install', folder, restricted)
        replay(folder, ids, ok=False)
    print('Data-only replay and cross-package access checks passed.')
