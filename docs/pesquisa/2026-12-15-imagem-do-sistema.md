# Imagem do sistema operacional do Bunker: como gerar e como atualizar

- Data: 2026-12-15
- Pergunta: Com que base e ferramenta o Bunker gera sua imagem bootável (x86_64, EFI, VM e depois Xeon), e com que mecanismo ela é atualizada com rollback automático se a atualização falhar?
- Alimenta: decisão 0003

## Resumo

Recomendação: **Debian estável (trixie) construído com Rugix Bakery, atualizado com Rugix Ctrl em partições A/B com GRUB EFI**. É o mesmo par de ferramentas que o umbrelOS usa hoje. As duas são escritas em Rust, têm licença MIT ou Apache-2.0, geram numa só etapa a imagem de disco e o pacote de atualização, e trazem testes em VM (QEMU). O daemon do Bunker faz o papel do `umbreld`: quando sobe saudável depois de uma atualização, roda `rugix-ctrl system commit`. Se a máquina reiniciar antes desse commit, ela volta sozinha ao sistema anterior.

Confiança: **média-alta**. O desenho está comprovado em produção pelo umbrelOS, que migrou de Mender para Rugix. Dois riscos pesam:

1. O Rugix depende praticamente de uma pessoa: no último ano, 334 dos 335 commits do Rugix Ctrl e 131 dos 155 do Rugix Bakery são do mesmo autor.
2. No fluxo GRUB, um boot que **trava** sem reiniciar não volta sozinho. É preciso ligar um watchdog (de hardware ou do systemd) e configurar `panic=` no kernel.

Plano B, se o Rugix parar de ser mantido: **mkosi + systemd-sysupdate + systemd-boot com contagem de boots**. Tudo vem do projeto systemd, com mais gente mantendo, mas dá mais trabalho de montar e o sysupdate ainda é marcado como "experimental".

Plano C, se manter um SO próprio pesar demais: **Flatcar Container Linux** como base pronta (Docker incluído, A/B com volta automática), com o Bunker por cima como sysext ou contêiner. O custo é deixar de ter um SO próprio.

Descartados para o Bunker: apt simples (não tem rollback atômico), Yocto e Buildroot (pesados demais para um iniciante e fora do ecossistema Debian e Docker), live-build (feito para sistemas live), nixos-generators (descontinuado), Fedora CoreOS (não volta sozinho se a atualização falhar) e Mender (exige servidor, e o próprio Umbrel saiu dele).

## Alternativas

### Ferramentas de build da imagem

| Alternativa | Faz bem | Falha em | Licença e manutenção |
|---|---|---|---|
| **Rugix Bakery** (recomendado) | Imagem e pacote de atualização no mesmo build; modelos prontos para Debian com GRUB EFI e Debian trixie; testes em VM integrados; usado pelo umbrelOS | Quase um só mantenedor; documentação menor; reprodutibilidade bit a bit exige correções manuais (o Umbrel mantém um script só para isso) | MIT ou Apache-2.0; v0.9.6 em 2026-11-20; 5 autores no último ano |
| **mkosi** | Projeto do systemd; Debian, Fedora, Arch e outras; `SourceDateEpoch=` e snapshot.debian.org para builds reproduzíveis; verbo `sysupdate`, UKI e systemd-boot nativos | Você mesmo monta o esquema A/B (repart, sysupdate, contagem de boots); mais conceitos para aprender | LGPL-2.1-or-later; v27.1 em 2026-09-28; 61 autores no último ano |
| **debos** | Receitas YAML simples sobre debootstrap (Collabora) | Precisa de `/dev/kvm` (roda numa máquina "falsa"); nada de A/B nem atualização: tudo isso é seu | Apache-2.0; v1.1.8 em 2026-11-03; 14 autores no último ano |
| **Debian live-build** | Feito pelo Debian, com ISO híbrida | Feito para gerar "live system images"; não serve para sistema instalado com A/B | Debian; não avaliado a fundo |
| **Buildroot** | Imagens mínimas, embarcado | Não gera pacotes binários (.deb); fica longe do ecossistema Debian, Docker e Tailscale | GPL-2.0; não avaliado a fundo |
| **Yocto** | Padrão da indústria embarcada; integra RAUC e SWUpdate | Curva enorme; o build host precisa de "at least 140 Gbytes of free disk space" e 32 GB de RAM | MIT e outras; grande comunidade |
| **NixOS** (`nixos-rebuild build-image`) | Reprodutível por natureza; gerações anteriores no menu de boot | Linguagem Nix difícil para iniciante; o nixos-generators foi descontinuado e incorporado ao nixpkgs | MIT; nixos-generators sem release desde 2023 |
| **Como o Umbrel faz** | Dockerfile gera a raiz (Debian com snapshot fixado), depois Rugix Bakery monta imagem e pacote | Complexo (cerca de 1.000 linhas de Dockerfile, ZFS e NVIDIA); licença PolyForm Noncommercial impede copiar código | Só como referência de arquitetura |

