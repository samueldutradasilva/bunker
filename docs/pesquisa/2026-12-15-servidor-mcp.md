# Servidor MCP do Bunker: biblioteca em Rust e autenticação

- Data: 2026-12-15
- Pergunta: Qual biblioteca ou abordagem usar para o servidor MCP do daemon em Rust (tokio/axum), e como autenticar os assistentes (Claude Code, Hermes Agent) que vão consultar status, logs e apps e também instalar (só do catálogo), iniciar, parar e reiniciar apps, com acesso só pela rede local ou Tailscale?
- Alimenta: decisão 0005

## Resumo

Usar o SDK oficial `rmcp` (crate `rmcp`, repositório modelcontextprotocol/rust-sdk), com o transporte Streamable HTTP montado como uma rota do próprio router axum do daemon (`/mcp`), e autenticar com **token Bearer estático, um por agente, revogável**, verificado num middleware axum nosso. Não implementar OAuth 2.1 na V1.

Por quê, em poucas linhas:

1. A especificação atual é a **2026-07-28**, que mudou bastante o Streamable HTTP (sem sessões, sem GET, cabeçalhos `Mcp-Method`/`Mcp-Name` obrigatórios e validados contra o corpo, "MRTR"). Os clientes que existem hoje ainda falam a versão anterior (2025-11-25). O `rmcp` 3.x fala as duas. Escrever isso à mão em cima do axum seria refazer um SDK inteiro e correr atrás de cada revisão.
2. O `rmcp` é SDK **Tier 1** na página oficial, licença Apache-2.0 (com trechos antigos ainda MIT), lança versão quase toda semana e já traz proteção contra DNS rebinding (validação de `Host` e `Origin`).
3. Na spec, autorização é **OPCIONAL**. Claude Code e Hermes Agent aceitam um cabeçalho `Authorization: Bearer ...` fixo para servidores HTTP. É exatamente o que o Umbrel fez no seu servidor MCP embutido.
4. O app do Claude (claude.ai/Desktop) conecta servidores remotos a partir da nuvem da Anthropic, então não alcança um servidor que só existe na LAN/Tailscale. Isso combina com a decisão já tomada de deixar a interface de chat do Claude fora do escopo.

