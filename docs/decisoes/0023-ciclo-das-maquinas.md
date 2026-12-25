# 0023: Ciclo de vida das máquinas: o que guarda, o que limita e quem lê o disco

- Status: proposta (vira aceita com o merge do PR)
- Data: 2026-12-25
- Decidido por: agente
- Relaciona: [0018](0018-remover-pela-interface.md), [0020](0020-como-guardar-as-maquinas.md), [0021](0021-isolamento-sempre-conferido.md)

## Contexto
A 0020 deixou o libvirt como dono da lista de máquinas. Faltava decidir o que acontece ao remover, como impedir que as máquinas derrubem o servidor e como o QEMU, que roda como outro usuário, chega ao disco dentro da pasta do Bunker.

## Decisões

**Remover guarda o disco.** Como nos apps (0018), apagar exige o nome escrito, conferido no servidor. A descrição da máquina fica ao lado do disco, então "Trazer de volta" a refaz igual. Só se remove máquina desligada.

**Limites com 2 GB de folga, de memória e de disco.** A memória soma as máquinas ligadas. O disco cresce com o uso, então conta também o que já foi prometido às outras e ainda não foi ocupado. "Ligar junto com o servidor" tem a mesma conta de memória, porque nessa hora quem liga é o libvirt, sem perguntar ao Bunker.

**O QEMU atravessa a pasta, sem listar.** Uma permissão extra (ACL) em `/var/lib/bunker`, só para o usuário `libvirt-qemu`.

| Opção para o disco | A favor | Contra |
|---|---|---|
| A. ACL de travessia na pasta do Bunker | Uma linha no instalador; os apps continuam fechados | Depende do pacote `acl` |
| B. Pôr o QEMU no grupo `bunker` | Simples | Uma máquina que escapasse leria os segredos dos apps |
| C. Pasta fora de `/var/lib/bunker` | Separação total | Mais um lugar para cópias de segurança e permissões |

**Cada mudança vai até o fim**, mesmo se a página fechar no meio.

## Consequências
- O disco prometido não pode passar do livre, mesmo que as máquinas usem pouco.
- Uma máquina criada continua ligando depois de o ISO ser apagado.
- O dono ainda pode mudar a máquina por fora, com `virsh`. O Bunker mostra o que o libvirt disser.
- Máquinas usam BIOS. O Windows, na M5, vai precisar de UEFI e TPM.
