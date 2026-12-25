# 0019: As máquinas virtuais navegam, mas não alcançam a casa, por uma regra própria do sistema

- Status: proposta (vira aceita com o merge do PR)
- Data: 2026-12-24
- Decidido por: usuário (rede isolada, com internet), agente (como)
- Pesquisa: [conteineres-e-vms, atualização de 2026-12-24](../pesquisa/2026-12-15-conteineres-e-vms.md)

## Contexto
O usuário quer máquinas isoladas, inclusive para rodar agentes no futuro. O teste mostrou que a rede NAT padrão do libvirt deixa a máquina abrir conexão com os aparelhos da casa, com o Tailscale e com o servidor.

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. Tabela própria do nftables, ligada à ponte `bunker0` | Barrou tudo no teste; não depende da ordem de Docker e libvirt | Mais um arquivo e um serviço no instalador |
| B. Filtro do libvirt (`nwfilter`) | Fica junto da máquina | Não barrou nada no teste |
| C. Rede NAT padrão | Nada a fazer | Não é o que o usuário pediu |
| D. Máquina na rede da casa | Acesso fácil de outros aparelhos | Recusada pelo usuário |

## Decisão
A. A máquina fala com a internet por IPv4 e, no servidor, só com o DHCP e o DNS da própria rede. Endereços privados, o Tailscale e todo o IPv6 são barrados. Uma máquina não fala com a outra (`isolated` na porta da ponte).

O serviço da regra sobe antes do `bunkerd`. Sem ele, o Bunker não liga máquina nenhuma.

O libvirt fica com `firewall_backend = "iptables"` onde essa opção existir, por causa do Docker.

## Consequências
- Para acessar uma máquina de fora, instale o Tailscale dentro dela.
- Sem IPv6 na V1.
- Os nomes que a máquina consulta passam pelo DNS do servidor.
- A prova do isolamento roda no CI com um convidado de verdade e com o caso de controle: sem a regra, o teste tem de alcançar a rede.
