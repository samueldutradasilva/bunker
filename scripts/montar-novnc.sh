#!/usr/bin/env bash
# Junta o noVNC num arquivo só (interface/terceiros/novnc/novnc.js). O servidor
# não precisa disto: o resultado fica no repositório, legível, e o CI refaz e
# compara. Para atualizar, mude as versões e os SHA-512 aqui.
#
#   scripts/montar-novnc.sh             refaz o arquivo (precisa do Node)
#   scripts/montar-novnc.sh --conferir  falha se o do repositório for diferente
set -euo pipefail

VERSAO=1.7.0
SHA512=ucEJOx4T2avIRCleodk7YobZj5O2Ga2AeLfQ69A/yjG9HHba2+PDgwSkN3FttrmG+70ZGx21sElNFouK13RzyA==
ESBUILD=0.28.2

DESTINO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/interface/terceiros/novnc"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
cd "$T"

curl -fsSL --proto =https "https://registry.npmjs.org/@novnc/novnc/-/novnc-$VERSAO.tgz" -o novnc.tgz
[[ "$(openssl dgst -sha512 -binary novnc.tgz | base64 -w0)" == "$SHA512" ]] || { echo "o pacote do noVNC não é o esperado" >&2; exit 1; }
tar -xzf novnc.tgz
{
  echo "/*! noVNC $VERSAO, MPL-2.0. Fonte: https://github.com/novnc/noVNC/tree/v$VERSAO"
  echo " *  Montado por scripts/montar-novnc.sh; não edite. Licença em LICENSE.txt. */"
  npx --yes "esbuild@$ESBUILD" package/core/rfb.js --bundle --format=esm --target=es2022 --log-level=error
} > novnc.js

if [[ "${1:-}" == "--conferir" ]]; then
  cmp novnc.js "$DESTINO/novnc.js"
  echo "noVNC $VERSAO: igual ao oficial."
else
  mkdir -p "$DESTINO"
  cp novnc.js "$DESTINO/novnc.js"
  cp package/LICENSE.txt "$DESTINO/LICENSE.txt"
  cp package/docs/LICENSE.MPL-2.0 "$DESTINO/LICENSE.MPL-2.0"
  cp package/vendor/pako/LICENSE "$DESTINO/LICENSE.pako"
fi
