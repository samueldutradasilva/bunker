# 0020: O libvirt guarda e liga as máquinas; o Bunker só mexe nas que criou

- Status: proposta (vira aceita com o merge do PR)
- Data: 2026-12-24
- Decidido por: agente
- Relaciona: [0004](0004-compose-cli-e-libvirt.md), [0010](0010-servico-dono-dos-dados-e-segredos.md), [0016](0016-operacoes-longas-pela-interface.md)

## Contexto
A 0004 escolheu `virsh` com XML gerado. Faltava dizer quem lembra das máquinas e com que permissão o Bunker fala com o libvirt.

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. Máquina definida no libvirt (`define`), ligada com o servidor por `autostart` | Volta sozinha depois de reiniciar, mesmo com o `bunkerd` fora do ar; um lugar só para a verdade | O dono pode mudar por fora, com `virsh` |
| B. Máquina passageira (`create`), definição no Bunker, como no Umbrel | Controle total | O Bunker precisa religar tudo ao subir, e há dois estados para manter iguais |

## Decisão
A. O nome no libvirt começa com `bunker-` e o Bunker ignora as outras. O XML sai de uma função pura, com cada texto do dono validado antes. Pela interface ninguém manda XML nem caminho de arquivo.

O serviço entra nos grupos `libvirt` (para o `virsh`) e `kvm` (para abrir o socket da tela). O grupo `libvirt` equivale a root, como o `docker` que ele já tem.

## Consequências
- Não há poder novo em relação ao que o `bunkerd` já podia pelo Docker, mas são mais caminhos até ele.
- Se o dono apagar a máquina por fora, ela some da tela, e o disco que sobrar aparece como sobra.
