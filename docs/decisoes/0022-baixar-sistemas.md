# 0022: Quem baixa os sistemas é o `curl`, e só o arquivo conferido ganha o nome definitivo

- Status: aceita (merge do PR 21, 2026-12-25)
- Data: 2026-12-25
- Decidido por: usuário (lista pronta), agente (como)
- Relaciona: [0016](0016-operacoes-longas-pela-interface.md), [0020](0020-como-guardar-as-maquinas.md)

## Contexto
O usuário escolheu uma lista pronta de sistemas. Os arquivos têm de 0,7 a 2,7 GB, vêm de espelhos escolhidos pela distribuição, e a conexão de casa pode cair no meio.

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. `curl` como processo, SHA-256 no `bunkerd` | Já existe no servidor; continua de onde parou; o `bunkerd` segue sem código de TLS | Progresso medido pelo tamanho do arquivo |
| B. Biblioteca HTTP com TLS no `bunkerd` | Progresso direto | Dezenas de dependências num serviço que pode muito |
| C. Deixar o libvirt baixar | Nada a fazer | Ele não baixa por HTTPS |

## Decisão
A. O download fica com o nome `.parcial` até bater com o SHA-256 da lista. O que tem nome `.iso` foi conferido. Se não bate, é apagado.

A lista guarda dois endereços por sistema, porque a distribuição muda a versão antiga de lugar quando sai uma nova. O SHA-256 foi tirado da lista assinada pela distribuição. O workflow "Sistemas" confere isso de novo quando o arquivo muda e uma vez por semana, e avisa quando há versão nova.

Um download por vez, com 2 GB de folga no disco. Cancelar apaga o pedaço.

## Consequências
- Se o `bunkerd` reiniciar, o download para. Ao tocar em "Baixar" de novo, continua.
- Versão nova de um sistema chega com a atualização do Bunker. Ao terminar de baixá-la, a antiga sai do disco.
- Os arquivos ficam em `/var/lib/bunker/sistemas`, e o usuário do QEMU chega a eles pela permissão da decisão [0023](0023-ciclo-das-maquinas.md).
