# Como o daemon controla apps em contêineres e máquinas virtuais

- Data: 2026-12-15
- Pergunta: Como o daemon em Rust (tokio/axum) do Bunker deve controlar (1) os apps em contêineres, descritos por manifestos baseados em Docker Compose, e (2) as máquinas virtuais KVM/QEMU (criar a partir de ISO, ligar/desligar, ver a tela no navegador)?
- Alimenta: decisão 0004

## Resumo

**Apps.** Recomendação: chamar o binário `docker compose` como subprocesso para as ações (subir, parar, reiniciar, remover, baixar imagens) e usar a crate `bollard` só para leitura (estado, logs, eventos), filtrando pelo rótulo que o próprio Compose põe nos contêineres. A `bollard` é madura (0.22.0 de 30/11/2026, Apache-2.0), mas fala só a API do Docker Engine e não tem nada de Compose. Reimplementar Compose em Rust significaria cobrir cerca de 87 atributos por serviço da especificação atual. Umbrel e Runtipi fazem exatamente essa combinação (CLI do Compose para agir, cliente da API para ler). Confiança: alta.

**VMs.** Recomendação: libvirt + QEMU/KVM, comandado pelo `virsh` como subprocesso, com o XML do domínio gerado pelo daemon. A tela vai por VNC num socket Unix local, e o daemon faz a ponte websocket (axum) para o socket. O noVNC roda no navegador. É o desenho do Umbrel "Machines" hoje. A crate `virt` (bindings oficiais da libvirt, LGPL-2.1, 0.5.0 de 29/10/2026) fica como melhoria futura. Cloud Hypervisor e Firecracker não servem para a V1 porque não instalam a partir de ISO com tela gráfica. Confiança: média-alta. A parte VNC está confirmada em código vivo (Umbrel, Cockpit), mas não foi testada aqui.

**Segurança.** Quem acessa o socket do Docker tem poder de root ("The `docker` group grants root-level privileges to the user", doc oficial). Então o socket nunca vai para dentro de um app, e o daemon valida cada manifesto antes do `compose up`: sem `privileged`, sem montar `docker.sock` e sem caminhos do host fora da pasta do app.

## Alternativas

### Contêineres (apps)

