# 0006: Cada app tem um nome HTTPS próprio via Tailscale Services; o código é Apache-2.0

- Status: aceita
- Data: 2026-12-15
- Decidido por: usuário
- Pesquisa: documentação do Tailscale (consultada em 2026-12-15): https://tailscale.com/docs/features/tailscale-services, https://tailscale.com/docs/reference/tailscale-cli/serve

## Contexto
HTTPS é requisito (0001). Havia duas formas: uma porta por app no nome da máquina, ou um nome por app.

## Alternativas
| Opção | A favor | Contra |
|---|---|---|
| A. Porta por app (`bunker.<tailnet>.ts.net:8443`) | Funciona só com `tailscale serve`, sem configuração no painel | Endereços difíceis de lembrar |
| B. Nome por app (Tailscale Services, `escuta.<tailnet>.ts.net`) | Endereços legíveis; regra de acesso por app | Exige Tailscale ≥ 1.86, máquina com tag, definir cada Service e aprovar o host no painel |

## Decisão
B, escolhida pelo usuário. Licença do código: Apache-2.0.

## Consequências
- No marco 1, criar o Service e aprovar o host no painel é manual; o `bunkerd` mostra os passos. Automatizar pela API do Tailscale fica para depois e exigirá uma credencial da API, tratada como segredo.
- Um app instalado sem o Service aprovado fica rodando mas sem endereço; o estado mostra "aguardando Tailscale".
- A falha "Service não aparece" costuma ser tag ausente (relato de usuário em itsfoss.com/tailscale-services): o diagnóstico do `bunkerd` deve checar a tag.
