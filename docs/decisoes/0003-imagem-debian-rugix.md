# 0003: A imagem do SO é Debian estável gerada pelo Rugix Bakery, com atualização A/B pelo Rugix Ctrl

- Status: proposta
- Data: 2026-12-15
- Decidido por: agente, aguardando aprovação do usuário
- Pesquisa: [2026-12-15-imagem-do-sistema](../pesquisa/2026-12-15-imagem-do-sistema.md)

## Contexto
A decisão 0001 pede um SO próprio (marco 5), x86_64 com EFI, mantido por uma pessoa com pouca experiência. Uma atualização que quebra o boot de um servidor doméstico precisa voltar sozinha.

## Alternativas
| Opção | A favor | Contra |
|---|---|---|
| A. Debian + Rugix Bakery/Ctrl (A/B, GRUB EFI) | Escrito em Rust, MIT/Apache-2.0; é o desenho que o umbrelOS usa hoje (packages/os/build.sh); volta à versão anterior se o update não for confirmado | Praticamente um único mantenedor (334 de 335 commits no último ano); boot travado sem reiniciar não volta sozinho |
| B. mkosi + systemd-sysupdate + systemd-boot | Mantido pelo projeto systemd; contagem de boots nativa | Mais peças para montar; sysupdate marcado como experimental |
| C. Flatcar como base pronta | Docker incluso, atualização com rollback pronta | Deixa de ser um SO próprio |
| D. apt simples, Yocto, Buildroot, live-build, nixos-generators, Fedora CoreOS, Mender | — | Sem rollback (apt); pesado demais (Yocto pede ~140 GB livres; Buildroot); feito para live (live-build); descontinuado (nixos-generators); rollback manual (CoreOS); exige servidor (Mender) |

## Decisão
Debian estável (trixie) com pacotes congelados por data (snapshot.debian.org) e `SOURCE_DATE_EPOCH`, gerado pelo Rugix Bakery, com raiz somente leitura e partição de dados separada. Atualização A/B pelo Rugix Ctrl com GRUB EFI. O daemon do Bunker só confirma (`commit`) a atualização depois de checar a própria saúde.

## Por quê
É o caminho mais curto e já provado em produção num produto do mesmo tipo (o Umbrel trocou Mender por Rugix). Só lemos o desenho do Umbrel; nenhum código é copiado.

## Alternativas rejeitadas
- B: plano B, se o Rugix ficar sem manutenção.
- C: plano C, se manter um SO próprio pesar demais.
- D: ver tabela.

## Consequências
- Obrigatório: watchdog do systemd e `panic=10` no kernel, para que um boot travado reinicie e caia na versão anterior (a documentação do Rugix diz que o fallback depende de um reboot).
- Formatos de dados do Bunker precisam continuar legíveis pela versão anterior do SO, já que um rollback pode acontecer.
- O marco 5 fica dependente de um projeto com risco de mantenedor único; revisar essa decisão antes de começar o marco 5.
