#!/usr/bin/env bash
# pack.sh TARGET: puts the program built for a target in packed/, with its license, and tries it.
set -euo pipefail

target=$1
name=quotefor-$target
program=quotefor
if [[ $target == *windows* ]]; then
  program=quotefor.exe
fi

rm -rf packed
mkdir -p "packed/$name"
cp "target/$target/release/$program" README.md LICENSE "packed/$name/"
cd packed
if [[ $target == *windows* ]]; then
  7z a "$name.zip" "$name" >/dev/null
  rm -r "$name"
  7z x "$name.zip" >/dev/null
else
  tar -czf "$name.tar.gz" "$name"
  rm -r "$name"
  tar -xzf "$name.tar.gz"
fi

if [[ $target == aarch64-apple-darwin && $(uname -m) != arm64 ]]; then
  # An Intel Mac cannot run it, but it can check that it is for arm64 and has the signature that macOS asks for.
  lipo "$name/$program" -verify_arch arm64
  codesign --verify "$name/$program"
  rm -r "$name"
  ls -l
  exit
fi

line=$(printf 'date +%%F\n' | "$name/$program" crontab)
if [[ $line != 'date +\%F' ]]; then
  echo "the packed program writes '$line'" >&2
  exit 1
fi
if [[ $target == *linux* ]] && LC_ALL=C grep -aq 'ld-musl\|ld-linux' "$name/$program"; then
  echo "the program needs libraries of the system" >&2
  exit 1
fi
rm -r "$name"
ls -l
