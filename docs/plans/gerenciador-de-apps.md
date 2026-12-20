# Plano: Gerenciador de apps (marco 1)

- Spec: [gerenciador-de-apps](../specs/gerenciador-de-apps.md)
- Data: 2026-12-15
- Execução: sequencial, uma fatia por vez (decisão de planejamento: projeto de aprendizado, fatias dependentes em cadeia).

## Riscos e incógnitas
- O ambiente de trabalho do agente tem Rust 1.97, mas não tem daemon Docker: testes com Docker real (`cargo test -- --ignored`) rodam na VM `ubuntu-server`, pelo usuário ou por acesso que ele conceder.
- Tailscale Services exige passos manuais no painel (decisão 0006): risco de fricção, por isso a fatia vem cedo (T04).
- Formato do arquivo de estado precisa sobreviver a rollback do SO (decisão 0003): versionado desde a primeira escrita.

## Pré-requisitos do usuário
- Repositório `bunker` no GitHub (antes do primeiro push, no fim da T01).
- Na VM: Docker Engine + Compose v2, Tailscale ≥ 1.86 logado, máquina com tag, HTTPS ligado no tailnet (antes da T03/T04).
- Imagem do Escuta publicada no GHCR (antes da T09).

## T01: Esqueleto que atravessa tudo
**Entrega:** `bunker versao` (CLI) chama o `bunkerd` pela API local e mostra a versão dos dois.
**Bloqueada por:** nenhuma
**Delegação:** nenhum.
**Critérios de aceite:**
- [ ] Workspace Rust com biblioteca, `bunkerd` e `bunker`; licença Apache-2.0; README curto.
- [ ] `bunkerd` escuta só em `127.0.0.1` e responde `GET /saude` e `GET /versao`.
- [ ] CI no GitHub roda fmt, clippy (`-D warnings`) e testes.
**Verificação:** teste de integração que sobe o router axum em memória e chama `/versao`; teste que confere o endereço de escuta; CI verde.
**Segurança:** fronteira de rede — teste de que não escuta fora de `127.0.0.1`.

## T02: Manifesto, validador e catálogo
**Entrega:** `bunker apps catalogo` lista Escuta, Vaultwarden e Home Assistant, lidos e validados do catálogo.
**Bloqueada por:** T01
**Delegação:** Haiku escreve os casos repetitivos da tabela de manifestos adversariais, a partir da lista de regras já definida na spec.
**Critérios de aceite:**
- [ ] Formato do manifesto (TOML + compose) documentado.
- [ ] Validador puro aplica todas as regras da seção Segurança da spec.
- [ ] Manifesto inválido no catálogo não derruba o `bunkerd`: é omitido e logado.
- [ ] Os três manifestos reais passam; Home Assistant declara "rede do host".
**Verificação:** testes de unidade em tabela (válidos e adversariais: socket do Docker, privileged, `..`, caminho absoluto, host network sem permissão, ID inválido); teste de API do catálogo. Link simbólico na pasta de dados do app só existe na instalação: passou para a T03 (decisão 0007).
**Segurança:** entrada não confiável (manifesto) — tabela adversarial.

## T03: Instalar e remover de ponta a ponta (fatia mais arriscada)
**Entrega:** `bunker apps instalar <id>` sobe o app com `docker compose`; `bunker apps remover <id>` desfaz.
**Bloqueada por:** T02
**Delegação:** nenhum.
**Critérios de aceite:**
- [ ] Trait de executor de comandos; versão real (subprocesso, argumentos em lista, projeto `bunker-<id>`) e versão falsa que grava comandos.
- [ ] Pasta de dados `<raiz>/apps/<id>/` criada; arquivo de estado versionado.
- [ ] Falha no meio da instalação desfaz o que foi feito e devolve o motivo em português.
- [ ] Trava por app: segundo comando no mesmo app recebe "ocupado".
- [ ] Recusa instalar se algum caminho dentro de `<raiz>/apps/<id>/` for link simbólico; sempre passa `--project-name bunker-<id>` (sobrepõe o `name` do compose).
**Verificação:** testes com executor falso (sucesso, falha de pull, porta ocupada, concorrência); teste `--ignored` na VM com um app de teste mínimo.
**Segurança:** subprocesso — teste de que IDs e caminhos nunca chegam a um shell; ID fora do catálogo recusado.

