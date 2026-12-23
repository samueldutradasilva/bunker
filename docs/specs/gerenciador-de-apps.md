# Spec: Gerenciador de apps (V1, marco 1)

- Status: revisada pelo usuário (P25, P26)
- Data: 2026-12-15

## Problema
O dono quer instalar e manter apps no próprio servidor (Escuta, Vaultwarden, Home Assistant) sem escrever comandos Docker à mão, com os apps acessíveis com HTTPS de qualquer lugar pelo Tailscale, e sem que um app mal descrito ganhe poder sobre o servidor inteiro.

## Solução
Um programa em Rust, o `bunkerd`, roda no servidor e conhece um **catálogo** de apps. Cada app é descrito por um **manifesto**. Pela linha de comando (`bunker`), o dono lista o catálogo, instala, inicia, para, reinicia, atualiza e remove apps, e lê os logs. Cada app instalado ganha um endereço HTTPS no Tailscale. Neste marco ainda não há interface web: ela é o marco 2.

## Histórias de usuário
1. Como dono, quero ver a lista de apps do catálogo, com nome, descrição e versão, para escolher o que instalar.
2. Como dono, quero instalar um app do catálogo com um comando, para não escrever Docker Compose à mão.
3. Como dono, quero ver os apps instalados e o estado de cada um (rodando, parado, com problema, instalando), para saber se está tudo bem.
4. Como dono, quero iniciar, parar e reiniciar um app.
5. Como dono, quero ler os últimos logs de um app e acompanhá-los ao vivo, para entender um problema.
6. Como dono, quero saber quando o catálogo tem versão nova de um app instalado e atualizar com um comando.
7. Como dono, quero remover um app escolhendo se apago ou mantenho os dados dele.
8. Como dono, quero que cada app instalado tenha um endereço HTTPS próprio no Tailscale (ex.: `https://escuta.<tailnet>.ts.net`), para usar o microfone do Escuta e os apps do Bitwarden de fora de casa.
9. Como dono, quero que os dados de cada app fiquem numa pasta própria, previsível, para saber o que copiar num backup manual.
10. Como dono, quero que o Bunker recuse um manifesto que peça poderes perigosos (socket do Docker, modo privilegiado, pastas fora da do app), para que um app não tome conta do servidor.
11. Como dono, quero que um app que precisa de poderes especiais (o Home Assistant precisa da rede do host) declare isso no manifesto e que eu veja o aviso antes de instalar.
12. Como dono, quero que um app que cai seja reiniciado pelo Docker e apareça como "com problema" com o último erro do log.
13. Como dono, quero que uma instalação que falha no meio (imagem não baixa, porta ocupada, disco cheio) não deixe lixo e me diga o motivo em português.
14. Como dono, quero que o `bunkerd` volte a funcionar sozinho depois de reiniciar o servidor, com os apps no mesmo estado de antes.
15. Como dono, quero que dois comandos no mesmo app ao mesmo tempo não se atropelem (ex.: parar durante a instalação).
16. Como dono, quero que nada do Bunker fique exposto fora do servidor neste marco, exceto os apps pelo Tailscale.

## Decisões de implementação
- **Workspace Rust com três partes:** uma biblioteca com a lógica (catálogo, manifesto, validação, orquestração), o daemon `bunkerd` (API HTTP com axum) e a CLI `bunker` (cliente fino da API, com clap).
- **API HTTP local** (JSON). Desde a decisão 0015, num socket Unix; o texto a seguir é o do marco 1, em que ela escutava só em `127.0.0.1`. Sem login: só quem já está no servidor (SSH) consegue chamar. Login e acesso remoto entram no marco 2. Recursos: catálogo, apps instalados, ações por app (instalar, iniciar, parar, reiniciar, atualizar, remover), logs (incluindo fluxo ao vivo).
- **Manifesto** = um arquivo de metadados (TOML: id, nome, descrição, versão, porta web principal, permissões especiais declaradas) + um `docker-compose.yml`. O catálogo é uma pasta de manifestos distribuída junto com o `bunkerd`; atualizar o catálogo = atualizar o Bunker.
- **Validação do manifesto** é uma função pura: recebe o manifesto, devolve aceito ou a lista de violações. Regras na seção Segurança.
- **Execução** (decisão 0004): ações via `docker compose` como subprocesso com projeto `bunker-<app>`, por trás de um trait de "executor de comandos" que tem uma versão falsa para testes. Leitura de estado, logs e eventos via bollard, filtrando pelo rótulo do projeto Compose.
- **Estado** dos apps instalados guardado em arquivo no diretório de dados do Bunker (formato decidido no plano; precisa continuar legível por versões anteriores, por causa do rollback da 0003). O estado real dos contêineres vem sempre do Docker, não do arquivo.
- **Dados dos apps** em `<raiz-de-dados>/apps/<id>/`; o manifesto só pode montar subpastas dessa pasta.
- **Uma operação por app por vez:** uma trava por app; um segundo comando recebe "ocupado".
- **HTTPS dos apps** (decisão 0006): cada app vira um Tailscale Service com nome próprio (`https://<app>.<tailnet>.ts.net`). O `bunkerd` roda `tailscale serve --service=svc:<app> --https=443 127.0.0.1:<porta>` ao instalar e desfaz ao remover. Definir o Service e aprovar o host no painel do Tailscale é feito pelo dono neste marco; o `bunkerd` mostra o passo a passo. Neste marco, o Tailscale é instalado à mão na VM de testes.

