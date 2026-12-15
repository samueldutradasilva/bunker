# Biblioteca de interface web em Rust/WebAssembly para o Bunker

- Data: 2026-12-15
- Pergunta: Qual biblioteca usar para a interface web do Bunker, escrita em Rust e compilada para WebAssembly? Decide entre Leptos e Dioxus (Yew e Sycamore entram só como referência). A interface terá login, painel com métricas em tempo real (CPU/RAM/disco via WebSocket ou SSE), catálogo de apps, logs ao vivo de contêineres e, depois, console de VM no navegador (noVNC via interop com JS).
- Alimenta: decisão 0002

## Resumo

Recomendação: **Leptos 0.8, em modo CSR (SPA compilada com Trunk), servida como arquivos estáticos pelo axum**, conversando com o backend por uma API HTTP + WebSocket/SSE própria do Bunker. Migrar para Leptos 0.9 quando sair a versão estável (está em RC desde 2026-10-31).

Por quê, em uma linha cada:
- Menor `.wasm` no único benchmark reproduzível encontrado (js-framework-benchmark): ~49 KB brotli para Leptos contra ~115 KB para Dioxus.
- Menos bugs abertos (73 issues abertas no Leptos contra 697 no Dioxus, que também cobre desktop e mobile) e API mais estável: as notas de 0.8 e 0.9 dizem que as quebras "não devem afetar o código do usuário" de forma significativa; o Dioxus teve quebras em toda versão de 0.4 a 0.7 e o ciclo 0.8 (alpha) traz mais.
- O livro oficial do Leptos começa justamente por CSR com Trunk, que é o caminho mais simples para quem tem experiência mínima em Rust, e evita a classe inteira de bugs de hidratação (que aparece nas issues dos dois projetos).
- Uma API HTTP/WebSocket separada é necessária de qualquer jeito (servidor MCP, CLI), então a interface fica como uma camada fina e trocável.

