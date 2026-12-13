#!/usr/bin/python3
"""Update only Ncast's existing Nuxel Home registration on package upgrade."""
import json
import os
import stat
import tempfile
from pathlib import Path

for path in (Path('/etc/nuxel/app-registry/app_registry.json'),
             Path('/var/lib/nuxel/app-registry/app_registry.json')):
    if not path.is_file():
        continue
    document = json.loads(path.read_text())
    changed = False
    for app in document.get('apps', []):
        if app.get('id', app.get('app_id')) != 'org.ncast.Ncast':
            continue
        app.update(native_binary='/usr/bin/ncast-launch',
                   desktop_entry='ncast.desktop',
                   iconAsset='/assets/app-icons/128/ncast-appicon.png?v=ncast02',
                   runtime_state='Packaged native GUI through ncast-launch',
                   install_source='ncast RPM')
        changed = True
    if not changed:
        continue
    metadata = path.stat()
    fd, temporary = tempfile.mkstemp(prefix='.ncast-registry-', dir=path.parent)
    try:
        with os.fdopen(fd, 'w') as stream:
            os.fchmod(stream.fileno(), stat.S_IMODE(metadata.st_mode))
            os.fchown(stream.fileno(), metadata.st_uid, metadata.st_gid)
            json.dump(document, stream, indent=2)
            stream.write('\n')
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)
