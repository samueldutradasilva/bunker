# 0009: Atualizar sempre sobe o app, mesmo se o dono o tinha parado

- Status: aceita
- Data: 2026-12-20
- Decidido por: agente, aprovado pelo usuário

## Contexto
Na T07, `bunker apps atualizar <id>` roda `docker compose up -d` com a versão nova. Um app pode ter sido parado pelo dono antes (`bunker apps parar`), e o estado guarda essa marca (`parado`).

## Alternativas
| Opção | A favor | Contra |
|---|---|---|
| A. Atualizar sobe o app e limpa a marca de parado | A atualização só se prova com o app rodando; se a versão nova falhar ao subir, a volta acontece na hora | Um app parado de propósito volta a rodar |
| B. Atualizar troca só as imagens e mantém parado | Respeita a escolha anterior do dono | Uma versão quebrada só aparece quando o dono iniciar, e aí não há volta automática |

## Decisão
A.

## Por quê
O objetivo da T07 é não deixar o dono com uma versão quebrada. Isso só pode ser conferido com o app de pé. O dono pode parar de novo depois.

## Alternativas rejeitadas
B: perde a volta automática. Reconsiderar se aparecer um app que não pode subir fora de hora (por exemplo, um nó Bitcoin que leva horas para sincronizar).

## Consequências
`atualizar` grava `parado: false`. Coberto pelo teste `atualizar_limpa_a_marca_de_parado_pelo_dono`.