### Mecanismos de atualização

| Alternativa | Faz bem | Falha em | Licença e manutenção |
|---|---|---|---|
| **Rugix Ctrl** (recomendado) | A/B atômico; o pacote é verificado pelo hash enquanto chega, antes de gravar; partição de dados separada; commit feito pela aplicação | Boot que trava sem reiniciar não volta sozinho (precisa de watchdog); quase um só mantenedor | MIT ou Apache-2.0; v1.5.1 em 2026-12-03 |
| **systemd-sysupdate + systemd-boot** | Padrão do systemd; A/B de partições ou arquivos; contagem de boots com `boot-complete.target` | O manual diz "This component is experimental and subject to change"; não cria partições (precisa do systemd-repart); a contagem de boots é do systemd-boot, não do GRUB | LGPL-2.1; systemd |
| **RAUC** | Muito maduro em embarcado; suporta barebox, grub, uboot, efi, custom e noop | Com GRUB, "manual scripting is required" e o exemplo usa "only one try per enabled slot"; integração trabalhosa para iniciante | LGPL-2.1; v1.15.2 em 2026-03-27; mantido pela Pengutronix (23 autores) |
| **SWUpdate** | Muito flexível; releases frequentes (2026.12.1) | Configuração extensa, pensada para embarcado; integração com o bootloader também é sua | GPL-2.0; 48 autores no último ano |
| **Mender** | Cliente maduro, A/B, painel de frota | Pede servidor (hospedado ou próprio); o umbrelOS saiu dele para o Rugix | Cliente Apache-2.0 (Northern.tech); 5.2.1 em 2026-11-26 |
| **OSTree/bootc** | Atualiza o SO como imagem de contêiner; `bootc rollback` | A página de upgrades não fala em rollback automático; o ecossistema gira em torno do Fedora e do RHEL | Apache-2.0 ou MIT; muito ativo (70 autores) |
| **apt simples** | Zero ferramenta nova | Sem atomicidade nem rollback; uma atualização interrompida deixa o sistema meio atualizado | — |

### Bases imutáveis prontas

| Alternativa | Faz bem | Falha em | Licença e manutenção |
|---|---|---|---|
| **Flatcar** | USR-A e USR-B com flags GPT; se o update-engine não marcar sucesso, o GRUB volta à partição anterior; Docker e containerd vêm como sysext ativados por padrão | O SO não é seu; Tailscale só por sysext da comunidade ("not tested in CI"); provisionamento por Ignition | Apache-2.0 e outras; CNCF |
| **Fedora CoreOS** | Atualiza sozinho (Zincati); moby-engine incluído | Rollback é manual (`rpm-ostree rollback`); a issue #47 diz "Ostree currently does not support automatic rollback" | Fedora |

## Detalhes por alternativa

### Como o umbrelOS gera a imagem e atualiza

Lido em `packages/os` do repositório getumbrel/umbrel, commit 281ab0f de 2026-12-15. Lido apenas, sem copiar código.

