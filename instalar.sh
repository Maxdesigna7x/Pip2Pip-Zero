#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
dest="${PIP2PIP_HOME:-$HOME/.local/share/pip2pip-zero}"
hosts="${PIP2PIP_CHROME:-$HOME/.config/google-chrome}/NativeMessagingHosts"
if [[ -f Cargo.toml ]]; then
  cargo build --release --locked
  bin=target/release/pip2pip-zero
else
  bin=./pip2pip-zero
fi
if ldd "$bin" | grep 'not found'; then exit 1; fi
mkdir -p "$dest" "$hosts"
install -m755 "$bin" "$dest/pip2pip-zero"
python3 - "$dest/pip2pip-zero" "$hosts/com.pip2pip.zero.json" <<'PY'
import json,sys,pathlib,base64,hashlib
key=base64.b64decode(json.load(open('extension/manifest.json'))['key'])
ext_id=hashlib.sha256(key).hexdigest()[:32].translate(str.maketrans("0123456789abcdef","abcdefghijklmnop"))
host=dict(name='com.pip2pip.zero',description='Pip2Pip Zero',path=str(pathlib.Path(sys.argv[1]).resolve()),type='stdio',
          allowed_origins=[f'chrome-extension://{ext_id}/'])
pathlib.Path(sys.argv[2]).write_text(json.dumps(host,indent=2))
PY
echo "En chrome://extensions/ carga esta carpeta sin empaquetar"
echo "$PWD/extension"