| | `docker compose` (subprocesso) | `bollard` (API do Docker) | Reimplementar Compose sobre `bollard` | Podman (API `podman-api` / Quadlet) |
|---|---|---|---|---|
| Faz bem | Implementação de referência da Compose Specification. Lê o manifesto do app sem tradução. Usado por Umbrel e Runtipi | API tipada e assíncrona (tokio/hyper). Mock embutido (`connect_with_mock`). Suporta Docker e Podman. Logs e eventos em stream | Controle total, sem binário externo | Pode rodar sem root. Quadlet integra com systemd |
| Falha em | A saída de texto/JSON muda entre versões (ex.: `ps --format json` mudou na v2.21.0 e é JSON por linha, não array, #11784). Erros chegam como texto em stderr | Não fala Compose. Bugs em streams: erro dentro de resposta 200 virava sucesso (#242), logs TTY presos até a quebra de linha (#805) | Especificação grande (~87 atributos por serviço, mais redes, volumes, segredos, `include`, `extends`, perfis). Eterno trabalho de paridade | `podman-api` mira a API libpod v4.5.1 e ficou de 03/2023 a 02/2026 sem release. Quadlet não lê Compose. `podman compose` só embrulha o `docker-compose` |
| Licença e manutenção | Apache-2.0 (Docker). Mantido pela Docker | Apache-2.0. 0.22.0 em 30/11/2026, releases a cada 2-4 meses em 2026. ~26 mi de downloads em 90 dias | Seria nosso | `podman-api` MIT, 0.11.0 (13/02/2026). Podman Apache-2.0 |

### Máquinas virtuais

| | libvirt via `virsh` (subprocesso) | crate `virt` (bindings libvirt) | QEMU direto + QMP (`qapi`/`qmp`) | Cloud Hypervisor / Firecracker |
|---|---|---|---|---|
| Faz bem | Sem dependência de compilação. XML do domínio é um texto testável. Rede, discos, VNC e ciclo de vida vêm prontos. Usado pelo Umbrel Machines | Mesma API da libvirt em Rust. Uma conexão persistente. Driver de teste `test:///default` em memória | Controle fino, sem daemon intermediário (é o caminho do Proxmox) | Escritos em Rust, enxutos e seguros |
| Falha em | Saída de texto para analisar. O driver de teste perde o estado a cada chamada (é "per-process"), então não dá para encadear comandos de teste com o `virsh` | API pouco idiomática (flags como inteiros), callbacks C delicados (issue #13). Mantenedores sem tempo (lista libvir, 2022). Chamadas bloqueantes (precisa `spawn_blocking`). Exige `libvirt-dev` para compilar | Reimplementa o que a libvirt já faz (linha de comando do QEMU, redes, recuperar VMs após queda). `qapi` sem release desde 09/2024. `qmp` tem 159 downloads | Cloud Hypervisor precisa do QEMU para instalar Windows a partir de ISO e não oferece VNC. Firecracker exclui dispositivos "desnecessários" (sem tela) |
| Licença e manutenção | libvirt LGPL-2.1+, ativa | LGPL-2.1. 0.5.0 (29/10/2026), cerca de um release por ano | `qapi` MIT, último commit 08/2025 | Apache-2.0 (+BSD-3). Ambos com commits em 15/12/2026 |

## Detalhes por alternativa

### 1. Apps

**Por que chamar o `docker compose`.** A Compose Specification é grande e "rolling" (muda continuamente). No schema atual (commit de 14/12/2026), um serviço aceita 73 atributos do `container_spec` mais 14 próprios (`deploy`, `profiles`, `extends`, `pre_start`, `post_start`...), e o arquivo tem `include`, `networks`, `volumes`, `secrets`, `configs`, `models` e `jobs`. A doc da Docker diz que o Compose v2 "relies entirely on the Compose Specification to interpret the file". O Compose v5 tem um SDK em Go para quem quer usá-lo sem a CLI, mas não há nada equivalente em Rust. O CasaOS, escrito em Go, importa a própria biblioteca do Compose (`github.com/docker/compose/v2` e `compose-go` no `go.mod`). O Bunker não tem essa saída.

**Como os outros fazem (lido no código, não copiado):**
- **Umbrel** (TypeScript, PolyForm Noncommercial): as ações passam por um script bash (`legacy-compat/app-script`) que monta vários `-f` e roda `docker compose --project-name <app> ... up --detach --remove-orphans` e `down --remove-orphans`. Para ler e baixar imagens usa `dockerode` (cliente da API Docker). Antes de subir, valida o manifesto: montagens de dados não podem escapar de `APP_DATA_DIR` (erro `apps-data-root-invalid-compose`). Também gera um arquivo de override do usuário (`docker-compose.umbrel-user-settings.yml`).
- **Runtipi** (TypeScript, GPL-3.0): `spawn('docker-compose', args)` com `-f` do compose gerado mais um `tipi-compose.yml` do usuário, e `dockerode` para consultas. Filtra pelo rótulo `com.docker.compose.project`.
- **CasaOS** (Go, Apache-2.0): Compose embutido como biblioteca Go. O repositório `CasaOS-AppManagement` não recebe commit desde 16/04/2025.
- **YunoHost**: não usa contêineres. Instala apps nativamente no Debian com scripts bash padronizados por "helpers".
- **StartOS** (Rust, MIT): não usa Docker nem Compose. Cada serviço roda num contêiner LXC controlado por subprocesso (`lxc-start`, `lxc-stop`, `lxc-ls`, `lxc-destroy`), com um runtime Node.js dentro do contêiner e um formato de pacote próprio (S9PK). O `ARCHITECTURE.md` mostra o custo: idmaps de UID/GID, overlays e montagens confinadas. É poderoso e complexo demais para quem está começando em Rust.

**`bollard`.** O README se apresenta como cliente da "Docker/Podman API", gerado a partir do schema oficial do moby, com negociação de versão da API. Não há menção a Compose no README nem no código-fonte (conferido no clone de 15/12/2026). Para testes há `Docker::connect_with_mock` com um conector de respostas HTTP prontas (`yup_hyper_mock`). Os testes de integração do projeto exigem Docker e um registry local.
Falhas conhecidas por tema (os números de comentários não puderam ser ordenados, ver Lacunas):
- Streams e erros: #242 (pull que falha devolvia `Ok`, porque o erro vinha num JSON dentro de uma resposta 200, 5 mensagens), #190 (JSON parcial em `create_image`), #805 (logs de contêiner TTY presos até a quebra de linha, versão 0.21.1).
- Podman: #246 (processos `conmon` vazando em `exec`; concluíram que era bug do Podman).
- Compatibilidade entre versões da API: #779 (healthcheck de serviço Swarm não sobrevive à troca de versão).
- Transporte SSH: #876 (erros escritos direto no stderr da aplicação).

**`docker compose` como subprocesso: como falha.**
- Formato de saída: a v2.21.0 mudou a saída de `docker compose ps` e de `ps --format=json` (PR #10918). O JSON vem um objeto por linha, e a Docker recusou mudar isso (#11784, fechada como "not planned"). Há relatos de `ps --status=exited` não listar contêineres parados (#11827, não reproduzido pela Docker). Conclusão: ler estado pela API (`bollard`) é mais estável que analisar a saída do `ps`.
- Erros só como texto no stderr: o daemon precisa guardar stderr e código de saída e mostrá-los ao usuário.

**Podman.** Atrativo pela segurança (sem root), mas: (a) a crate `podman-api` mira a API libpod v4.5.1 e passou quase 3 anos sem release; (b) Quadlet gera units systemd a partir de `.container`, `.pod`, `.kube`, `.network`, `.volume`, `.build` e `.image`, e a página não menciona Compose; (c) `podman compose` é "a thin wrapper around an external compose provider such as docker-compose or podman-compose" e prefere o `docker-compose` quando os dois existem. Ou seja, com Podman o Compose continua sendo um binário externo. Fica para depois da V1.

**Segurança do socket.** Doc oficial: "This daemon requires `root` privileges unless you opt-in to Rootless mode" e "The `docker` group grants root-level privileges to the user". Consequências para o Bunker:
1. O daemon do Bunker já precisa de privilégio para gerenciar o sistema. O socket fica só com ele e nunca é montado dentro de um app (`/var/run/docker.sock` no manifesto deve ser recusado).
2. Validar o manifesto antes do `up`: recusar `privileged: true`, `pid: host`, `cap_add` perigosos, `devices` não declarados e binds fora de `<dados>/<app>/`. O Umbrel faz uma validação parecida para os binds. Exceções, como o Home Assistant que precisa de rede do host, entram numa lista explícita.
3. Subprocesso sempre com `tokio::process::Command` e argumentos em lista, nunca via shell. O Umbrel usa um script bash grande, o que é melhor evitar.

### 2. VMs

**Umbrel "Machines"** (código em `packages/umbreld/source/modules/machines`, lido em 15/12/2026):
- Usa libvirt `qemu:///system` só pelo `virsh` (via `execa`): `create`, `domstate`, `dumpxml`, `reboot`, `suspend`, `resume`, `update-device`, `net-create`, `net-dhcp-leases`...
- O XML do domínio é gerado no daemon (`domain.ts`, função `buildDomainXml`) e coberto por testes de unidade (`domain.unit.test.ts`). Como usa `virsh create`, as VMs são transitórias: o Umbrel guarda a definição no próprio armazenamento e a libvirt só cuida da execução.
- Tela: `<graphics type='vnc' socket='...'/>`, VNC num socket Unix e não numa porta TCP. O servidor (`machine-console-socket.ts`) liga o websocket do navegador ao socket, com controle de backpressure (limites de 512 KiB/1 MiB/8 MiB). O front usa `@novnc/novnc` 1.5.0.
- Ao iniciar, confere `/dev/kvm`, `qemu-img --version` e `virsh version` com novas tentativas. Se falhar, marca a virtualização como indisponível em vez de travar.
- Os testes se dividem em `unit.test` (sem KVM) e `vm.test` (em VM real), com scripts separados no `package.json`.

**Cockpit-machines** (LGPL, ativo, commit de 15/12/2026): usa libvirt-dbus para listar, receber eventos e ligar/desligar, e `virt-install`/`virt-xml` para criar e alterar VMs. O console VNC é um componente RFB do noVNC. Tem um diálogo para trocar SPICE por VNC e avisa que "SPICE is not supported on this host and will cause this virtual machine to not boot." Sinal de que SPICE está saindo das distribuições. Para a V1, só VNC.

**Proxmox VE**: não usa libvirt. Tem a própria ferramenta `qm` (pacote `qemu-server`, em Perl), que fala QMP direto com o QEMU desde 2012, e uma API `vncproxy`/`vncwebsocket` para o noVNC. A doc diz "QEMU inside Proxmox VE runs as a root process." É a prova de que o QEMU direto funciona, mas com uma equipe inteira mantendo essa camada.

**libvirt e VNC no navegador.** A doc da libvirt traz duas opções: `websocket` (o próprio QEMU abre uma porta websocket, "Since 1.0.6") ou `socket` ("QEMU supports a socket attribute for listening on a unix domain socket path"). Recomendação: `socket` mais ponte no axum, como faz o Umbrel. A ponte passa pela autenticação do Bunker e nenhuma porta VNC fica aberta na rede.

**Crate `virt`.** Bindings que seguem a API C de perto (`virDomainCreate` vira `dom.create()`). Licença LGPL-2.1, depende de `virt-sys`, que liga com a libvirt do sistema. Em 2022, na lista de desenvolvimento da libvirt, se reconheceu que os bindings "could use some work": flags como inteiros, falta de `Send`/`Sync`, e "nobody has been able to dedicate time to addressing them". Também se discutiu que LGPL não combina com a ligação estática do Rust e sugeriu-se trocar a licença. A issue #13 trata do redesenho dos callbacks (closures pela fronteira FFI, `catch_unwind`). Desde então houve releases (0.4.x em 2024-2025, 0.5.0 em 10/2026), mas no ritmo de cerca de um por ano. Vantagem real: o driver `test:///default` mantém estado em memória durante a conexão, então dá para testar criar, ligar e desligar sem KVM.

**QEMU direto + QMP.** `qapi` (MIT, 0.15.0 de 09/2024, suporte a tokio opcional) é a crate séria. `qmp` (0.1.1) é experimental. Exige reimplementar o que a libvirt dá pronto: montar a linha de comando do QEMU, redes NAT/bridge com DHCP, recuperar VMs depois de queda do daemon, permissões e cgroups. Não compensa para a V1.

**Cloud Hypervisor / Firecracker.** O README do Cloud Hypervisor diz que ele suporta Linux 64-bit e Windows, mas a doc de Windows avisa que a instalação a partir do ISO "currently requires QEMU". Não há VNC nem tela VGA na documentação lida. O Firecracker "excludes unnecessary devices and guest-facing functionality". Os dois servem para microVMs de servidor, não para "instalar a partir de ISO e ver a tela".

### Facilidade de teste (sem Docker/KVM reais)

| Abordagem | Teste sem o real | Teste com o real |
|---|---|---|
| `docker compose` subprocesso | Um trait `ComposeRunner` com versão falsa que grava os argumentos. Ou um script `docker` falso no `PATH` | CI do GitHub Actions tem Docker. Na VM de testes do usuário |
| `bollard` | `connect_with_mock` com respostas HTTP prontas | Igual acima |
| `virsh` subprocesso | Testes de unidade do gerador de XML (como o Umbrel) e um runner falso. `virsh -c test:///default` serve para comandos isolados, mas o estado some entre chamadas | Precisa de KVM. Na VM do usuário isso exige virtualização aninhada habilitada no host |
| crate `virt` | `Connect::open("test:///default")` mantém o estado durante a conexão | Igual acima |

## O que copiar e o que evitar

Copiar (ideias, não código: o Umbrel é PolyForm Noncommercial):
- Combinação CLI do Compose para agir e API do Docker para ler, filtrando por `com.docker.compose.project`. Umbrel e Runtipi chegaram nisso cada um por conta própria.
- `--project-name bunker-<app>` fixo e `--remove-orphans` no `up`/`down`.
- Override do usuário num arquivo Compose separado, sem editar o manifesto do app.
- Validar binds do manifesto contra a pasta de dados do app (Umbrel). Vira requisito com teste: "manifesto com bind para `/` ou `docker.sock` é recusado".
- XML da VM gerado por uma função pura com testes de unidade. VNC num socket Unix com ponte websocket autenticada no daemon, com limite de buffer.
- Detectar `/dev/kvm` e libvirt ao iniciar e desligar o recurso de VMs com uma mensagem clara, em vez de travar.
- Separar testes de unidade (rodam em qualquer lugar) de testes "vm" (só na máquina com KVM).

Evitar:
- Analisar a saída de `docker compose ps`, que mudou na v2.21.0 (#10918, #11784). Ler estado pelo `bollard`.
- Scripts bash grandes como camada de controle (Umbrel `app-script`). Usar `Command` com argumentos em lista.
- Reimplementar Compose ou falar QMP direto na V1.
- Abrir a porta websocket do VNC da libvirt na rede.
- SPICE na V1 (o Cockpit já migra VMs de SPICE para VNC).
- Copiar o modelo LXC + runtime próprio do StartOS: é complexo demais para o tamanho do time.
- Tratar um stream do Docker como sucesso sem checar `errorDetail` (lição do `bollard` #242). Teste: um pull de imagem inexistente tem de aparecer como erro na interface.

## Lacunas

- **Issues mais comentadas:** a API do GitHub, a busca de issues e a API do GitLab foram bloqueadas neste ambiente. Os números de issue vieram de busca na web e de páginas individuais, então a lista não está ordenada por comentários. O que resolveria: abrir `https://github.com/fussybeaver/bollard/issues?q=sort:comments-desc`, a página equivalente do `docker/compose` e `https://gitlab.com/libvirt/libvirt-rust/-/issues` num navegador.
- O estado atual da issue #13 da `libvirt-rust` (aberta ou fechada) e se o problema de `Send`/`Sync` de 2022 foi resolvido na 0.5.0: não confirmado. O changelog da 0.5.0 não foi lido (GitLab bloqueado).
- A licença do Bunker não está definida. Se for permissiva (MIT/Apache), usar a crate `virt` (LGPL-2.1, compilada dentro do binário) pede análise. O `virsh` como subprocesso evita a questão.
- O caso do Home Assistant com `network_mode: host` e descoberta na rede local sob as regras de validação não foi testado.
- Virtualização aninhada na VM de testes do usuário: depende do hipervisor dele, não verificado.
- O "Compose v5" e seu SDK Go aparecem na página de histórico da Docker, mas a página não descreve a arquitetura nem um eventual impacto na CLI `docker compose` v2.
- O ritmo de mudança da CLI do Compose (quebras além da v2.21.0) não foi levantado de forma sistemática. Mitigação proposta: fixar as versões do Docker e do Compose na imagem do Bunker e ter um teste de integração que roda a cada atualização.

## Fontes

- https://crates.io/api/v1/crates/bollard (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/virt (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/qapi (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/qmp (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/podman-api (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/docker-api (consultado em 2026-12-15)
- https://crates.io/api/v1/crates/docker-compose-types (consultado em 2026-12-15)
- https://github.com/fussybeaver/bollard (README, RELEASE.md, src/docker.rs; clone de 2026-12-15)
- https://github.com/fussybeaver/bollard/issues/242 (consultado em 2026-12-15)
- https://github.com/fussybeaver/bollard/issues/246 (consultado em 2026-12-15)
- https://github.com/fussybeaver/bollard/issues/805 (consultado em 2026-12-15)
- https://github.com/fussybeaver/bollard/issues/190 (título via busca, consultado em 2026-12-15)
- https://github.com/fussybeaver/bollard/issues/779 (título via busca, consultado em 2026-12-15)
- https://github.com/fussybeaver/bollard/issues/876 (título via busca, consultado em 2026-12-15)
- https://github.com/getumbrel/umbrel (packages/umbreld/source/modules/apps e machines, server/machine-console-socket.ts, LICENSE.md; clone de 2026-12-15, só leitura)
- https://github.com/runtipi/runtipi (packages/backend/src/modules/docker/docker.service.ts; clone de 2026-12-15)
- https://github.com/IceWhaleTech/CasaOS-AppManagement (go.mod; clone de 2026-12-15)
- https://github.com/Start9Labs/start-os (ARCHITECTURE.md, shared-libs/crates/start-core/src/lxc; clone de 2026-12-15)
- https://doc.yunohost.org/en/dev/packaging/ (consultado em 2026-12-15)
- https://github.com/compose-spec/compose-spec (schema/compose-spec.json; clone de 2026-12-15)
- https://docs.docker.com/compose/intro/history/ (consultado em 2026-12-15)
- https://docs.docker.com/engine/security/ (consultado em 2026-12-15)
- https://docs.docker.com/engine/install/linux-postinstall/ (consultado em 2026-12-15)
- https://www.github.com/docker/compose/releases/tag/v2.21.0 (consultado em 2026-12-15)
- https://www.github.com/docker/compose/issues/11784 (consultado em 2026-12-15)
- https://www.github.com/docker/compose/issues/11827 (consultado em 2026-12-15)
- https://docs.podman.io/en/latest/markdown/podman-systemd.unit.5.html (consultado em 2026-12-15)
- https://docs.podman.io/en/latest/markdown/podman-compose.1.html (consultado em 2026-12-15)
- https://github.com/vv9k/podman-api-rs (README; clone de 2026-12-15)
- https://docs.rs/virt/latest/virt/ (consultado em 2026-12-15)
- https://listman.redhat.com/archives/libvir-list/2022-February/228714.html (consultado em 2026-12-15)
- https://gitlab.com/libvirt/libvirt-rust/-/issues/13 (consultado em 2026-12-15)
- https://libvirt.org/formatdomain.html (seção de graphics; consultado em 2026-12-15)
- https://libvirt.org/drvtest.html (consultado em 2026-12-15)
- https://github.com/arcnmx/qapi-rs (README; clone de 2026-12-15)
- https://www.qemu.org/docs/master/interop/qemu-qmp-ref.html (consultado em 2026-12-15)
- https://github.com/cockpit-project/cockpit-machines (README, src/components/vm; clone de 2026-12-15)
- https://pve.proxmox.com/wiki/Qemu/KVM_Virtual_Machines (consultado em 2026-12-15)
- https://pve.proxmox.com/pipermail/pve-devel/2012-May/002810.html (título via busca, consultado em 2026-12-15)
- https://github.com/cloud-hypervisor/cloud-hypervisor (README.md, docs/windows.md; clone de 2026-12-15)
- https://github.com/firecracker-microvm/firecracker (README.md; clone de 2026-12-15)
- https://registry.npmjs.org/@novnc/novnc (noVNC 1.7.0 de 28/04/2026, MPL-2.0; consultado em 2026-12-15)

## Atualização 2026-12-24

Feita ao abrir o marco 3. A recomendação (libvirt pelo `virsh`, VNC em socket Unix) continua. O que era leitura virou teste, com libvirt 10.0.0 e QEMU 8.2.2 do Ubuntu 24.04, sem KVM, num ambiente descartável.

**A rede NAT do libvirt não isola a casa.** Ela impede que alguém de fora abra conexão com a máquina, mas a máquina abre conexão com qualquer endereço. No teste, um convidado iPXE pediu uma página a quatro lugares:

| Situação | Internet | Aparelho da rede local | Tailscale | O próprio servidor |
|---|---|---|---|---|
| Rede NAT padrão | chega | chega | chega | chega |
| Com filtro do libvirt (`nwfilter`), regras `all` | chega | chega | chega | chega |
| Com tabela própria do nftables | chega | barrado | barrado | barrado |
| Idem, com `FORWARD DROP`, como o Docker deixa | chega | barrado | barrado | barrado |
| Idem, depois de reiniciar a rede do libvirt | chega | barrado | barrado | barrado |

O `nwfilter` com regras `all` não teve efeito aqui. A hipótese é a falta do `br_netfilter`, não confirmada. Não vale depender dele.

**Docker e libvirt no mesmo servidor.** O Docker põe `DROP` como padrão no encaminhamento. Com o firewall do libvirt em `iptables`, as regras dele entram na mesma tabela e funcionam. Com `nftables`, padrão em versões novas, ficam noutra tabela e as máquinas perdem a internet. A saída documentada é `firewall_backend = "iptables"` em `/etc/libvirt/network.conf`.

**Tela.** Com `<listen type='socket'/>`, o QEMU cria o socket numa pasta que só o usuário dele e o grupo `kvm` abrem, e responde `RFB 003.008`. Nenhuma porta fica aberta.

**ISO do Windows.** A página da Microsoft gera um link que vence em 24 horas. Não dá para pô-lo numa lista fixa.

**ISO de Linux.** Ubuntu 26.04.1 e Debian 13.6 publicam o arquivo de conferência ao lado da ISO. O nome muda a cada versão pontual, então a lista precisa de revisão.

Não testado: KVM de verdade, AppArmor com socket de VNC, instalação completa de um sistema e o libvirt mais novo do Ubuntu 26.04.

Fontes, consultadas em 2026-12-24:
- https://libvirt.org/formatnwfilter.html
- https://fedoraproject.org/wiki/Changes/LibvirtVirtualNetworkNFTables
- https://docs.docker.com/engine/network/packet-filtering-firewalls/
- https://www.microsoft.com/en-us/software-download/windows11arm64 (texto do prazo dos links)
- https://releases.ubuntu.com/26.04/
- https://www.debian.org/download
