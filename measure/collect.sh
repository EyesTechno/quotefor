#!/bin/sh
# Downloads the commands to measure with and the programs that read them. It needs the network, and does not open
# them: build.sh and the measure do, without the network. Run it in a container for arm64 Linux with Rust and GCC,
# from this folder.
set -eu

go_version=1.25.5
debian=https://deb.debian.org/debian/pool/main
repositories="
  cli/cli prometheus/prometheus grafana/loki neovim/neovim astral-sh/ruff vitejs/vite helm/helm redis/redis
  hashicorp/vault pypa/pip
  kubernetes/ingress-nginx traefik/traefik nodejs/node python/cpython rust-lang/cargo BurntSushi/ripgrep
  sharkdp/bat junegunn/fzf jqlang/jq ansible/ansible-lint etcd-io/etcd containerd/containerd moby/moby
  docker/compose curl/curl git/git libuv/libuv denoland/deno oven-sh/bun tokio-rs/tokio django/django
  pandas-dev/pandas numpy/numpy scikit-learn/scikit-learn home-assistant/core electron/electron
  facebook/react vercel/next.js sveltejs/svelte vuejs/core envoyproxy/envoy cilium/cilium istio/istio
  argoproj/argo-cd NixOS/nixpkgs Homebrew/brew"

# The last version of a package in a folder of Debian whose name fits.
download_package() {
  name=$(curl -sf "$debian/$1/" | grep -oE "$2_arm64\.deb" | sort -Vu | tail -1)
  echo "package $name"
  curl -sfL "$debian/$1/$name" -o "tools/$3"
}

mkdir -p cases/workflows tools expansion
[ -d tools/go ] || curl -sfL "https://go.dev/dl/go$go_version.linux-arm64.tar.gz" | tar -xz -C tools
# Go would take what is in tools for a part of this program.
echo 'module tools' > tools/go.mod
# The folder expansion is still empty, so -e.
PATH=$PWD/tools/go/bin:$PATH go mod tidy -e

download_package c/cron 'cron_3\.0pl1-162' cron.deb
download_package s/systemd 'libsystemd-shared_252[^"<>]*' systemd.deb
download_package i/iptables 'libip4tc2_1\.8\.9[^"<>]*' iptables.deb
download_package k/kmod 'libkmod2_30[^"<>]*' kmod.deb
curl -sfL https://raw.githubusercontent.com/kubernetes/kubernetes/v1.34.0/third_party/forked/golang/expansion/expand.go \
  -o expansion/expand.go
curl -sfL https://raw.githubusercontent.com/systemd/systemd-stable/v252.39/src/basic/extract-word.h -o tools/extract-word.h

curl -sfL https://raw.githubusercontent.com/TellinaTool/nl2bash/master/data/bash/all.cm -o cases/all.cm
for repository in $repositories; do
  folder=cases/workflows/$(echo "$repository" | tr / _)
  # Already here, if the download was cut and starts again.
  [ -d "$folder" ] && continue
  mkdir -p "$folder"
  if ! curl -sf "https://api.github.com/repos/$repository/contents/.github/workflows" -o tools/list.json; then
    echo "no workflows for $repository"
    continue
  fi
  grep -oE '"download_url": "[^"]+\.ya?ml"' tools/list.json | cut -d'"' -f4 | head -40 > tools/urls || true
  while read -r url; do
    curl -sf "$url" -o "$folder/$(basename "$url")" || echo "no $url"
  done < tools/urls
  sleep 1
done
