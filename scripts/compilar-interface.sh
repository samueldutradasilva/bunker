#!/usr/bin/env bash
# Compila a interface web para interface/dist. Precisa do alvo
# wasm32-unknown-unknown (`rustup target add wasm32-unknown-unknown`) e do
# wasm-bindgen-cli na versão abaixo:
#
#   cargo install wasm-bindgen-cli --version 0.2.130 --locked
set -euo pipefail

VERSAO=0.2.130 # igual à de interface/Cargo.toml
LIMITE_KB=300  # comprimido com gzip (decisão 0002)

cd "$(dirname "${BASH_SOURCE[0]}")/../interface"
achada="$(wasm-bindgen --version 2>/dev/null | awk '{print $2}' || true)"
if [[ "$achada" != "$VERSAO" ]]; then
  echo "Preciso do wasm-bindgen-cli $VERSAO (achei: ${achada:-nenhum})." >&2
  echo "Rode: cargo install wasm-bindgen-cli --version $VERSAO --locked" >&2
  exit 1
fi

cargo build --release --locked --target wasm32-unknown-unknown
rm -rf dist
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section \
  --out-dir dist --out-name interface \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/interface.wasm"
cp estaticos/* terceiros/novnc/novnc.js terceiros/xterm/xterm.js terceiros/xterm/xterm.css terceiros/figtree/figtree.woff2 dist/

tamanho=$(( $(gzip -9 -c dist/interface_bg.wasm | wc -c) / 1024 ))
echo "Interface pronta em interface/dist ($tamanho KB comprimida)."
if (( tamanho > LIMITE_KB )); then
  echo "Passou do limite de $LIMITE_KB KB." >&2
  exit 1
fi
