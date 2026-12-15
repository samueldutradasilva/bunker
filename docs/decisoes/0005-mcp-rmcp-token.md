# 0005: O servidor MCP usa o SDK oficial `rmcp` em `/mcp`, com token Bearer por agente

- Status: proposta
- Data: 2026-12-15
- Decidido por: agente, aguardando aprovação do usuário
- Pesquisa: [2026-12-15-servidor-mcp](../pesquisa/2026-12-15-servidor-mcp.md)

## Contexto
O MCP do Bunker (marco 4) consulta e age (instalar só do catálogo, iniciar, parar, reiniciar), acessível só pela rede local e Tailscale. Clientes previstos: Hermes Agent e Claude Code.

## Alternativas
| Opção | A favor | Contra |
|---|---|---|
| A. `rmcp` (SDK oficial Rust) | Tier 1 entre os SDKs oficiais; implementa a spec 2026-07-28 e é compatível com a 2025-11-25; `StreamableHttpService` se monta num router axum | API mudou muito (3 versões major em 2026; quebras no 1.x, #813); proteção contra DNS rebinding chegou tarde (#815) |
| B. SDKs da comunidade (rust-mcp-sdk, pmcp, turbomcp) | Ativos | Bem menos usuários |
| C. Protocolo à mão sobre axum | Controle total | Refazer detalhes da spec 2026-07-28 que o próprio SDK oficial ainda está acertando |

## Decisão
- `rmcp` com versão exata fixada (nunca abaixo da 3.4), isolado num módulo `mcp/`, Streamable HTTP sem estado em `/mcp`, no mesmo router axum do daemon.
- Autenticação: token Bearer por agente (256 bits aleatórios, com prefixo, só o hash guardado, revogável). MCP desligado por padrão; dois escopos: ler e agir. OAuth 2.1 só se o Bunker for exposto à internet (a spec diz que autorização é opcional, e o token nunca vai na URL).
- `allowed_hosts` configurado com o nome na rede local, o IP e o nome do Tailscale; validação de `Origin` ligada.

## Por quê
O SDK oficial reduz o risco de errar o protocolo. O token simples é aceito pelos dois clientes previstos (Claude Code via `--header`, Hermes via `headers` no `config.yaml`).

## Alternativas rejeitadas
- SDKs da comunidade: reconsiderar se o `rmcp` for abandonado.
- À mão: não.

## Consequências
- O app do Claude (claude.ai/Desktop) não alcança um MCP que só existe na rede local/Tailscale; coerente com a exclusão da interface de chat do Claude.
- Requisitos de segurança que viram testes: `install_app` só aceita ID do catálogo e rejeita entradas adversariais; 401 idêntico para qualquer falha de token; 403 para Host ou Origin estranhos; log de auditoria de toda ação; limite de taxa por token.
- Fixar a versão exige atualizar o `rmcp` de propósito, lendo o changelog.
