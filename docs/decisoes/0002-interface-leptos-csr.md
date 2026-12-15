# 0002: A interface web é feita em Leptos, como SPA (CSR) servida pelo axum

- Status: proposta
- Data: 2026-12-15
- Decidido por: agente, aguardando aprovação do usuário
- Pesquisa: [2026-12-15-interface-web-rust](../pesquisa/2026-12-15-interface-web-rust.md)

## Contexto
A decisão 0001 pede a interface também em Rust (WebAssembly). Ela precisa de login, métricas ao vivo, logs ao vivo e, no marco 3, a tela de VMs via noVNC (biblioteca JavaScript).

## Alternativas
| Opção | A favor | Contra |
|---|---|---|
| A. Leptos 0.8, CSR | .wasm ~49 KB (brotli) no js-framework-benchmark; API estável entre 0.7→0.8→0.9; 73 issues abertas | Criador declarou "feature-complete" e manutenção leve em maio/2026 (#4707), embora com atividade e 2º mantenedor depois |
| B. Dioxus 0.7, web | Empresa e financiamento por trás; ecossistema amplo (desktop, mobile) | .wasm ~115 KB; quebrou a API em toda versão 0.4→0.7 e 0.8 alpha quebra de novo |
| C. Yew / Sycamore | — | Yew mais lento no benchmark; Sycamore com comunidade mínima |

## Decisão
Leptos 0.8 em modo CSR (SPA compilada com Trunk), servida como arquivos estáticos pelo axum. A SPA conversa só com a API HTTP + WebSocket/SSE do daemon. Sem SSR nem hidratação na V1. Migrar para Leptos 0.9 quando sair estável.

## Por quê
Para um iniciante, estabilidade da API pesa mais que ecossistema: tutorial que quebra a cada versão é o pior cenário. O modo CSR evita os bugs documentados de SSR/hidratação nos dois frameworks (Leptos #3675, #3997; Dioxus #5411, #4117) e separa a interface da API, que o MCP e uma futura CLI também usam.

## Alternativas rejeitadas
- Dioxus: reconsiderar se o Leptos parar de receber correções de segurança ou se o interop com noVNC/xterm.js falhar no Leptos.
- Yew/Sycamore: sem motivo para reconsiderar hoje.

## Consequências
- A primeira fatia de interface funciona como protótipo: medir o .wasm e testar o interop com JS. Se falhar, a troca para Dioxus custa pouco, porque a API é separada.
- Requisitos que saem da pesquisa: limite de tamanho do .wasm no CI; WebSocket com fechamento e reconexão testados; autenticação em todas as rotas do axum, inclusive WebSocket; componente noVNC isolado.
