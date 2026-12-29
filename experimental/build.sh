#!/bin/sh
set -eu
cd "$(dirname "$0")"
cc -Wall -O2 -fPIC -shared -o libpipwire.so pw.c $(pkg-config --cflags --libs libpipewire-0.3 libdrm egl gl x11 libportal)