## Stack e comandos
- Rust estável (edição 2024), tokio, axum, bollard, serde, toml, clap, tracing.
- Docker Engine e plugin Compose v2 instalados no servidor; Tailscale v1.86 ou mais novo, logado, com a máquina marcada com uma tag e HTTPS ligado no tailnet.
- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test` (unidade e integração com executor falso; não precisa de Docker)
- `cargo test -- --ignored` (ponta a ponta na VM, com Docker real)
- `cargo run -p bunkerd` / `cargo run -p bunker -- apps`

## Testes
- **Seam 1 — validação do manifesto (função pura):** tabela de manifestos válidos e adversariais.
- **Seam 2 — API HTTP do `bunkerd` com executor falso e mock do bollard:** cada história acima, incluindo erros (falha no meio da instalação, comando concorrente, app inexistente).
- **Seam 3 — ponta a ponta na VM com Docker real:** instalar, parar, iniciar, atualizar e remover um app de teste mínimo, depois o Escuta; reiniciar o `bunkerd` e conferir o estado.
- Não analisar texto de `docker compose ps` (compose #11784).

## Segurança
- **Ativo principal:** o servidor inteiro. Controlar o Docker equivale a ser administrador.
- **Entradas não confiáveis:** manifestos (mesmo os do catálogo são tratados como não confiáveis), IDs de app vindos da API, nomes e caminhos.
- **Regras do validador, cada uma com teste adversarial:**
  - recusar montagem de `/var/run/docker.sock` ou qualquer socket do Docker;
  - recusar `privileged: true`, `cap_add` fora de uma lista permitida, `pid: host`, `ipc: host`, `devices`, `security_opt` que desliga proteções;
  - recusar volumes fora de `<raiz-de-dados>/apps/<id>/`, incluindo truques com `..`, links simbólicos e caminhos absolutos;
  - `network_mode: host` só se o manifesto declarar a permissão "rede do host" (o aviso aparece antes de instalar);
  - recusar ID de app que não seja `[a-z0-9-]` e que não esteja no catálogo.
- Subprocessos sempre com argumentos em lista, nunca via shell.
- API só em `127.0.0.1`; teste que confere que o `bunkerd` não escuta em outra interface.

## Decisões e pesquisa
- [0001 Escopo da V1](../decisoes/0001-escopo-da-v1.md)
- [0004 Compose + bollard; libvirt](../decisoes/0004-compose-cli-e-libvirt.md)
- [Pesquisa contêineres e VMs](../pesquisa/2026-12-15-conteineres-e-vms.md)

## Fronteiras
- Sempre: rodar fmt, clippy e testes antes de cada commit; explicar cada passo em formato de tutorial.
- Perguntar antes: adicionar dependência fora da lista da stack; mudar o formato do manifesto ou do estado depois de aprovado; qualquer ação na VM `ubuntu-server` do usuário.
- Nunca: copiar código do Umbrel; rodar comandos via shell com texto vindo de manifesto; commitar segredos; apagar dados de app sem o dono pedir.

## Critérios de sucesso
1. Na VM `ubuntu-server`, `bunker apps catalogo` lista Escuta, Vaultwarden e Home Assistant.
2. `bunker apps instalar escuta` deixa o Escuta rodando, acessível em HTTPS pelo Tailscale, com o microfone funcionando no celular.
3. Vaultwarden instalado aceita login pelo app oficial do Bitwarden no celular, via Tailscale.
4. Home Assistant instalado mostra o aviso de "rede do host" antes e funciona depois.
5. Parar, iniciar, reiniciar, atualizar e remover (com e sem apagar dados) funcionam nos três.
6. Depois de reiniciar a VM, os apps voltam ao estado anterior sem intervenção.
7. Todos os manifestos adversariais da tabela de testes são recusados.
8. `cargo test`, `cargo clippy -D warnings` e `cargo fmt --check` passam no CI.

## Fora de escopo
- Interface web e login: marco 2.
- Acesso remoto à API: marco 2.
- Atualização automática: decisão 0001.
- Catálogo baixado da internet separado do Bunker: depois da V1.
- Backups: fora da V1.

## Perguntas resolvidas
1. Endereço HTTPS: um nome por app via Tailscale Services (usuário, 2026-12-15; decisão 0006).
2. Licença: Apache-2.0 (usuário, 2026-12-15; decisão 0006).

## Atualização 2026-12-15 (T01 e T02)
- Dependências adicionadas além da stack: `reqwest` e `thiserror` (T01, aprovadas pelo usuário no merge do PR #1); `yaml_serde` (fork mantido do `serde_yaml`, arquivado), `toml` e, nos testes, `tempfile` (T02).
- O validador passou a usar lista de permitidos (decisão 0007); `labels` não é permitido.
- Portas de apps só em `127.0.0.1`, para que o acesso seja apenas pelo Tailscale.

## Atualização 2026-12-20 (T04)
- O endereço HTTPS não derruba a instalação: sem tag, sem Tailscale ou com o `serve` recusado, o app instala e o estado traz `aviso`.
- "Aguardando Tailscale" = a máquina não aparece em `CapMap."service-host"` para `svc:<id>` depois de 5 conferências (2 s entre elas); o endereço é gravado e o aviso diz o que fazer no painel.
- Remover retira o endereço (`tailscale serve clear svc:<id>`) antes de derrubar os contêineres.

## Atualização 2026-12-20 (T07)
- `GET /apps` traz `versao_disponivel` quando a versão do catálogo é diferente da instalada; `bunker apps` mostra "⬆ versão X disponível".
- `POST /apps/{id}/atualizar` (CLI `bunker apps atualizar <id>`): grava o compose novo, `pull`, `up -d --remove-orphans`, publica o endereço HTTPS e grava a versão. Limpa a marca de "parado pelo dono": atualizar sobe o app.
- Se `pull` ou `up` falham, o compose anterior volta e sobe de novo: erro 502 "a atualização falhou e o app continua na versão X". Se a volta também falha, 502 dizendo que o app pode estar parado. Mesma versão do catálogo: 409.
- Os dados (`<raiz>/apps/<id>`) nunca são tocados pela atualização.

## Atualização 2026-12-20 (T08)
- `POST /apps/{id}/remover` mantém os dados; `?apagar_dados=true` (CLI `--apagar-dados`) apaga `<raiz>/apps/<id>`. Funciona também depois que o app já foi removido. Se a pasta (ou `apps/`) for link simbólico, recusa com 409 e não segue o link.
- `POST /apps/{id}/instalar?permitir=rede-do-host` (CLI `--permitir rede-do-host`): toda permissão que o manifesto pede precisa ser confirmada, ou a instalação é recusada com 403 antes de qualquer comando, explicando o que a permissão faz e o comando exato para confirmar. Nome desconhecido não confirma nada.

## Atualização 2026-12-20 (T09a, decisão 0010)
- Manifesto: campos opcionais `dono_dos_dados` (uid de 1 a 65534) e `segredos` (nomes `A-Z0-9_`, sem repetir, fora do `environment`). Mudança de formato aprovada pelo dono.
- Instalar cria as subpastas de dados com o dono pedido (precisa de `CAP_CHOWN` sem root), gera os segredos que faltam e grava o compose instalado com modo 600.
- `GET /apps/{id}/segredos` e `bunker apps segredo <id>`.
- Apagar os dados retoma a posse dos arquivos do contêiner antes de apagar e apaga os segredos.
