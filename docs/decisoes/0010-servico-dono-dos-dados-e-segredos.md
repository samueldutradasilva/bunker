# 0010: bunkerd com usuário próprio, dono dos dados no manifesto e segredos gerados pelo Bunker

- Status: aceita
- Data: 2026-12-20
- Decidido por: usuário (P1 b, P2 a, P3 a), com a consequência sobre CAP_CHOWN apontada pelo agente

## Contexto
Para a T09, o `bunkerd` vira serviço na VM. A imagem do Escuta grava como um usuário sem privilégios (`escuta`, uid 999) e precisa de uma chave de API (`ESCUTA_CHAVE_API`) que não pode ficar no catálogo público.

## Alternativas
| Pergunta | Opção | A favor | Contra |
|---|---|---|---|
| P1 usuário do serviço | a. root | nada a configurar | qualquer falha do bunkerd vira acesso total ao servidor |
| | **b. usuário `bunker`** (grupo `docker`, operador do Tailscale) | limita o que o bunkerd alcança fora dos contêineres | o grupo `docker` ainda equivale a muito poder; precisa de `CAP_CHOWN` (abaixo) |
| P2 pasta gravável pelo contêiner | **a. `dono_dos_dados` no bunker.toml** | a imagem roda como foi feita | campo novo no manifesto |
| | b. forçar `user:` no compose | sem campo novo | a imagem roda com um usuário que não espera |
| P3 chave do Escuta | **a. `segredos` no bunker.toml, gerados pelo Bunker** | ninguém inventa senha; serve para outros apps | campo novo no manifesto |
| | b. o dono digita na instalação | controle total | senha fraca ou repetida; mais um passo |

## Decisão
P1 b, P2 a, P3 a.

## Consequências
- Um usuário comum não muda o dono de arquivo para outro uid. O serviço systemd do `bunkerd` recebe só `CAP_CHOWN` (`AmbientCapabilities=CAP_CHOWN`). Sem ela, instalar um app com `dono_dos_dados` falha com a explicação e é desfeito.
- Apagar os dados de um app devolve tudo ao dono da raiz antes de apagar (sem seguir links), porque os arquivos gravados pelo contêiner têm o uid dele.
- Segredos ficam em `<raiz>/segredos/<id>.json` (modo 600, pasta 700) e no compose instalado (modo 600). Reinstalar ou atualizar reaproveita o valor; apagar os dados apaga o segredo. O dono vê com `bunker apps segredo <id>`; a API só escuta em 127.0.0.1. O servidor MCP (marco 4) não pode expor esse recurso sem decisão própria.
- `dono_dos_dados = 0` (root) é recusado pelo validador.
