# 0004: Apps via `docker compose` (ações) + bollard (leitura); VMs via libvirt/`virsh` + noVNC

- Status: proposta
- Data: 2026-12-15
- Decidido por: agente, aguardando aprovação do usuário
- Pesquisa: [2026-12-15-conteineres-e-vms](../pesquisa/2026-12-15-conteineres-e-vms.md)

## Contexto
O manifesto de app é baseado em Docker Compose (0001). A crate Rust para a API do Docker (bollard) não entende Compose. As VMs precisam ser criadas a partir de ISO e mostrar a tela no navegador.

## Alternativas (apps)
| Opção | A favor | Contra |
|---|---|---|
| A. `docker compose` como subprocesso + bollard para ler estado/logs/eventos | Compose completo sem reimplementar; mesmo desenho de Umbrel e Runtipi | Depende de um binário externo e do formato da saída dele |
| B. Só bollard, reimplementando Compose | Tudo em Rust | ~87 atributos por serviço, `include`, `extends`, perfis, segredos: trabalho enorme |
| C. Podman | Sem daemon root | `podman-api` quase 3 anos sem release; Quadlet não lê Compose |

## Alternativas (VMs)
| Opção | A favor | Contra |
|---|---|---|
| A. libvirt + QEMU/KVM via `virsh`, XML gerado no daemon | Mesmo desenho do Umbrel Machines; XML testável por função pura | Subprocesso; driver de teste do virsh não guarda estado entre chamadas |
| B. crate `virt` (bindings libvirt) | API nativa; driver de teste com estado | LGPL-2.1, ~1 release por ano, problemas de API reconhecidos |
| C. Cloud Hypervisor / Firecracker | Rust nativo | Sem instalação por ISO sem QEMU (Cloud Hypervisor); sem tela (Firecracker) |

## Decisão
- Apps: `docker compose` chamado com `tokio::process::Command` (argumentos em lista, nunca via shell, `--project-name bunker-<app>`) para subir, parar, reiniciar e remover. bollard só para ler estado, logs e eventos, filtrando pelo rótulo `com.docker.compose.project`. Nunca analisar o texto de `docker compose ps` (formato mudou na v2.21.0, compose #11784). Versões de Docker e Compose fixadas na imagem do SO.
- VMs: libvirt + QEMU/KVM via `virsh`, XML gerado por função pura, VNC num socket Unix, ponte WebSocket autenticada no axum, noVNC no navegador. Sem SPICE nem QMP na V1.

## Por quê
Reimplementar Compose não cabe numa V1. As duas escolhas seguem o que funciona em produção no Umbrel (lido, não copiado), e ambas permitem testar com um "executor falso" que só grava os comandos.

## Alternativas rejeitadas
- Reimplementar Compose: nunca na V1.
- Podman: reconsiderar se a `podman-api` voltar a ser mantida.
- crate `virt`: melhoria futura, se os testes com `virsh` ficarem frágeis; pesar a licença LGPL.

## Consequências
- Segurança: controlar o Docker equivale a root. O daemon é o único dono do socket e recusa manifestos com `docker.sock`, `privileged: true` ou volumes fora da pasta do app. Cada regra vira teste.
- Testes: trait de executor de comandos com versão falsa; mock embutido do bollard; testes de VM separados dos de unidade.
- Testar VMs na VM `ubuntu-server` exige virtualização aninhada no host Umbrel (não verificado); senão, testar no Xeon.
