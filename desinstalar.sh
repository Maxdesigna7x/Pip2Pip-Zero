#!/usr/bin/env bash
set -eu
python3 - <<'PY'
from pathlib import Path
import json
home=Path.home()
host=home/'.config/google-chrome/NativeMessagingHosts/com.pip2pip.zero.json'
exe=home/'.local/share/pip2pip-zero/pip2pip-zero'
if host.exists() and json.loads(host.read_text()).get('path')==str(exe.resolve()):
    host.unlink()
    exe.unlink(missing_ok=True)
    exe.with_name('libpipwire.so').unlink(missing_ok=True)
    print('Aplicación desinstalada. Elimina Pip2Pip Zero desde chrome://extensions/.')
else:
    print('No se encontró la instalación estándar.')
PY
