# 0024: A tela da máquina é o noVNC, e o Bunker só passa os bytes

- Status: proposta (vira aceita com o merge do PR)
- Data: 2026-12-25
- Decidido por: agente
- Relaciona: [0013](0013-acesso-a-interface.md), [0014](0014-interface-sem-trunk.md), [0020](0020-como-guardar-as-maquinas.md)

## Contexto
Para instalar um sistema é preciso ver a tela da máquina e digitar nela, do computador ou do celular. O QEMU já oferece a tela por VNC, num socket local sem porta aberta.

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. noVNC no navegador, WebSocket no `bunkerd` | Maduro; o servidor não precisa entender VNC | 390 KB de código de terceiros |
| B. Cliente VNC próprio, em Rust | Uma linguagem só | Muito trabalho para refazer o que existe |
| C. Abrir uma porta VNC e usar um programa à parte | Nada a fazer na interface | Porta sem login na rede; não serve no celular |

## Decisão
A. O noVNC fica no repositório, junto num arquivo legível, porque o servidor não tem Node para montá-lo. O CI refaz o arquivo a partir do pacote oficial e compara.

A tela é uma página à parte (`/tela.html`), que só baixa o noVNC quando é aberta. Só ela pode mostrar imagens `data:`, que o noVNC usa para desenhar.

**Quem abre.** A conexão exige a sessão e a mesma origem da página. A conferência de origem é própria: abrir um WebSocket é um GET, que a trava geral deixa passar.

**Quando cai.** A sessão é conferida a cada segundo com a tela aberta. Sair, trocar a senha ou desligar a máquina fecha a tela.

**Teclado do celular.** Ele muda um campo de texto em vez de mandar teclas. A página compara o texto e manda as teclas de um teclado americano.

## Consequências
- O serviço entra no grupo `kvm`, dono do socket da tela.
- Até 8 telas abertas ao mesmo tempo.
- Num sistema instalado com teclado brasileiro, alguns símbolos digitados pelo celular saem trocados. Letras e números, não.
- Sem som, sem copiar e colar entre a máquina e o navegador (fora de escopo na spec).