1. **Raiz do sistema:** `umbrelos.Dockerfile` parte de `debian:trixie` fixado por digest. O apt aponta para `snapshot.debian.org` numa data fixa (`APT_SNAPSHOT_DATE`). O kernel vem do trixie-backports, com outra data fixa. O `docker buildx` exporta a raiz como `.tar`, com `SOURCE_DATE_EPOCH` igual à hora do commit.
2. **Imagem e pacote:** o `build.sh` passa esse tar ao **Rugix Bakery**, numa imagem Docker fixada pela v0.9.4. O alvo amd64 é `generic-grub-efi`, em GPT com quatro partições: config FAT32 de 256M, boot ext4 de 512MiB, uma partição reservada e system ext4 de 8GiB sem journal (a raiz é somente leitura). UUIDs e hash seeds são fixos para a imagem ser reproduzível. Na primeira inicialização, o `bootstrapping.toml` cria EFI, boot-a, boot-b, system-a e system-b (10GiB cada) e a partição `data` com o resto do disco.
3. **Saídas:** `umbrelos-amd64.img` e `umbrelos-amd64.update` (bundle Rugix com chunking casync e deduplicação, o que dá updates delta). O hash de cada bundle entra num manifesto de release assinado.
4. **Atualização:** o umbreld roda `rugix-ctrl update install --reboot set --bundle-hash <hash> <url>`. O Rugix confere o hash enquanto baixa, antes de gravar na partição inativa, e marca "tente a outra só no próximo boot".
5. **Confirmação:** no fim da inicialização, o umbreld roda `rugix-ctrl system commit` com o comentário "If we've successfully booted then commit to the current OS partition". Antes do commit, qualquer reinício volta ao sistema antigo.
6. **Histórico:** o código guarda caminhos de migração de **Mender para Rugix** (artefatos `-legacy-migration.update` e a migração `menderToRugixAttempt`). O Umbrel usava Mender e trocou.
7. **Cuidado do Umbrel que vale copiar como ideia:** pools ZFS são criados com `compatibility=openzfs-2.3` para que um rollback de SO não quebre a montagem dos dados. É o princípio geral: **o formato dos dados nunca pode avançar sem que o SO antigo ainda consiga lê-lo**.

Licença: PolyForm Noncommercial 1.0.0. Vale como referência de arquitetura; código e arquivos de configuração não podem ser copiados.

### Rugix (Bakery + Ctrl)

- O Bakery traz modelos `debian-grub-efi`, `debian-secure-efi` e a camada `debian-trixie`, testes em VM via QEMU e geração de SBOM. O README diz "(almost) as easy as writing a Dockerfile". Isso é texto de divulgação, mas o modelo de camadas e receitas de fato se parece com um Dockerfile.
- Fluxo GRUB, segundo a documentação de boot flows: as variáveis `rugpi_bootpart` e `rugpi_boot_spare` ficam na partição config, com SHA1 para detectar corrupção. Depois do update, `rugpi_boot_spare=1`. O GRUB zera a variável antes de bootar, e por isso o sistema volta à partição padrão "unless a commit happens".
- Limites declarados na própria documentação: o rollback é implícito, não monitorado. Um boot travado exige um "dead man's switch" externo (watchdog). O commit regrava arquivos numa FAT32, que não garante atomicidade; o Rugix grava num arquivo novo e renomeia para reduzir o risco.
- Manutenção: Rugix Ctrl v1.5.1 (2026-12-03) e Bakery v0.9.6 (2026-11-20). Primeiro commit em 2023-06. Muito ativo, mas com fator ônibus de praticamente 1. O fundador do Umbrel aparece como contribuidor do Bakery, o que sugere interesse direto do Umbrel em mantê-lo, mas isso é inferência.

### mkosi + systemd-sysupdate + systemd-boot

- mkosi: "A fancy wrapper around `dnf --installroot`, `apt`, `pacman` and `zypper`". O manual (mkosi.1) lista Debian, aceita snapshot.debian.org como espelho, tem `SourceDateEpoch=` para reprodutibilidade e o verbo `sysupdate`. Projeto muito ativo, com 3 mantenedores principais e 61 autores no último ano.
- Boot counting (systemd.io): o contador fica no nome do arquivo da entrada (`+N`). Chegar a `boot-complete.target` marca o boot como bom, e o `systemd-bless-boot` remove o contador. Com zero tentativas restantes, a entrada é ordenada depois das boas e o sistema volta à versão anterior. A página fala só do systemd-boot; o GRUB não é mencionado.
- O sysupdate faz A/B de partições, arquivos ou diretórios, e verifica downloads por padrão (`--verify=`). Também é "experimental and subject to change without advance notice" e não cria partições.
- Para o Bunker isso significa montar à mão: partições via repart, transfer files, UKI, chaves e um serviço que entre antes de `boot-complete.target`. Dá mais controle e mais aprendizado, mas com mais peças. Vantagem em relação ao Rugix: cobre um **boot travado** se houver watchdog, e o boot que falha volta sozinho, sem depender de reinício limpo.