Risco principal: em maio de 2026 o criador do Leptos declarou o projeto "feature-complete" e em manutenção leve (issue #4707). Os dados de 2026 mostram o projeto vivo (447 commits desde junho, um segundo mantenedor muito ativo, 0.9 em RC), mas o Dioxus tem empresa e financiamento por trás. Se o critério "quem vai estar mantendo isto em 2029" pesar mais que tamanho e estabilidade, Dioxus 0.7 em modo web é a segunda opção razoável.

Confiança: **média**. Os números de tamanho vêm de um benchmark com versões um pouco antigas (Leptos 0.7.0, Dioxus 0.7.2), e não testamos noVNC/xterm.js em nenhum dos dois. Um protótipo de um dia (ver "Lacunas") subiria a confiança para alta.

## Alternativas

| | Leptos | Dioxus | Yew | Sycamore |
|---|---|---|---|---|
| Faz bem | Integração direta com axum (`leptos_axum`); `.wasm` pequeno (~49 KB brotli no benchmark); reatividade fina (signals) rápida; livro oficial completo, com capítulos de JS interop, SSR, deploy e tamanho do binário; WebSocket via server functions desde 0.8; `leptos-use` traz `use_websocket` com reconexão automática | Projeto com empresa e financiamento; comunidade maior (≈40 mil estrelas); server functions reconstruídas sobre axum na 0.7, com WebSocket, SSE e streaming de arquivos nativos; hot-patch de código Rust (`dx serve`); `document::eval` para chamar JS | Projeto antigo e conhecido (≈33 mil estrelas); 0.22 e 0.23 lançadas em 2025-12 e 2026-03 | API parecida com Leptos e `.wasm` pequeno (~47 KB brotli) |
| Falha em | Criador em "manutenção leve" desde 2026-05 (#4707); bugs de hidratação e SSR em casos de borda (#3997, #3280, #4977); integração com bibliotecas JS que mexem no DOM pede cuidado (#1555); contexto do axum não chega ao Leptos em alguns cenários (#3675) | Quebras de API a cada versão menor (guias de migração 0.4→0.5→0.6→0.7; 0.8 alpha renomeia crates e variáveis de ambiente); `.wasm` ~2,3x maior; 697 issues abertas (333 marcadas como bug); hidratação falha com roteador axum customizado (#5411); versões de CLI e biblioteca precisam bater (#3550); foco dividido entre web, desktop, mobile e renderizador nativo | Mais lento que os outros no benchmark (criar 1.000 linhas: 30,8 ms contra ~24 ms); intervalo de 2 anos entre 0.21 e 0.22; menos downloads recentes (≈0,49 milhão contra 2,5 milhões do Leptos) | Comunidade pequena (≈3,4 mil estrelas, 25 mil downloads recentes); 57 commits em 2026; sem integração pronta com axum |
| Licença e manutenção | MIT. 0.8.23 em 2026-10-31; 0.9.0-rc2 em 2026-12-04; 755 commits em 2026 no branch principal (gbj 286, sabify 268) | Apache-2.0 (o repositório informa Apache-2.0; o site promete nunca trocar a licença). 0.7.12 (CLI) em 2026-12-10; 0.8.0-alpha.4 em 2026-11-27; 285 commits em 2026 (o projeto faz squash dos PRs, então o número não é comparável ao do Leptos) | Apache-2.0. 0.23.0 em 2026-03-10; 150 commits em 2026 | MIT. 0.9.4 em 2026-10-06; 0.10.0-beta.1 em 2026-11-09 |

Yew e Sycamore não são candidatos sérios para o Bunker em 2026: Yew é mais lento e não tem nada que os outros dois não façam melhor; Sycamore tem comunidade pequena demais para quem vai depender de tutoriais e de respostas a dúvidas.

## Detalhes por alternativa

### Leptos

**Integração com axum.** Há um crate oficial, `leptos_axum` (0.8.10 estável, 0.9.0-rc2), e o `cargo-leptos` (0.3.13, 2026-11-30) para SSR com hidratação. A 0.8 trouxe suporte a axum 0.8 e WebSockets em server functions: a nota de versão diz que é possível "chamar server functions usando o trait `Stream` padrão do Rust", com as mensagens indo por websocket. Para o Bunker, a recomendação é **não** usar SSR/hidratação no começo: o livro oficial diz que CSR com Trunk é "uma ótima opção se você só quer um site rápido com Leptos, ou trabalhar com um servidor ou API já existente", e a Parte 1 do livro é toda em CSR. O axum serve o resultado do `trunk build --release` como arquivos estáticos.

**Tamanho do `.wasm`.** No js-framework-benchmark (resultados do repositório em 2026-12-15): Leptos 0.7.0 com 189,6 KB sem compressão e 48,8 KB brotli; primeira pintura em 232 ms. O livro tem um capítulo inteiro de otimização (perfil `opt-level = 'z'`, `lto`, `codegen-units = 1`, evitar `regex`, que "adiciona cerca de 500 KB", e divisão de código com `#[lazy]`).

**Estabilidade da API.** A grande quebra foi 0.6→0.7 (reescrita do sistema de renderização). De 0.7 para 0.8 a nota diz que as mudanças "são tecnicamente semver-breaking mas não devem afetar significativamente o código do usuário". A 0.9 beta repete: "não pretende exigir migração significativa"; a maior mudança é que signals deixam de implementar `Fn()` diretamente no nightly.

**Documentação.** Livro oficial (book.leptos.dev) com capítulos de componentes, reatividade, roteamento, testes, "Integrando com JavaScript: wasm-bindgen, web_sys e HtmlElement", SSR, server functions, deploy e tamanho do binário.

**Interop com JS (noVNC, xterm.js).** Via `wasm-bindgen` + `NodeRef`. O livro avisa que bibliotecas que manipulam o DOM precisam de cuidado porque "o Leptos e a biblioteca podem cada um se considerar a fonte da verdade", e recomenda separar responsabilidades. Também avisa que o `NodeRef` fica vazio até o elemento existir. Dor relacionada: #1555 (42 comentários, fechada) pedia como limpar listeners globais ao desmontar componentes, "muito importante para bibliotecas JS de terceiros".

**Tempo real.** Server functions com WebSocket (0.8); `leptos-use` 0.20.0 tem `use_websocket` com heartbeat e reconexão automática (padrão de 3.000 ms) e um `use_event_source` para SSE (a página existe no índice, não li o conteúdo). Dores: #3865 (WebSockets não fechavam direito na 0.8, fechada), #4030 (websockets falhavam com estado do app, fechada).

**Manutenção.** Issue #4707 (2026-05-08, aberta): "o Leptos não está abandonado, mas será mantido de forma leve daqui em diante. Considero-o completo." O autor pede mais mantenedores. Na prática, depois disso: 447 commits entre junho e dezembro, a 0.9 andou de alpha para RC2, e um segundo contribuidor (sabify) fez 268 commits em 2026. É o ponto mais fraco do Leptos.

**Dores agrupadas (issues mais comentadas):**
- SSR e hidratação: #3997 (NaN em server function quebra a hidratação), #3280 (recursos bloqueantes viram streaming), #3832 (erro 500 em SSR), #4977 (pânico dentro de `<Suspense>` deixa o HTML pendente para sempre, corrigido), #4903 (Suspense trocado na hidratação, corrigido), #5014 (`SsrMode::PartiallyBlocked` errado com tokio multithread, corrigido).
- Integração com axum: #3675 (contexto fornecido pelo axum não chega, 17 comentários, aberta), #1755 (extractors do axum, fechada), #2112 (pânico sob carga em `ResponseOptions`, fechada).
- Ferramentas e build: #4347 (erro ao carregar rotas lazy, 38 comentários), #1152 (docs de deploy, 34 comentários), #4942 (separar `site_pkg` de `site_root`).
- Roteamento: #2184 (roteamento por hash), #4991 (parâmetros decodificados duas vezes, corrigido).

### Dioxus

**Integração com axum.** A 0.7 (2025-09-08) reconstruiu as server functions "em torno do Axum, com suporte a websockets, códigos de erro e mais"; qualquer handler axum pode virar server function. Também adicionou SSE, formulários tipados, upload multipart, streaming de arquivos e `use_websocket`. Isso é bom para o Bunker no papel. Na prática há atrito ao montar o próprio roteador axum: #5411 (página não hidrata ao usar `dioxus::server::router` com camadas de sessão e autenticação, 12 comentários, aberta), #5394 (pedido para permitir o tipo de estado no roteador), #2933 (componente externo quebra fullstack com Tokio/Axum próprio), #4117 (middleware não roda via `use_server_future`).

**Tamanho do `.wasm`.** No mesmo benchmark: Dioxus 0.7.2 com 419,6 KB sem compressão e 114,9 KB brotli; primeira pintura em 535 ms (mais que o dobro do Leptos). O desempenho de execução é equivalente (criar 1.000 linhas: 23,4 ms contra 24,8 ms do Leptos). A 0.7 oferece divisão do `.wasm` por rota.

**Estabilidade da API.** Há guias de migração para 0.4→0.5, 0.5→0.6 e 0.6→0.7. A 0.7 removeu `dioxus-lib`, passou formulários a enviar por padrão, trocou o codec padrão das server functions para JSON e tirou itens do prelude. O ciclo 0.8 (alpha.0 a alpha.4, maio a novembro de 2026) já lista mais quebras: elementos HTML fora de `dioxus_elements`, crates renomeados, variáveis `DIOXUS_*` viram `DX_*`, `keyboard-types` 0.8. Quem começar em 0.7 agora terá uma migração em 2027.

**Documentação.** Site com Tutorial, Core Concepts, Guides e Migration por versão. A página de interop com JS da 0.7 deu erro ao carregar em 2026-12-15; a API `document::eval` está documentada no docs.rs.

**Interop com JS.** `document::eval` (executa JS e troca mensagens com Rust) e também `wasm-bindgen`/`web-sys`. Dor: #2405 (anexar listeners à `window`, aberta), #2038 (mover infraestrutura de eval para o interpretador base, aberta).

**Ferramentas.** `dx` (dioxus-cli 0.7.12) faz build, serve, hot-patch (Subsecond) e Tailwind automático. Dores: #3550 (atualização falha por versões diferentes de frontend e backend), #3319 (`dx new` falha na 0.6), #1862 (rebuilds longos), #5050 (bundle SSG quebrado), #4977 (servidor devolve HTML no lugar do módulo JS). O `dx` tem telemetria ligada por padrão (opt-out), segundo o anúncio da 0.7.

**Manutenção.** Empresa (Dioxus Labs) financiada por patrocínios corporativos, contratos de suporte, financiamento coletivo e capital de risco, segundo o próprio site. Commits de 2026 concentrados em nicoburns (116, renderizador nativo/Blitz), jkelleyrtp (46) e ealmloff (19). Muita energia vai para desktop, mobile e o renderizador nativo, que o Bunker não usa.

### Yew (referência)

Apache-2.0, 0.23.0 em 2026-03-10, 150 commits em 2026. No benchmark: 56,8 KB brotli, mas o mais lento dos quatro (30,8 ms para 1.000 linhas; 324 ms para 10.000). Dores históricas: issue #2690 ("não consigo seguir o tutorial, Hello World não renderiza"), #1853 (rotas aninhadas). Sem integração oficial com axum equivalente a `leptos_axum`.

### Sycamore (referência)

MIT, 0.9.4 em 2026-10-06 e 0.10.0-beta.1 em 2026-11-09. Benchmark: 47,2 KB brotli (o menor), mas medido numa beta de 2023. A issue aberta mais comentada é justamente #670 ("exemplo de WebSocket"). Comunidade pequena demais para o perfil do dono.

## O que copiar e o que evitar

**Copiar:**
- Do livro do Leptos: o perfil de release para wasm (`opt-level = 'z'`, `lto = true`, `codegen-units = 1`) e servir o `.wasm` comprimido (brotli/gzip) pelo axum.
- Do Dioxus 0.7: a ideia de que o canal de tempo real é parte do contrato da API (WebSocket para logs, SSE para métricas), e não algo improvisado na interface.
- Do `leptos-use`: reconexão automática com intervalo fixo e heartbeat no cliente de WebSocket.

**Evitar de propósito:**
- SSR com hidratação na primeira versão. As issues dos dois projetos mostram que essa é a fonte mais comum de bugs difíceis (Leptos #3997, #3280, #4977; Dioxus #5411, #1841). Uma interface de administração atrás de login não precisa de SEO.
- Acoplar a API do Bunker às server functions do framework. O servidor MCP e uma futura CLI precisam da mesma API; ela deve ser HTTP/WebSocket comum, documentada, testável sem navegador.
- Começar num alpha ou RC (Dioxus 0.8, Leptos 0.9) antes de estabilizar.

**Dores que viram requisito ou teste no Bunker:**
1. *Tamanho do bundle* (diferença de 2,3x no benchmark): teste de CI que falha se o `.wasm` comprimido passar de um limite (ponto de partida: 300 KB brotli; ajustar depois do protótipo).
2. *WebSocket que não fecha* (Leptos #3865): teste de integração que abre e fecha 100 conexões de logs e verifica que o servidor não fica com tarefas ou conexões penduradas.
3. *Reconexão*: teste que derruba o backend com a página aberta e confirma que métricas e logs voltam sozinhos depois que o servidor sobe.
4. *Contexto e autenticação do axum não chegando à interface* (Leptos #3675, Dioxus #5411, #4117): a autenticação fica só nas rotas axum da API; teste que prova que toda rota de API e todo WebSocket recusam requisição sem sessão válida.
5. *Biblioteca JS que manipula o DOM* (Leptos #1555; aviso do livro sobre "fonte da verdade"): o console noVNC e o terminal xterm.js ficam num componente isolado que o framework não re-renderiza; teste que abre e fecha o console 20 vezes e confere que não sobram listeners ou conexões.
6. *Versões de ferramenta desencontradas* (Dioxus #3550): fixar versões de `trunk`/`cargo-leptos`/`dx` e do `wasm-bindgen` no repositório (arquivo `rust-toolchain.toml` e versões travadas no CI).
7. *Servidor devolvendo HTML no lugar de JS/wasm* (Dioxus #4977): teste que confere o `Content-Type` de `.wasm` (`application/wasm`) e `.js` servidos pelo axum.

## Lacunas

- **Tamanho real do `.wasm` com as versões atuais** (Leptos 0.8.23, Dioxus 0.7.12): não encontrado. O benchmark usa Leptos 0.7.0 e Dioxus 0.7.2. Resolveria: compilar o mesmo app mínimo (login + painel com WebSocket) nos dois e medir.
- **noVNC e xterm.js em Leptos ou Dioxus**: nenhum exemplo oficial ou issue específica encontrada. Resolveria: protótipo de um dia embutindo xterm.js via `wasm-bindgen` e `NodeRef`.
- **Data de lançamento estável de Leptos 0.9 e Dioxus 0.8**: não encontrado.
- **Página de interop com JS do Dioxus 0.7**: deu erro ao carregar em 2026-12-15; usei a documentação de `document::eval` no docs.rs só como indício de que a API existe.
- **Conteúdo de `use_event_source` (SSE) no leptos-use**: a página existe no índice, mas não li o conteúdo.
- **Contagem de commits**: veio da busca do GitHub no branch principal. O Dioxus faz squash dos PRs, então os números não são comparáveis entre projetos; servem só para mostrar atividade dentro de cada um. Não consegui ler a API de releases e de contribuidores do GitHub nesta sessão; as datas de versão vieram do crates.io.
- **Sustentabilidade do Leptos depois de #4707**: depende de o segundo mantenedor continuar ativo. Reavaliar em 2027-06 (commits, lançamento da 0.9 estável, tempo de resposta nas issues).

## Fontes

- https://github.com/leptos-rs/leptos/issues/4707 (consultado em 2026-12-15)
- https://github.com/leptos-rs/leptos/issues/4045 (consultado em 2026-12-15)
- https://github.com/leptos-rs/leptos/releases (consultado em 2026-12-15)
- https://github.com/leptos-rs/leptos/releases/tag/v0.8.0 (consultado em 2026-12-15)
- https://book.leptos.dev/ (consultado em 2026-12-15)
- https://book.leptos.dev/getting_started/index.html (consultado em 2026-12-15)
- https://book.leptos.dev/web_sys.html (consultado em 2026-12-15)
- https://book.leptos.dev/deployment/binary_size.html (consultado em 2026-12-15)
- https://leptos-use.rs/network/use_websocket.html (consultado em 2026-12-15)
- https://dioxuslabs.com/blog/release-070 (consultado em 2026-12-15)
- https://dioxuslabs.com/learn/0.7/ (consultado em 2026-12-15)
- https://dioxuslabs.com/learn/0.7/migration/ (consultado em 2026-12-15)
- https://dioxuslabs.com/learn/0.7/migration/to_07 (consultado em 2026-12-15)
- https://github.com/DioxusLabs/dioxus/releases (consultado em 2026-12-15)
- https://docs.rs/dioxus/0.7.9/dioxus/prelude/document/struct.Eval.html (consultado em 2026-12-15)
- https://github.com/DioxusLabs/dioxus/issues/5411 (consultado em 2026-12-15)
- https://raw.githubusercontent.com/krausest/js-framework-benchmark/master/webdriver-ts-results/src/results.ts (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/leptos (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/dioxus (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/yew (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/sycamore (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/cargo-leptos (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/dioxus-cli (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/trunk (consultado em 2026-12-15)
- Busca de issues e commits do GitHub (api.github.com/search/issues e /search/commits) para leptos-rs/leptos, DioxusLabs/dioxus, yewstack/yew e sycamore-rs/sycamore: issues citadas por número acima (consultado em 2026-12-15)