## T04: HTTPS por app no Tailscale
**Entrega:** ao instalar, o app ganha `https://<id>.<tailnet>.ts.net`; ao remover, o endereço sai.
**Bloqueada por:** T03
**Delegação:** nenhum.
**Critérios de aceite:**
- [ ] `tailscale serve --service=svc:<id> --https=443 127.0.0.1:<porta>` aplicado e desfeito pelo executor.
- [ ] Sem Service aprovado, o estado mostra "aguardando Tailscale" e o passo a passo do painel.
- [ ] Diagnóstico avisa se a máquina não tem tag.
**Verificação:** testes com executor falso; na VM, abrir o endereço de um app de teste pelo celular.
**Segurança:** só a porta declarada no manifesto é publicada; teste.

## T05: Estado, iniciar, parar e reiniciar
**Entrega:** `bunker apps` mostra os instalados com estado real (rodando, parado, com problema, instalando, aguardando Tailscale); `iniciar`, `parar`, `reiniciar` funcionam.
**Bloqueada por:** T04
**Delegação:** nenhum.
**Critérios de aceite:**
- [ ] Estado vem do Docker via bollard (rótulo do projeto Compose), nunca do texto do `compose ps`.
- [ ] App que reinicia em laço aparece "com problema" com o último erro do log.
**Verificação:** testes com mock do bollard; teste `--ignored` na VM.
**Segurança:** não toca fronteira nova.

## T06: Logs
**Entrega:** `bunker apps logs <id>` mostra as últimas linhas; `--seguir` acompanha ao vivo.
**Bloqueada por:** T05
**Delegação:** nenhum.
**Critérios de aceite:**
- [ ] Endpoint de logs com limite de linhas e fluxo ao vivo que encerra quando o cliente sai.
**Verificação:** teste com mock do bollard (fluxo e encerramento); manual na VM.
**Segurança:** limite de linhas e de conexões simultâneas; teste.

## T07: Atualizar app
**Entrega:** `bunker apps` avisa versão nova no catálogo; `bunker apps atualizar <id>` aplica.
**Bloqueada por:** T05
**Delegação:** nenhum.
**Critérios de aceite:**
- [x] Atualização que falha volta à versão anterior do manifesto e deixa o app rodando.
**Verificação:** testes com executor falso (sucesso e falha); teste `--ignored` na VM com duas versões do app de teste.
**Segurança:** novo manifesto passa pelo validador antes de qualquer comando; teste.

**Feito (2026-12-20):** o validador roda quando o catálogo é carregado, antes de qualquer comando; um manifesto recusado nem chega a `atualizar` (testes de T02). Uma segunda validação dentro de `atualizar` ficaria sem caminho para testar e foi retirada. Se a volta à versão anterior também falhar, o erro diz que o app pode estar parado, em vez de prometer que continua rodando.

## T08: Remover com escolha de dados e aviso de permissões
**Entrega:** remover pergunta se apaga os dados; instalar um app com permissão especial exige confirmação explícita.
**Bloqueada por:** T05
**Delegação:** nenhum.
**Critérios de aceite:**
- [x] Sem confirmação, os dados ficam; apagar exige flag explícita.
- [x] Instalar Home Assistant sem confirmar a "rede do host" é recusado.
**Verificação:** testes de API; manual na VM.
**Segurança:** apagar dados só dentro de `<raiz>/apps/<id>/`; teste com `..` e link simbólico.

**Feito (2026-12-20):** `Pastas::apagar` agora recebe caminho relativo, recusa `..` e caminhos absolutos e confere cada pasta do caminho (antes conferia só a última, com `starts_with`, que compara texto). A parte "manual na VM" fica para a T09, com o Home Assistant de verdade.

## T09: Bunker como serviço na VM e aceite do marco
**Entrega:** `bunkerd` instalado como serviço systemd na VM; os três apps reais cumprem os critérios de sucesso 1–7 da spec.
**Bloqueada por:** T06, T07, T08
**Delegação:** Haiku resume logs longos da VM e devolve só erros, se houver.
**Critérios de aceite:**
- [ ] Critérios de sucesso 1–8 da spec, um a um, com evidência.
- [ ] Reiniciar a VM mantém os apps no estado anterior.
**Verificação:** roteiro de aceite executado na VM; checklist com evidência anexada.
**Segurança:** revisão de segurança do marco (skill `seguranca`) antes de fechar.