### RAUC e SWUpdate

Os dois são maduros e muito usados em embarcado. Para x86 com GRUB, o RAUC exige escrever o script do GRUB (variáveis `A_OK`, `A_TRY` e `ORDER`), e o exemplo do projeto só tenta cada slot uma vez. O backend `efi` dispensa o GRUB, mas pede duas partições VFAT redundantes e entradas EFI gerenciadas por `efibootmgr`, e algumas placas recriam essas entradas sozinhas (a própria documentação avisa). Nenhum dos dois constrói a imagem: é preciso combinar com mkosi, debos ou Yocto. Para um iniciante são duas peças para integrar, contra uma no Rugix.

### Mender

O cliente é Apache-2.0. O valor do Mender está no servidor de frota, que o Bunker (uma máquina por casa) não precisa. O Umbrel migrou de Mender para Rugix (há código de migração no repositório). O motivo exato não está documentado no que li.

### OSTree/bootc, Fedora CoreOS e Flatcar

- **bootc:** atualizar o SO vira publicar uma imagem de contêiner (`bootc upgrade` busca no registry e deixa pronta para o próximo boot). Na página de upgrades, o rollback é manual (`bootc rollback`), sem rollback automático descrito. Ecossistema centrado em Fedora, CentOS e RHEL.
- **Fedora CoreOS:** traz moby-engine por padrão (a documentação ensina a trocar por docker-ce). Atualiza sozinho via Zincati, mas o rollback documentado é manual. A issue coreos/fedora-coreos-tracker#47 descreve o rollback automático como proposta ("Ostree currently does not support automatic rollback") e foi consultada em cópia de 2026-09-27; o estado atual não foi confirmado.
- **Flatcar:** depois do update, a nova USR ganha prioridade e uma tentativa. Após cerca de dois minutos rodando, o update-engine marca sucesso; se não conseguir, o GRUB volta à USR anterior. Docker e containerd vêm como sysext ativados por padrão. Componentes extras entram por `/etc/flatcar/enabled-sysext.conf`, pelo sysext-bakery da comunidade ("not tested in CI"), por `.raw` próprio via Ignition, ou "assados" na imagem com `bake_flatcar_image.sh`. É a opção de menor manutenção do SO, mas o Bunker deixa de ser "um SO próprio".

## O que copiar e o que evitar

**Copiar (como ideia, nunca como código do Umbrel):**

1. Raiz definida num arquivo declarativo, com Debian fixado por **data de snapshot** e imagem base fixada por **digest**. A mesma entrada gera o mesmo sistema.
2. `SOURCE_DATE_EPOCH` igual à hora do commit e UUIDs fixos para a imagem ser reproduzível.
3. Raiz **somente leitura**; tudo o que muda (Docker, apps, configuração) mora na partição `data`.
4. O pacote de update é verificado (hash ou assinatura) **antes** de gravar, e o hash vem num manifesto assinado.
5. **Commit só depois de o daemon do Bunker subir saudável.** Antes disso, qualquer reinício volta ao sistema anterior.
6. Formatos de dados (ZFS, banco do daemon, compose dos apps) compatíveis com a versão anterior do SO, para o rollback não quebrar os dados.
7. Testes de update em VM (o Bakery tem isso pronto): instalar a versão N, atualizar para N+1, forçar uma falha e verificar que volta para N.

**Evitar:**

- Atualizar o SO com `apt upgrade` na máquina do usuário, porque não dá para voltar atrás.
- Bundles "incrementais" ou com script: o próprio código do Umbrel avisa que o Rugix executa script do bundle antes de conferir o hash e que um bundle incremental pode apontar o boot para um sistema velho.
- Confiar só no "reiniciou sem commit": ligar o watchdog do systemd (`RuntimeWatchdogSec=`) e `panic=10` no kernel para que um travamento vire reinício e, com ele, rollback. Sem isso, o rollback não dispara.
- Kernel novo demais sem checar módulos fora da árvore (ZFS, NVIDIA). O Umbrel documenta o build falhando por isso. Para o Bunker na V1: kernel do Debian estável, sem ZFS no SO.
- Começar por Yocto ou Buildroot.

## Lacunas

