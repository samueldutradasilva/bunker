# 0008: Os testes com Docker real rodam na VM `ubuntu-server` do Umbrel de casa, por um runner próprio do GitHub

- Status: aceita
- Data: 2026-12-17
- Decidido por: usuário, entre opções propostas pelo agente
- Pesquisa: nenhuma; fatos conferidos em 2026-12-15 (SSH de saída bloqueado no ambiente do agente; projetos Docker do VPS da Hostinger listados pelo conector)

## Contexto
O ambiente do agente não tem daemon Docker e não alcança a rede de casa por SSH. A T03 precisa de um teste com Docker de verdade.

## Alternativas
| Opção | A favor | Contra |
|---|---|---|
| A. VM `ubuntu-server` no Umbrel de casa + runner próprio | Ambiente parecido com o destino; nenhuma porta aberta; o agente dispara e lê os testes pelo GitHub | Depende do Umbrel estar ligado |
| B. VPS da Hostinger que já existe | Sempre ligado | Roda o app do CTI e outros projetos em produção; o agente também não alcança por SSH; Home Assistant e VMs não fazem sentido lá |
| C. VPS separado só para testes | Sempre ligado e isolado | Custo; Home Assistant limitado; virtualização aninhada não confirmada |

## Decisão
A.

## Consequências
- O workflow `Docker real (VM de testes)` só roda à mão, nunca em pull request (repositório público + máquina de casa).
- A VM fica dedicada ao Bunker: o usuário `bunker-ci` está no grupo `docker`, o que equivale a root na VM.
- Com o Umbrel desligado, os testes com Docker real esperam; os demais seguem no CI do GitHub.
