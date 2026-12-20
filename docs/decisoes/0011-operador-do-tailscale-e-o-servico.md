# 0011: Na VM, o operador do Tailscale é o serviço `bunker`; o teste real do Tailscale sai do CI

- Status: aceita
- Data: 2026-12-20
- Decidido por: usuário (P4 a)

## Contexto
Publicar um endereço HTTPS (`tailscale serve --service`) exige root ou o operador do Tailscale. O operador é um único usuário (`tailscale set --operator=<usuário>`). Até a T08, o operador da VM era o `bunker-ci` (runner), para o teste `tailscale_real`. Pela decisão 0010, o `bunkerd` roda como `bunker`.

## Alternativas
| Opção | A favor | Contra |
|---|---|---|
| **a. Operador = `bunker` (o serviço)** | o serviço publica de verdade; CI e serviço continuam separados | o teste automático `tailscale_real` deixa de rodar no CI |
| b. Runner roda como `bunker` | mantém o teste | o CI passa a ter acesso aos dados reais dos apps |
| c. Serviço roda como `bunker-ci` | simples | desfaz a separação da decisão 0010 |

## Decisão
a.

## Por quê
O teste automático serviu para acertar o formato do `tailscale serve` e da aprovação, e isso já está coberto pelos testes com executor falso. A prova que vale daqui para frente é o serviço publicando os apps de verdade, no aceite do marco.

## Consequências
- `scripts/instalar-bunker.sh` roda `tailscale set --operator=bunker`.
- O passo `tailscale_real` saiu de `.github/workflows/docker-real.yml`; o arquivo de teste fica, para rodar à mão.
- Vale só para a VM de testes; no Xeon não há runner.
