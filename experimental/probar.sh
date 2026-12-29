#!/usr/bin/env bash
# Install the optional module alongside the host without changing Chrome flags.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
dest="${PIP2PIP_HOME:-$HOME/.local/share/pip2pip-zero}"
dir="${XDG_CONFIG_HOME:-$HOME/.config}/pip2pip-zero"
file="$dir/renderer"
case "${1:-activar}" in
  activar)
    if [[ -f Cargo.toml ]]; then bash experimental/build.sh; fi
    if ldd experimental/libpipwire.so | grep 'not found'; then exit 1; fi
    ./instalar.sh
    install -m755 experimental/libpipwire.so "$dest/libpipwire.so"
    mkdir -p "$dir"
    if [[ -f "$file" && $(cat "$file") != pipewire ]]; then
      cp -n -- "$file" "$file.pre-pipewire"
    fi
    echo pipewire > "$file"
    echo 'Recarga la extensión y YouTube. Comparte solo la ventana dedicada al vídeo.'
    ;;
  desactivar)
    if [[ -f "$file" && $(cat "$file") == pipewire ]]; then
      if [[ -f "$file.pre-pipewire" ]]; then
        mv -- "$file.pre-pipewire" "$file"
      else
        echo auto > "$file"
      fi
    fi
    echo 'Se usará el modo anterior al volver a abrir el visor.'
    ;;
  *) echo 'Usa activar o desactivar' >&2; exit 2 ;;
esac
