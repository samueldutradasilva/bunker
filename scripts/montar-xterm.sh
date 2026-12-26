#!/usr/bin/env bash
# Junta o xterm.js e o ajuste de tamanho dele num arquivo só
# (interface/terceiros/xterm/). Mesmo jeito de scripts/montar-novnc.sh: o
# resultado fica no repositório, e o CI refaz e compara.
#
#   scripts/montar-xterm.sh             refaz os arquivos (precisa do Node)
#   scripts/montar-xterm.sh --conferir  falha se os do repositório forem outros
set -euo pipefail

XTERM=6.0.0
XTERM_SHA512=TQwDdQGtwwDt+2cgKDLn0IRaSxYu1tSUjgKarSDkUM0ZNiSRXFpjxEsvc/Zgc5kq5omJ+V0a8/kIM2WD3sMOYg==
FIT=0.11.0
FIT_SHA512=jYcgT6xtVYhnhgxh3QgYDnnNMYTcf8ElbxxFzX0IZo+vabQqSPAjC3c1wJrKB5E19VwQei89QCiZZP86DCPF7g==
ESBUILD=0.28.2

DESTINO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/interface/terceiros/xterm"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
cd "$T"

baixar() { # pacote versão sha512
  curl -fsSL --proto =https "https://registry.npmjs.org/@xterm/$1/-/$1-$2.tgz" -o "$1.tgz"
  [[ "$(openssl dgst -sha512 -binary "$1.tgz" | base64 -w0)" == "$3" ]] || { echo "o pacote $1 não é o esperado" >&2; exit 1; }
  mkdir -p "node_modules/@xterm/$1"
  tar -xzf "$1.tgz" --strip-components=1 -C "node_modules/@xterm/$1"
}
baixar xterm "$XTERM" "$XTERM_SHA512"
baixar addon-fit "$FIT" "$FIT_SHA512"

echo 'export { Terminal } from "@xterm/xterm"; export { FitAddon } from "@xterm/addon-fit";' > entrada.js
{
  echo "/*! xterm.js $XTERM e addon-fit $FIT, MIT. Fonte: https://github.com/xtermjs/xterm.js"
  echo " *  Montado por scripts/montar-xterm.sh; não edite. Licença em LICENSE.txt. */"
  npx --yes "esbuild@$ESBUILD" entrada.js --bundle --format=esm --target=es2022 --log-level=error
} > xterm.js
cp node_modules/@xterm/xterm/css/xterm.css xterm.css

if [[ "${1:-}" == "--conferir" ]]; then
  cmp xterm.js "$DESTINO/xterm.js"
  cmp xterm.css "$DESTINO/xterm.css"
  echo "xterm.js $XTERM: igual ao oficial."
else
  mkdir -p "$DESTINO"
  cp xterm.js xterm.css "$DESTINO/"
  cp node_modules/@xterm/xterm/LICENSE "$DESTINO/LICENSE.txt"
fi
