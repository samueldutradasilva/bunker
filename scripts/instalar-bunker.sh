#!/usr/bin/env bash
# Instala (ou atualiza) o Bunker como serviço na VM de testes.
# Decisões 0010 e 0011: usuário "bunker", só CAP_CHOWN, operador do Tailscale.
#
# Rode a partir de uma cópia do repositório na VM (preparada com
# scripts/preparar-vm.sh):
#
#   sudo bash scripts/instalar-bunker.sh
#
# Pode ser rodado de novo para atualizar: recompila, troca os binários e o
# catálogo e reinicia o serviço. Os apps instalados continuam rodando.
set -euo pipefail

USUARIO=bunker
USUARIO_CI=bunker-ci
GRUPO_DONO=bunker-dono
DADOS=/var/lib/bunker
CATALOGO=/usr/local/share/bunker/catalogo
INTERFACE=/usr/local/share/bunker/interface
FONTE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
COPIA=/var/tmp/bunker-fonte

if [[ $EUID -ne 0 ]]; then
  echo "Rode com sudo: sudo bash $0" >&2
  exit 1
fi

echo "== Conferindo o que a VM precisa ter"
for prog in docker tailscale systemctl curl; do
  command -v "$prog" >/dev/null || { echo "Falta $prog. Rode antes: sudo bash scripts/preparar-vm.sh" >&2; exit 1; }
done
id "$USUARIO_CI" >/dev/null 2>&1 || { echo "Falta o usuário $USUARIO_CI (scripts/preparar-vm.sh)." >&2; exit 1; }
[[ -f "$FONTE/Cargo.toml" && -f "$FONTE/deploy/bunkerd.service" ]] || { echo "Não achei o repositório em $FONTE." >&2; exit 1; }

# Uma linha só: "sudo -i" junta as linhas de um comando e quebra o "if".
como_ci() { sudo -u "$USUARIO_CI" -H bash -c "$1"; }

echo "== Compilando (como $USUARIO_CI, que tem o Rust)"
# Cópia limpa da fonte, de dono $USUARIO_CI: ele não enxerga a pasta pessoal de outros usuários.
rm -rf "$COPIA"
mkdir -p "$COPIA"
tar -C "$FONTE" --exclude=./target --exclude=./interface/target --exclude=./interface/dist --exclude=./.git -cf - . | tar -C "$COPIA" -xf -
chown -R "$USUARIO_CI:$USUARIO_CI" "$COPIA"
como_ci "cd $COPIA && CARGO_TARGET_DIR=\$HOME/cache/bunker-release \$HOME/.cargo/bin/cargo build --release --locked -p bunkerd -p bunker"

echo "== Interface web (na primeira vez, baixa o alvo WebAssembly e o wasm-bindgen; leva alguns minutos)"
WASM_BINDGEN="$(sed -n 's/^VERSAO=\([0-9.]*\).*/\1/p' "$FONTE/scripts/compilar-interface.sh")"
como_ci "export PATH=\$HOME/.cargo/bin:\$PATH; rustup target add wasm32-unknown-unknown && { wasm-bindgen --version 2>/dev/null | grep -qF '$WASM_BINDGEN' || cargo install wasm-bindgen-cli --version $WASM_BINDGEN --locked; } && CARGO_TARGET_DIR=\$HOME/cache/bunker-interface bash $COPIA/scripts/compilar-interface.sh"

BINARIOS="$(getent passwd "$USUARIO_CI" | cut -d: -f6)/cache/bunker-release/release"

echo "== Usuário $USUARIO (roda o serviço; no grupo docker)"
if ! id "$USUARIO" >/dev/null 2>&1; then
  useradd --system --home-dir "$DADOS" --no-create-home --shell /usr/sbin/nologin "$USUARIO"
fi
usermod -aG docker "$USUARIO"
# Quem estiver neste grupo usa o comando "bunker" sem sudo (decisão 0015).
getent group "$GRUPO_DONO" >/dev/null || groupadd --system "$GRUPO_DONO"

echo "== Máquinas virtuais"
# Falhar aqui não impede os apps: a página do Bunker diz o que faltou.
if [[ ! -e /dev/kvm ]]; then
  echo "   este servidor não oferece KVM; pulando"
elif bash "$FONTE/scripts/preparar-maquinas.sh"; then
  usermod -aG libvirt "$USUARIO"
  install -d -m 0755 /etc/systemd/system/bunkerd.service.d
  install -m 0644 "$FONTE/deploy/maquinas/bunkerd-maquinas.conf" /etc/systemd/system/bunkerd.service.d/maquinas.conf
else
  echo "   ⚠ a preparação das máquinas falhou; o resto da instalação continua" >&2
fi

echo "== Binários e catálogo"
install -m 0755 "$BINARIOS/bunkerd" /usr/local/bin/bunkerd
install -m 0755 "$BINARIOS/bunker" /usr/local/bin/bunker
# O catálogo é do root e só lido pelo serviço.
rm -rf "$CATALOGO"
install -d -m 0755 "$(dirname "$CATALOGO")"
cp -r "$FONTE/catalogo" "$CATALOGO"
chown -R root:root "$CATALOGO"
chmod -R u=rwX,go=rX "$CATALOGO"
rm -rf "$INTERFACE"
cp -r "$COPIA/interface/dist" "$INTERFACE"
chown -R root:root "$INTERFACE"
chmod -R u=rwX,go=rX "$INTERFACE"

echo "== Tailscale: $USUARIO vira o operador (decisão 0011)"
tailscale set --operator="$USUARIO"

echo "== Serviço systemd"
install -m 0644 "$FONTE/deploy/bunkerd.service" /etc/systemd/system/bunkerd.service
systemctl daemon-reload
systemctl enable bunkerd.service >/dev/null
systemctl restart bunkerd.service

echo "== Conferência"
for _ in $(seq 1 20); do
  if /usr/local/bin/bunker versao >/dev/null 2>&1; then break; fi
  sleep 0.5
done
systemctl --no-pager --lines=5 status bunkerd.service || true
/usr/local/bin/bunker versao
/usr/local/bin/bunker apps catalogo
/usr/local/bin/bunker maquinas
echo
echo "O comando bunker agora pede sudo. Para usar sem sudo:"
echo "  sudo usermod -aG $GRUPO_DONO SEU-USUARIO   (e abra outra sessão)"
echo "Quem entra nesse grupo controla todos os apps e lê os segredos deles."
if [[ ! -f "$DADOS/acesso.json" ]]; then
  echo "A interface web ainda não tem senha. Para definir:"
  echo "  sudo -u $USUARIO bunkerd --dados $DADOS senha"
  echo "Depois, para abrir pelo Tailscale, veja docs/interface-web.md."
fi
echo "Pronto. O roteiro de aceite está em docs/aceite-marco-1.md."
