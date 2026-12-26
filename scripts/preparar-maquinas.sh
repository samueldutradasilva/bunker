#!/usr/bin/env bash
# Instala o que as máquinas virtuais precisam e cria a rede isolada
# (decisões 0019 a 0021). O scripts/instalar-bunker.sh chama este roteiro
# quando o servidor tem KVM. Pode ser rodado de novo.
#
#   sudo bash scripts/preparar-maquinas.sh
set -euo pipefail

FONTE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/deploy/maquinas"
DESTINO=/usr/local/share/bunker/maquinas
GANCHO=/etc/libvirt/hooks/network.d/50-bunker
CONF=/etc/libvirt/network.conf
REDE=bunker
VIRSH="virsh -q -c qemu:///system"

if [[ $EUID -ne 0 ]]; then
  echo "Rode com sudo: sudo bash $0" >&2
  exit 1
fi

echo "== Regra de isolamento"
install -d -m 0755 "$DESTINO" "$(dirname "$GANCHO")"
install -m 0644 "$FONTE/isolamento.nft" "$DESTINO/isolamento.nft"
religar=nao
if ! cmp -s "$FONTE/gancho-da-rede" "$GANCHO"; then
  install -m 0755 "$FONTE/gancho-da-rede" "$GANCHO"
  religar=sim
fi

echo "== QEMU e libvirt"
faltam=()
for pacote in qemu-system-x86 qemu-utils libvirt-daemon-system libvirt-clients dnsmasq-base iptables nftables acl xorriso; do
  dpkg-query -W -f='${Status}' "$pacote" 2>/dev/null | grep -q 'ok installed' || faltam+=("$pacote")
done
if (( ${#faltam[@]} )); then
  apt-get update -q
  # Sem os recomendados: eles trazem janela gráfica e som.
  DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends "${faltam[@]}"
else
  echo "   já instalados, pulando"
fi

# O Docker barra o encaminhamento pelo iptables; com o libvirt no mesmo lugar,
# a máquina chega à internet. A opção só existe nas versões mais novas.
if grep -qE '^#?firewall_backend' "$CONF" 2>/dev/null && ! grep -qx 'firewall_backend = "iptables"' "$CONF"; then
  sed -i -E 's/^#?firewall_backend.*/firewall_backend = "iptables"/' "$CONF"
  religar=sim
fi
if [[ -d /run/systemd/system ]]; then
  install -m 0644 "$FONTE"/bunker-isolamento.{service,timer} /etc/systemd/system/
  systemctl daemon-reload
  systemctl start bunker-isolamento.service
  systemctl enable --now bunker-isolamento.timer
  # O libvirt só descobre um gancho novo ao ligar. As máquinas ligadas continuam.
  if [[ $religar == sim ]]; then systemctl restart libvirtd.service; fi
fi

echo "== Rede $REDE"
if ! $VIRSH net-info "$REDE" >/dev/null 2>&1; then
  $VIRSH net-define "$FONTE/rede.xml"
fi
$VIRSH net-autostart "$REDE"
$VIRSH net-list --name | grep -qx "$REDE" || $VIRSH net-start "$REDE"
nft list table inet bunker_maquinas >/dev/null

USUARIO=bunker
DADOS=/var/lib/bunker
if id "$USUARIO" >/dev/null 2>&1; then
  echo "== Permissões do serviço $USUARIO"
  # libvirt: mandar nas máquinas. kvm: abrir o socket da tela delas.
  usermod -aG libvirt,kvm "$USUARIO"
  install -D -m 0644 "$FONTE/bunkerd-maquinas.conf" /etc/systemd/system/bunkerd.service.d/maquinas.conf
  # O QEMU roda como outro usuário e precisa chegar aos discos. Ele atravessa a
  # pasta, sem poder listá-la nem ler o que é dos apps (decisão 0023).
  install -d -o "$USUARIO" -g "$USUARIO" -m 0750 "$DADOS"
  setfacl -m u:libvirt-qemu:x "$DADOS"
fi
echo "Pronto: a rede das máquinas está de pé e isolada."
