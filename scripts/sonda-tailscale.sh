#!/usr/bin/env bash
# Sonda somente leitura: imprime o que o Tailscale da máquina responde.
# Serve para a T04 decidir como o bunkerd lê o estado dos Services.
set -u
echo "== usuário: $(id -un) ($(id -Gn))"
echo "== versão"; tailscale version | head -1
echo "== self (campos úteis)"
tailscale status --json 2>&1 | python3 -c '
import json,sys
d=json.load(sys.stdin)
s=d.get("Self",{})
print("MagicDNSSuffix:", d.get("MagicDNSSuffix"))
print("CurrentTailnet:", (d.get("CurrentTailnet") or {}).get("MagicDNSSuffix"))
print("DNSName:", s.get("DNSName"))
print("Tags:", s.get("Tags"))
cm=s.get("CapMap") or {}
print("CapMap chaves:", sorted(cm.keys()))
print("service-host:", json.dumps(cm.get("service-host")))
' 2>&1
echo "== serve status (como este usuário)"; tailscale serve status --json 2>&1 | head -30
echo "== permissão para mudar o serve? (dry: só lê o erro, se houver)"
tailscale serve status 2>&1 | head -5
