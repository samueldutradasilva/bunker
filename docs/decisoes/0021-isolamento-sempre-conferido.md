# 0021: A rede das máquinas só liga com a regra, e a regra é reposta a cada minuto

- Status: proposta (vira aceita com o merge do PR)
- Data: 2026-12-24
- Decidido por: agente
- Relaciona: [0019](0019-rede-das-maquinas.md), [0010](0010-servico-dono-dos-dados-e-segredos.md)

## Contexto
A 0019 pede um serviço que carregue a regra antes do `bunkerd`. Faltavam dois casos. O libvirt liga máquinas sozinho quando o servidor reinicia, e pode fazer isso antes da regra. E qualquer programa que rode `nft flush ruleset`, como o `nftables.service` do Ubuntu ao reiniciar, apaga a regra enquanto o serviço continua "ativo".

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. Gancho do libvirt na partida da rede, mais um timer que repõe a regra a cada minuto e toca um arquivo | A rede não liga se a regra falhar; o `bunkerd` confere sem poder novo | Até 1 minuto sem regra se outro programa a apagar |
| B. Só um serviço que carrega ao ligar o servidor | Mais simples | Não percebe a regra apagada; depende da ordem de partida |
| C. Tabela do nftables com dono (`flags owner`) | Outro programa não consegue apagar | Exige um processo segurando a tabela, e se ele cair a regra vai junto |
| D. Dar ao `bunkerd` o poder de ler o firewall (`CAP_NET_ADMIN`) | Confere na hora | O mesmo poder deixa mudar toda a rede do servidor |

## Decisão
A. O gancho carrega a regra e, se não conseguir, o libvirt recusa ligar a rede. O timer repõe a tabela inteira de uma vez, sem intervalo. O `bunkerd` considera o isolamento perdido quando o arquivo tem mais de 150 segundos, e a página mostra isso.

O instalador só prepara as máquinas onde existe `/dev/kvm`. Se essa parte falhar, os apps seguem funcionando.

## Consequências
- Uma regra apagada por fora deixa as máquinas sem isolamento por até 1 minuto.
- O libvirt só descobre um gancho novo ao ligar, então o roteiro o reinicia quando o gancho muda. As máquinas ligadas continuam.
- O serviço `bunker` entra no grupo `libvirt` já nesta fatia. O grupo `kvm` fica para a tela (M4).
- O pacote do Ubuntu traz também a rede `default` do libvirt, sem isolamento. O Bunker não a usa.
