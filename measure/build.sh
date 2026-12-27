#!/bin/sh
# Builds what measures, after collect.sh. It does not need the network.
set -eu
for package in tools/*.deb; do
  dpkg-deb -x "$package" tools/root
done
for wheel in tools/*.whl; do
  python3 -I -m zipfile -e "$wheel" tools/wheels
done
mkdir -p tools/jre tools/powershell
tar -xzf tools/jre.tar.gz -C tools/jre --strip-components 1
tar -xzf tools/powershell.tar.gz -C tools/powershell
chmod +x tools/powershell/pwsh
gcc -O2 -Wall -o tools/recorder recorder.c
gcc -O2 -shared -fPIC -o tools/cron_without_root.so cron_without_root.c -ldl
export PATH="$PWD/tools/go/bin:$PATH" GOFLAGS=-mod=mod GOPROXY=off GOTOOLCHAIN=local
export CGO_LDFLAGS_ALLOW='.*'
libraries=$PWD/tools/root/usr/lib/aarch64-linux-gnu
folders="-Wl,-rpath,$libraries/systemd -Wl,-rpath,$libraries"
CGO_LDFLAGS="-Wl,--allow-shlib-undefined -Wl,--disable-new-dtags $folders" go build -o tools/measure .