O maior risco do `rmcp` é a **instabilidade da API**: três versões major em 2026 (1.0 em 03/03, 2.0 em 27/06, 3.0 em 28/07) e uma issue reclamando de quebras dentro do 1.x (#813). Mitigação: fixar a versão exata e isolar o `rmcp` num módulo adaptador pequeno.

Confiança: **alta** para "usar rmcp" e "Bearer estático"; **média** para a compatibilidade exata de versão de protocolo com o Hermes (não testado).

## Alternativas

| | A. `rmcp` (SDK oficial) | B. SDKs comunitários (`rust-mcp-sdk`, `pmcp`, `turbomcp`) | C. Protocolo à mão sobre axum |
|---|---|---|---|
| Faz bem | Tier 1 oficial; fala 2026-07-28 e 2025-11-25; `StreamableHttpService` é um serviço tower que entra direto num `axum::Router`; macros `#[tool]` geram o JSON Schema; validação de Host/Origin embutida; acesso aos `http::request::Parts` dentro da ferramenta (para saber qual token chamou); suíte de conformidade no repositório | `rust-mcp-sdk` tem backend axum e actix, MIT, também declara 2026-07-28; `pmcp` tem camada tower anti DNS rebinding | Controle total, zero dependência nova, só as poucas mensagens que usamos |
| Falha em | API muda muito: 3 majors em 2026, 79 versões publicadas, #813 (quebras no 1.x); transporte HTTP teve bugs de sessão e corrida (#266, #1642 aberta, #1630 aberta); `allowed_hosts` padrão só aceita loopback e a validação de `Origin` vem desligada | Comunidade bem menor (205 estrelas no `rust-mcp-sdk` contra 4.237 no oficial); um mantenedor principal em cada; risco de ficar para trás numa revisão da spec | A spec 2026-07-28 exige validação cabeçalho×corpo, erro `HeaderMismatch` (-32020), negociação de versão, compatibilidade com clientes da era `initialize`, SSE, cancelamento. Cada revisão da spec vira trabalho nosso. Os bugs que o `rmcp` corrigiu em 2 anos viriam todos para cá |
| Licença e manutenção | Apache-2.0 (transição de MIT); versão 3.15.0 de 2026-12-15; 3.13→3.14→3.15 em 6 dias; 525 issues no total, 34 abertas; MSRV 1.88; usa release-plz + cargo-semver-checks | `rust-mcp-sdk` MIT, 2.1.1 de 2026-12-14; `pmcp` MIT, 2.25.0 de 2026-12-14; `turbomcp` MIT, 4.0.0-rc.1 | Nossa |

## Detalhes por alternativa

### Primeiro, o que é o MCP hoje (para quem está começando)

O MCP é um protocolo JSON-RPC: o assistente (cliente) pede `tools/list` para descobrir as ferramentas e `tools/call` para usar uma. O servidor responde. Há dois transportes padrão:

- **stdio**: o cliente abre o servidor como um processo filho e conversa pela entrada e saída padrão. Só serve quando o assistente roda na mesma máquina que o servidor.
- **Streamable HTTP**: cada mensagem é um `POST` para um único endereço (ex.: `http://bunker.local/mcp`); a resposta vem como JSON ou como um fluxo SSE. É o que serve para o Bunker, porque o assistente roda em outro computador.

A versão atual da spec é a **2026-07-28**. Na página de transporte, ela diz que essa revisão removeu o endpoint GET e as sessões de protocolo. Toda requisição leva a versão no cabeçalho `MCP-Protocol-Version` e nos campos `_meta`, e o servidor deve rejeitar com 400 quando cabeçalho e corpo não batem. O transporte antigo HTTP+SSE (2024-11-05) está "Deprecated". Clientes que ainda falam a versão anterior (com `initialize` e sessão) continuam existindo, e a spec descreve como conviver com eles.

### A. `rmcp` (SDK oficial)

**O que é**: os crates `rmcp` e `rmcp-macros` do repositório oficial. O README diz que implementa a spec estável 2026-07-28 e continua compatível com a 2025-11-25 e anteriores. A página de SDKs do site oficial lista o Rust como **Tier 1**, ao lado de TypeScript, Python, C#, Go e Ruby.

**Como encaixa no axum**: o exemplo `examples/servers/src/counter_streamhttp.rs` cria um `StreamableHttpService` e faz `axum::Router::new().route_service("/mcp", service)`. O exemplo `simple_auth_streamhttp.rs` põe um `middleware::from_fn_with_state` na frente que lê `Authorization: Bearer ...` e devolve 401. É o desenho que o Bunker quer: o MCP vira só mais uma rota do daemon, atrás do nosso middleware.

**Saber quem chamou**: a issue #153 pedia um jeito de passar a identidade autenticada no middleware axum para a ferramenta. Hoje o `tower.rs` documenta que os `http::request::Parts` são colocados nas extensões da requisição, e a ferramenta recebe `Extension(parts): Extension<Parts>`. Assim o middleware grava "token = Hermes" nas extensões e a ferramenta registra isso no log de auditoria.

**Configuração relevante (lida em `crates/rmcp/src/transport/streamable_http_server/tower.rs`)**:

- `allowed_hosts`: padrão `["localhost", "127.0.0.1", "::1"]`, comentado como proteção contra DNS rebinding. No Bunker isso precisa receber o nome da máquina na LAN, o IP e o nome MagicDNS do Tailscale. Se não configurar, tudo que vier de fora dá 403.
- `allowed_origins`: padrão vazio, e **vazio desliga a validação de Origin** "por compatibilidade". Existe `enforce_origin_validation()` para ligar com a lista vazia, o que rejeita qualquer `Origin` presente (requisição de navegador) e deixa passar as sem `Origin` (clientes de linha de comando).
- `legacy_session_mode`: padrão `true`; só afeta clientes antigos (< 2026-07-28). Requisições na 2026-07-28 são sempre sem estado.
- `json_response`: responde `application/json` em vez de SSE quando dá.

**Histórico de segurança do transporte**: a issue #815 (12 comentários) cobrava a correção de DNS rebinding que gerou CVEs nos SDKs TypeScript, Python, Go e Java. O changelog mostra a correção em etapas: checagem de Host em 1.4.0 (PR #764, 2026-04-09), validação de Origin em 1.6.0 (PR #823, 2026-05-01) e semântica de Origin corrigida em 3.4.0 (PR #1192, 2026-09-15). Ou seja, versões antigas do `rmcp` são vulneráveis; a nossa tem que ser ≥ 3.4.

**Estabilidade e ritmo de releases** (de `crates/rmcp/CHANGELOG.md`):

- 0.2.0 em 2025-07-02 … 0.17.0 em 2026-02-27; 1.0.0 em 2026-03-03; 2.0.0 em 2026-06-27; 3.0.0 em 2026-07-28 (mesmo dia da spec); 3.15.0 em 2026-12-15.
- No 3.0 há pelo menos 15 itens marcados `[breaking]` (MRTR, Tasks, descoberta de servidor, cabeçalhos HTTP padrão, renomeação de `stateful_mode` para `legacy_session_mode`, remoção de APIs depreciadas).
- A issue #813 ("Follow semver, or document that rmcp doesn't follow it") relata quebras dentro do 1.x que estouravam o build com um simples `cargo update`. A resposta foi o `VERSIONING.md` atual: semver, `#[non_exhaustive]` nas structs públicas, `cargo-semver-checks` no release, guia de migração para mudanças grandes, e "elevar a MSRV conta como quebra".
- Leitura justa: o projeto amadureceu o processo, mas a spec ainda muda rápido e o SDK acompanha. Contar com 1 ou 2 migrações de major por ano.

**Licença**: o `LICENSE` diz que o projeto MCP está em transição de MIT para Apache-2.0; código novo é Apache-2.0 e contribuições antigas sem consentimento continuam MIT. O `Cargo.toml` declara `Apache-2.0`. As duas são permissivas e compatíveis com um projeto open source.

**Como falha na prática (issues mais comentadas, agrupadas)**. Fonte: busca na API do GitHub ordenada por comentários, 525 issues no total, 34 abertas em 2026-12-15.

| Tema | Issues (comentários) | O que mostram |
|---|---|---|
| Estabilidade de API e macros | #55 (45), #195 (36), #159 (11), #813 (7), #1067 (2, aberta), #449 (9), #1512 (2, aberta) | Refatoração grande da macro `#[tool]`, discussão "a macro é complicada demais?", quebras dentro de uma major, flags de feature sendo racionalizadas, pedido recorrente de separar os tipos num crate próprio |
| Transporte Streamable HTTP (servidor) | #150 (12), #266 (5), #330 (10), #384 (6), #1642 (6, aberta), #1630 (3, aberta), #1492 (4, aberta) | Vazamento de conexão, "Session not found"/401 atrás de balanceador (sessões em memória), corrida entre fechar sessão e nova requisição devolvendo 500 em vez de 404, notificações sem `Mcp-Method` rejeitadas na 2026-07-28 |
| Segurança e autenticação | #815 (12), #153 (11), #1420 (6), #1460 (3, aberta), #1627 (3, aberta), #531 (8), #519 (7) | DNS rebinding corrigido tarde, identidade do chamador difícil de obter (resolvido com `Parts`), vários bugs no lado cliente do OAuth (escopos, issuer, redirect) |
| Compatibilidade com clientes e schema | #135 (16), #179 (13), #174 (17), #251 (7), #445 (5), #326 (4), #363 (4) | Campos opcionais com `type: ["T","null"]` quebrando clientes, `$schema` com URL inacessível, ferramenta sem parâmetros sumindo da lista, "No tools available on Claude desktop" |
| stdio | #1395 (13), #243 (6), #253 (5), #1643 (3, aberta) | Linha maior que o limite (16 MiB) sem resposta, flags de processo ignoradas no Windows |
| Desempenho do cliente | #789 (12) | Cliente Rust 10x mais lento que o Python a partir da 2ª chamada (corrigido; afeta cliente, não servidor) |
| Manutenção | #30 (29) | Pedido de mais mantenedores no início do projeto (2025-03); hoje o projeto está sob a organização oficial |

O que isso diz para o Bunker: os problemas de sessão (#330, #384, #1642) somem em boa parte se o servidor for sem estado; os de schema (#135, #445) pedem um teste que liste as ferramentas com um cliente real; os de segurança pedem versão ≥ 3.4 e configuração explícita de Host/Origin.

### B. SDKs comunitários

- **`rust-mcp-sdk`** (rust-mcp-stack): MIT, 2.1.1 de 2026-12-14, 205 estrelas, 6 issues abertas, ~377 mil downloads. O README cita a 2026-07-28 e backends axum e actix (`crates/rust-mcp-axum`), com código de `allowed_hosts`. É uma alternativa séria se o `rmcp` ficar instável demais.
- **`pmcp`** (paiml): MIT, 2.25.0 de 2026-12-14, 95 versões publicadas, ~191 mil downloads, camada tower `dns_rebinding.rs`. Estrelas e issues do repositório: não encontrado (a busca da API não retornou o repositório).
- **`turbomcp`** (Epistates): MIT, 4.0.0-rc.1 de 2026-12-15, 101 estrelas.
- **`ultrafast-mcp`** e **`mcp-protocol-sdk`**: últimas versões em julho e agosto de 2025, antes da 2025-11-25 e da 2026-07-28. Descartados.

Para comparar: o `rmcp` tem ~65 milhões de downloads e ~38 milhões nos últimos 90 dias. Os comunitários não oferecem nada que o oficial não tenha para este caso, e têm um "fator ônibus" menor. As issues deles não foram lidas a fundo (ver Lacunas).

### C. Protocolo à mão sobre axum

Parece pequeno (só `tools/list` e `tools/call`), mas a página de Streamable HTTP da 2026-07-28 exige do servidor:

- validar `MCP-Protocol-Version`, `Mcp-Method` e `Mcp-Name` contra o corpo e responder 400 com `HeaderMismatch` (-32020), decodificando valores em Base64 (`=?base64?...?=`);
- responder `UnsupportedProtocolVersionError` com a lista de versões suportadas, `404` com -32601 para método desconhecido, `405` para GET/DELETE;
- implementar `server/discover` (obrigatório na 2026-07-28, segundo a página de versionamento);
- conviver com clientes da era `initialize` (2025-11-25), que é o que Claude Code e Hermes provavelmente falam hoje;
- SSE por requisição, cancelamento ao fechar o fluxo, `X-Accel-Buffering: no`.

O changelog do `rmcp` só em dezembro de 2026 tem dezenas de correções exatamente nessas bordas (#1593, #1624, #1637, #1602…). Refazer isso não traz valor para um servidor doméstico. Faz sentido só se o `rmcp` sumir ou travar o projeto, e mesmo assim o `rust-mcp-sdk` viria antes.

### Autenticação: OAuth 2.1 da spec ou token Bearer?

**O que a spec diz** (página de autorização da 2026-07-28):

- "Authorization is **OPTIONAL** for MCP implementations." Quando existe, implementações HTTP **SHOULD** seguir a spec; stdio **SHOULD NOT** e pega credenciais do ambiente.
- Se seguir: o servidor MCP vira um "resource server" OAuth 2.1, **MUST** publicar Protected Resource Metadata (RFC 9728), validar audiência do token (RFC 8707), nunca repassar tokens ("token passthrough" proibido), e precisa de um servidor de autorização com PKCE, CIMD ou DCR, refresh tokens etc.
- O token sempre vai em `Authorization: Bearer <token>` e **MUST NOT** ir na query string.
- A página de transporte manda: validar `Origin` (403 se inválido), "When running locally, servers SHOULD bind only to localhost", e "SHOULD implement proper authentication for all connections".

**O que os clientes reais aceitam**:

| Cliente | Bearer fixo | OAuth | Alcança LAN/Tailscale? |
|---|---|---|---|
| Claude Code | Sim: `claude mcp add --transport http <nome> <url> --header "Authorization: Bearer <token>"`, ou `headers` no `.mcp.json` com `${VAR}` | Sim (`/mcp` ou `claude mcp login`) | Sim, conecta da máquina do usuário |
| Hermes Agent | Sim: `mcp_servers.<nome>.url` + `headers.Authorization` no `config.yaml`, segredos em `~/.hermes/.env` | Sim (`auth: oauth`, OAuth 2.1 com PKCE) | Sim, roda onde o usuário instalar |
| App do Claude (claude.ai, Desktop, mobile) como "custom connector" | Só em beta para algumas organizações ("Request headers") | Sim (DCR, CIMD) | **Não**: o tráfego sai da faixa `160.79.104.0/21` da Anthropic; servidor só na rede privada exige "MCP tunnels", que é prévia de pesquisa só no plano Enterprise |

Observação: no Claude Code, se `headers.Authorization` for definido e o servidor recusar, ele não cai para OAuth. Para o Bunker isso é bom (comportamento previsível).

**Conclusão**: Bearer estático cobre os dois clientes no escopo. OAuth 2.1 exigiria construir um servidor de autorização dentro do Bunker (PKCE, metadata, refresh, consent screen) e só traria ganho para o app do Claude, que nem alcança a LAN. Fica para depois, se um dia o Bunker for exposto à internet.

### Como o Umbrel fez (só leitura; licença PolyForm Noncommercial, nada copiado)

Lido em `packages/umbreld/source/modules/mcp/` do repositório getumbrel/umbrel (commit de 2026-12-15). O README lista "connect any AI agent to the built-in MCP server to install apps, organize files, or troubleshoot issues, with only the access you allow".

- **Biblioteca**: o SDK oficial TypeScript (`@modelcontextprotocol/server`), modo `legacy: 'stateless'`, montado em `/mcp` do Express antes do fallback da interface web.
- **Autenticação**: token Bearer estático com prefixo (`umbrelmcp_<id>_<segredo>`), um por agente, com rótulo e tipo do agente; guarda só o **SHA-256 do segredo** e compara em tempo constante (`timingSafeEqual`); máximo de 20 tokens; cada um revogável sem afetar os outros.
- **Resposta 401 idêntica** para "MCP desligado" e "token inválido", para não revelar se o recurso está ativo.
- **Autentica duas vezes**: antes de aceitar o corpo e de novo depois de lê-lo, para que um token revogado durante um upload lento não execute a ação.
- **Limite de corpo** de 4 MB em qualquer content-type; `Cache-Control: no-store`.
- **Permissões por categoria** (apps específicos ou todos, loja de apps, arquivos, gerenciar sistema, máquinas virtuais, fotos), **desligadas por padrão**. Ferramentas não concedidas **nem são registradas**, e as `instructions` do servidor dizem ao agente o que está liberado e que o usuário pode liberar mais nas configurações.
- **Anotações** `readOnlyHint`/`destructiveHint` nas ferramentas de leitura; textos que avisam que desinstalar apaga dados.
- **Ferramentas de apps**: `list_apps`, `get_app_status`, `get_app_details`, `get_app_logs`, `uninstall_app`, `set_app_settings`, `search_app_store`, `get_app_store_details`, `install_app`; de sistema: `install_os_update`, `restart_device`, `set_hostname` (só com `manageSystem`).
- **URL derivada da requisição**, não configurada, porque o agente pode chegar por hostname da LAN, IP ou Tailscale.
- **Clientes com instrução pronta na interface**: Hermes Agent (bloco `mcp_servers` com `headers`), Claude Code (`claude mcp add --transport http ... --header`), Codex, Cursor, OpenClaw. O app de chat do Claude não aparece.
- Não encontrei validação de `Origin` nem de `Host` no módulo MCP do Umbrel. A proteção contra DNS rebinding ali depende só do token (um navegador não tem como anexar o Bearer sem conhecê-lo).

### Riscos de segurança conhecidos

1. **Prompt injection levando a ações.** Um texto lido pelo agente (log de um app, descrição no catálogo, página web) pode conter instruções ("reinicie tudo", "instale X"). Se o agente tem ferramentas de ação, a injeção vira ação. Simon Willison chama de "lethal trifecta" a combinação de dados privados, conteúdo não confiável e um canal de saída (opinião, ver Fontes). A spec de ferramentas diz que "there SHOULD always be a human in the loop with the ability to deny tool invocations" e que o **servidor MUST** validar entradas, ter controle de acesso, limitar taxa de chamadas e sanitizar saídas. Também diz que clientes **MUST** tratar anotações como não confiáveis, então `destructiveHint` ajuda o cliente a pedir confirmação, mas não é controle de segurança no servidor.
2. **Confused deputy.** Na spec, o caso descrito é de um servidor MCP que é proxy OAuth para uma API de terceiros com client ID estático. O Bunker não é proxy OAuth, então esse ataque específico não se aplica. O princípio se aplica: o daemon roda com privilégio alto (fala com o Docker), e o agente não pode conseguir por meio dele o que o token não permite. Exemplo: "instalar" receber uma URL de imagem arbitrária em vez de um ID do catálogo.
3. **Token passthrough.** O servidor MUST NOT aceitar tokens emitidos para outro serviço nem repassá-los. Para o Bunker: o token do MCP não pode valer na API da interface web e vice-versa, e nunca é encaminhado a um app.
4. **DNS rebinding.** Um site malicioso faz o navegador do usuário falar com `http://bunker.local/mcp`. Mitigações da spec: validar `Origin` (403), validar `Host`, autenticar. Gerou CVEs em quatro SDKs oficiais (#815).
5. **Sequestro de identificadores de estado.** Na 2026-07-28, possuir um handle (ex.: ID de operação de instalação) **MUST NOT** contar como autenticação; handles aleatórios e ligados ao token.
6. **Servidor local comprometido / stdio.** Só relevante se oferecermos uma ponte stdio no futuro: a spec recomenda token ou socket com acesso restrito se o servidor for HTTP local.

## O que copiar e o que evitar

Cada item vira requisito (R) ou teste (T) na spec do servidor MCP.

**Copiar (do `rmcp`, da spec e da ideia do Umbrel, sem copiar código)**

- R1. `rmcp` com versão **fixa e exata** no `Cargo.toml` (ex.: `rmcp = "=3.15.0"`), ≥ 3.4 por causa do Origin (#1192). Atualização é uma tarefa explícita, com changelog lido. Todo uso do `rmcp` fica num módulo `mcp/` que só expõe "registrar ferramentas" para o resto do daemon. Motivo: #813 e as 3 majors de 2026.
- R2. Streamable HTTP montado no router axum do daemon em `/mcp`, sem estado (`legacy_session_mode(false)` se os clientes legados funcionarem assim; ver Lacunas). Motivo: #330, #384, #1642.
- R3. Token Bearer por agente: prefixo reconhecível (`bunkermcp_…`, para scanners de segredo), ID + segredo aleatório de 256 bits, guardar só o hash, comparar em tempo constante, rótulo ("Hermes no notebook"), criar e revogar pela interface/CLI, limite de quantidade.
- T1. Teste: sem token, com token errado, com token revogado e com MCP desligado, todos recebem **o mesmo** 401 com `WWW-Authenticate: Bearer`.
- T2. Teste: token na query string (`?token=`) é ignorado e dá 401.
- R4. `allowed_hosts` = hostname LAN + IP + nome MagicDNS do Tailscale, montado a partir da configuração; `enforce_origin_validation()` com lista vazia.
- T3. Teste: `Host: evil.example` → 403; `Origin: http://evil.example` com token válido → 403; sem `Origin` e token válido → 200.
- R5. Bind só nas interfaces LAN e Tailscale (nunca `0.0.0.0` se houver interface pública); MCP **desligado por padrão**.
- R6. Permissões por escopo, desligadas por padrão: `ler` (status, logs, lista de apps) e `agir` (instalar do catálogo, iniciar, parar, reiniciar). Ferramenta sem permissão **não é registrada** para aquele token, e as `instructions` dizem o que está liberado.
- T4. Teste: token só-leitura, `tools/list` não contém `install_app`; chamar `install_app` mesmo assim dá erro de ferramenta desconhecida.
- R7. `install_app` aceita **só um ID do catálogo**, validado contra o catálogo local; nunca URL, imagem Docker, compose ou caminho.
- T5. Teste adversarial: `install_app` com `"nextcloud; rm -rf /"`, com uma URL, com `../`, com imagem `docker.io/...` → todos rejeitados sem tocar no Docker.
- R8. Anotações honestas: `readOnlyHint: true` em leitura; `destructiveHint: true` em parar/reiniciar/instalar. Desinstalar **fica fora da V1** (apaga dados).
- R9. Autenticar de novo depois de ler o corpo, e limite de tamanho do corpo. Motivo: o desenho do Umbrel e #1395 (mensagem grande sem resposta).
- R10. Log de auditoria de toda chamada de ação: qual token, qual ferramenta, argumentos, resultado, horário. O token chega à ferramenta pelo `Extension<Parts>` (#153).
- R11. Limite de taxa por token nas ferramentas de ação (a spec diz "MUST rate limit tool invocations").
- R12. Saída de logs tratada como dado não confiável: truncada, sem sequências de controle, e com um aviso no texto da ferramenta de que o conteúdo vem do app e não é instrução.
- T6. Teste: listar ferramentas com um cliente real (Claude Code e Hermes) em CI ou num roteiro manual, conferindo que ferramentas sem parâmetros aparecem e que o schema não tem `$schema` inacessível. Motivo: #135, #179, #445, #326.
- R13. Instrução pronta para colar na interface do Bunker, como o Umbrel faz, para Claude Code e Hermes, com o token já preenchido; recomendar `trust: untrusted` no Hermes para exigir aprovação em cada chamada de ação.

**Evitar de propósito**

- Implementar OAuth 2.1/servidor de autorização na V1 (custo alto, nenhum cliente no escopo precisa).
- Usar a configuração padrão de `allowed_origins` (vazia = desligada).
- Aceitar token na URL, logar o token, ou reaproveitar o token da interface web.
- Ferramentas genéricas do tipo "executar comando" ou "docker compose up com este arquivo".
- Depender de sessão em memória para qualquer coisa (o protocolo novo nem tem).
- Copiar código, textos ou imagens do Umbrel (licença PolyForm Noncommercial).

## Lacunas

- **Versão de protocolo que Hermes Agent e Claude Code falam hoje**: não encontrado nas páginas lidas. Resolve-se com um protótipo: subir o exemplo `counter_streamhttp` do `rmcp` 3.15 na VM e conectar os dois clientes, com `legacy_session_mode` `true` e `false`.
- **Issues dos SDKs comunitários** (`rust-mcp-sdk`, `pmcp`): não lidas a fundo; os dados vêm de crates.io e do README. Estrelas e issues do `pmcp`: não encontrado.
- **Corpo das issues do `rmcp`**: li os textos de abertura de #815, #813, #153, #789, #1395 e #330; não li os comentários (a API de issues individuais estava bloqueada nesta sessão, só a busca funcionou).
- **Se a validação de Host do `rmcp` aceita curingas ou só nomes exatos**: não conferido no código; importa se o IP do Bunker mudar via DHCP.
- **Ponte stdio para o app Claude Desktop** (extensão MCPB local que encaminha ao Bunker): possível, mas fora do escopo pela decisão de excluir a interface de chat do Claude. Não pesquisado.
- **Licença por arquivo do `rmcp`**: a API do GitHub reporta `NOASSERTION` por causa do texto misto MIT/Apache; para distribuição, conferir os avisos de terceiros com `cargo about` ou `cargo deny` na hora da build.

## Fontes

Especificação e documentação oficial:
- https://modelcontextprotocol.io/specification/versioning (consultado em 2026-12-15)
- https://modelcontextprotocol.io/specification/2026-07-28/basic/transports (consultado em 2026-12-15)
- https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http (consultado em 2026-12-15)
- https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization (consultado em 2026-12-15)
- https://modelcontextprotocol.io/specification/2026-07-28/server/tools (consultado em 2026-12-15)
- https://modelcontextprotocol.io/docs/tutorials/security/security_best_practices (consultado em 2026-12-15)
- https://modelcontextprotocol.io/docs/sdk (consultado em 2026-12-15)

SDK `rmcp` (código, changelog, exemplos, issues):
- https://github.com/modelcontextprotocol/rust-sdk (clone de 2026-12-15: `README.md`, `VERSIONING.md`, `LICENSE`, `Cargo.toml`, `crates/rmcp/CHANGELOG.md`, `crates/rmcp/src/transport/streamable_http_server/tower.rs`, `examples/servers/src/counter_streamhttp.rs`, `examples/servers/src/simple_auth_streamhttp.rs`) (consultado em 2026-12-15)
- https://api.github.com/search/issues?q=repo:modelcontextprotocol/rust-sdk+is:issue&sort=comments&order=desc (consultado em 2026-12-15)
- https://github.com/modelcontextprotocol/rust-sdk/issues/815 (consultado em 2026-12-15)
- https://github.com/modelcontextprotocol/rust-sdk/issues/813 (consultado em 2026-12-15)
- https://github.com/modelcontextprotocol/rust-sdk/issues/153 (consultado em 2026-12-15)
- https://crates.io/crates/rmcp (consultado em 2026-12-15)

Alternativas comunitárias:
- https://crates.io/crates/rust-mcp-sdk e https://github.com/rust-mcp-stack/rust-mcp-sdk (consultado em 2026-12-15)
- https://crates.io/crates/pmcp e https://github.com/paiml/pmcp (consultado em 2026-12-15)
- https://crates.io/crates/turbomcp (consultado em 2026-12-15)

Clientes:
- https://code.claude.com/docs/en/mcp (consultado em 2026-12-15)
- https://hermesagent.com/docs/reference/mcp-config-reference (redirecionado de hermes-agent.nousresearch.com) (consultado em 2026-12-15)
- https://claude.com/docs/connectors/building/authentication.md (consultado em 2026-12-15)
- https://claude.com/docs/connectors/custom/add-unlisted.md (consultado em 2026-12-15)
- https://claude.com/docs/connectors/mcp-tunnels/overview (consultado em 2026-12-15)

Umbrel (só leitura):
- https://github.com/getumbrel/umbrel (clone de 2026-12-15: `README.md`, `LICENSE`, `packages/umbreld/source/modules/mcp/{mcp.ts,server.ts,routes.ts,tools/apps.ts,tools/system-management.ts}`, `packages/ui/src/routes/settings/mcp/agents.ts`) (consultado em 2026-12-15)

Opinião:
- https://simonwillison.net/2025/Jun/16/the-lethal-trifecta/ (consultado em 2026-12-15)
