#!/usr/bin/env bash
# Prepara a VM de testes do Bunker (Ubuntu): Docker + Compose, Rust e
# Tailscale, e cria o usuário que vai rodar o runner do GitHub.
# Pode ser rodado de novo sem estragar nada: o que já existe é pulado.
#
#   sudo bash scripts/preparar-vm.sh
set -euo pipefail

USUARIO_CI=bunker-ci

if [[ $EUID -ne 0 ]]; then
  echo "Rode com sudo: sudo bash $0" >&2
  exit 1
fi

. /etc/os-release
if [[ "${ID:-}" != "ubuntu" ]]; then
  echo "Este roteiro é para Ubuntu (achei: ${PRETTY_NAME:-desconhecido})." >&2
  exit 1
fi

echo "== Pacotes básicos"
apt-get update -q
apt-get install -y -q ca-certificates curl git build-essential pkg-config

echo "== Docker e Compose (repositório oficial do Docker)"
if ! command -v docker >/dev/null || ! docker compose version >/dev/null 2>&1; then
  install -m 0755 -d /etc/apt/keyrings
  curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
  chmod a+r /etc/apt/keyrings/docker.asc
  echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.asc] https://download.docker.com/linux/ubuntu ${VERSION_CODENAME} stable" \
    > /etc/apt/sources.list.d/docker.list
  apt-get update -q
  apt-get install -y -q docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
else
  echo "   já instalado, pulando"
fi
systemctl enable --now docker

echo "== Tailscale (instalador oficial)"
if ! command -v tailscale >/dev/null; then
  curl -fsSL https://tailscale.com/install.sh | sh
else
  echo "   já instalado, pulando"
fi

echo "== Usuário $USUARIO_CI (roda o runner; no grupo docker)"
if ! id "$USUARIO_CI" >/dev/null 2>&1; then
  useradd --create-home --shell /bin/bash "$USUARIO_CI"
fi
usermod -aG docker "$USUARIO_CI"

echo "== Rust para $USUARIO_CI"
# Uma linha só: "sudo -i" junta as linhas de um comando e quebra o "if".
como_ci() { sudo -u "$USUARIO_CI" -H bash -c "$1"; }
como_ci 'if [ ! -x "$HOME/.cargo/bin/cargo" ]; then curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal; fi; "$HOME/.cargo/bin/rustup" default stable >/dev/null'

echo
echo "== Conferência"
docker version --format 'Docker {{.Server.Version}}'
docker compose version
tailscale version | head -1
como_ci '"$HOME/.cargo/bin/cargo" --version'
echo
echo "Pronto. Próximos passos em docs/vm-de-testes.md (Tailscale e runner)."