- **Issues mais comentadas por tema: não encontrado.** A API do GitHub e as listagens de issues ficaram bloqueadas nesta sessão (proxy e robots). No lugar, contei commits de correção desde 2025-01-01 por palavra-chave no histórico de cada repositório. É um sinal fraco: Rugix Ctrl tem 121 commits "fix" (15 de boot/GRUB/EFI e 17 de bundle/assinatura); Rugix Bakery 36; mkosi 98; bootc 76; SWUpdate 38; RAUC 8. Isso mostra volume de atividade e não qualidade. Vale refazer com acesso à API: issues por `comments-desc` em rugix/rugix, rugix/rugix-bakery, systemd/mkosi e rauc/rauc.
- Benchmarks reproduzíveis de tamanho e tempo de build comparando as ferramentas: não encontrado.
- Se o pacote do Debian trixie inclui o binário `systemd-sysupdate` e em qual pacote: não confirmado (packages.debian.org bloqueou o acesso automático).
- Contagem de boots no NixOS com systemd-boot: não verificado.
- Por que exatamente o Umbrel trocou Mender por Rugix: não documentado no repositório.
- Comportamento do Rugix com Secure Boot (modelo `debian-secure-efi`): existe, mas não foi lido.
- Estado atual (aberta ou fechada) da issue #47 do Fedora CoreOS: não confirmado; a cópia lida é de 2026-09-27.
- A página "getting started" do Rugix não foi lida ao vivo. A afirmação de "30 minutos" é texto do README.

## Fontes

- https://github.com/getumbrel/umbrel (packages/os/build.sh, umbrelos.Dockerfile, rugix/rugix-bakery.toml, rugix/recipes/setup-rugix/files/*.toml, packages/umbreld/source/modules/update/rugix.ts, packages/umbreld/source/index.ts; commit 281ab0f) (consultado em 2026-12-15)
- https://github.com/rugix/rugix (README, Cargo.toml, histórico git) (consultado em 2026-12-15)
- https://github.com/rugix/rugix-bakery (README, modelos, histórico git) (consultado em 2026-12-15)
- https://rugix.org/docs/ctrl/updates/system-updates/boot-flows/ (consultado em 2026-12-15)
- https://interrupt.memfault.com/blog/robust-ota-updates-the-easy-way (opinião do autor do Rugix, 2025-03-20) (consultado em 2026-12-15)
- https://mkosi.systemd.io/ (consultado em 2026-12-15)
- https://github.com/systemd/mkosi (mkosi/resources/man/mkosi.1.md, LICENSES, histórico git) (consultado em 2026-12-15)
- https://systemd.io/AUTOMATIC_BOOT_ASSESSMENT (consultado em 2026-12-15)
- https://www.man7.org/linux/man-pages/man8/systemd-sysupdate-update.timer.8.html (consultado em 2026-12-15)
- https://rauc.readthedocs.io/en/latest/reference.html (consultado em 2026-12-15)
- https://github.com/rauc/rauc (docs/integration.rst, seções GRUB e EFI; histórico git) (consultado em 2026-12-15)
- https://github.com/sbabic/swupdate (tags e histórico git) (consultado em 2026-12-15)
- https://github.com/mendersoftware/mender (LICENSE, tags) (consultado em 2026-12-15)
- https://containers.github.io/bootc/upgrades.html (consultado em 2026-12-15)
- https://github.com/coreos/fedora-coreos-docs (major-changes.adoc, docker-ce.adoc, auto-updates.adoc, tutorial-updates.adoc) (consultado em 2026-12-15)
- https://github.com/coreos/fedora-coreos-tracker/issues/47 (cópia de 2026-09-27) (consultado em 2026-12-15)
- https://www.flatcar.org/docs/latest/devguide/sdk-disk-partitions/ (consultado em 2026-12-15)
- https://www.flatcar.org/docs/latest/diagnostics/manual-rollbacks/ (consultado em 2026-12-15)
- https://www.flatcar.org/docs/latest/sys-ext/ (consultado em 2026-12-15)
- https://github.com/go-debos/debos (README) (consultado em 2026-12-15)
- https://manpages.debian.org/testing/live-build/live-build.7.en.html (consultado em 2026-12-15)
- https://buildroot.org/manual.html (apenas o índice: FAQ 11.7) (consultado em 2026-12-15)
- https://docs.yoctoproject.org/ref-manual/system-requirements.html (consultado em 2026-12-15)
- https://github.com/nix-community/nixos-generators (README: "deprecated") (consultado em 2026-12-15)
