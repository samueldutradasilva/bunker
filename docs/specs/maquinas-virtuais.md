# Spec: Máquinas virtuais (V1, marco 3)

- Status: aceita
- Data: 2026-12-24
- Decisões: [0004](../decisoes/0004-compose-cli-e-libvirt.md), [0019](../decisoes/0019-rede-das-maquinas.md), [0020](../decisoes/0020-como-guardar-as-maquinas.md), [0021](../decisoes/0021-isolamento-sempre-conferido.md), [0022](../decisoes/0022-baixar-sistemas.md), [0023](../decisoes/0023-ciclo-das-maquinas.md), [0024](../decisoes/0024-tela-no-navegador.md), [0027](../decisoes/0027-sistema-pronto.md)

## Problema
Alguns programas não cabem num contêiner: um Windows, um Linux inteiro para experimentar, ou um agente que o dono não quer perto dos outros apps. Hoje isso exige outro computador ou o painel do Umbrel.

## Solução
Uma parte "Máquinas" no Bunker. O dono escolhe um sistema da lista, diz quanto de memória e disco quer, e instala vendo a tela no navegador. A máquina navega na internet, mas não alcança a casa.

## Histórias
1. Saber se o servidor consegue rodar máquinas virtuais e, se não, o que falta.
2. Escolher um sistema da lista. O Bunker baixa do site oficial e confere o arquivo.
3. Criar uma máquina com nome, memória, processadores e disco, com limites que não derrubem o servidor.
4. Ver e usar a tela no navegador, do computador ou do celular.
5. Ligar, desligar com calma, forçar o desligamento e reiniciar.
6. Escolher se ela liga junto com o servidor.
7. Remover, mantendo o disco, ou apagar o disco escrevendo o nome da máquina.
8. Instalar o Windows 11 com a ISO que o dono baixou da Microsoft.
9. Ter uma máquina descartável, que volta ao ponto limpo com um toque.
10. Ler um aviso claro quando falta disco ou memória, quando a ISO chega corrompida ou quando o libvirt está fora do ar.

## Decisões de implementação
- **Disponibilidade.** Ao abrir a tela, o Bunker confere o KVM, o libvirt, a rede `bunker` e a regra de isolamento. Faltou algo, mostra o quê e não oferece criar.
- **Lista de sistemas.** Arquivo no catálogo, com nome, endereço HTTPS, tamanho e SHA-256. Começa com Ubuntu Server 26.04 e Debian 13. O dono não digita endereço. Desde a decisão 0027, os dois também vêm já instalados, e os instaladores ficam para quem quer fazer à mão.
- **Operações longas.** Baixar ISO e criar disco usam o mecanismo da decisão 0016, com progresso.
- **Limites.** A soma da memória das máquinas ligadas deixa 2 GB livres para o servidor. O disco cresce com o uso, mas o tamanho pedido precisa caber no espaço livre.
- **Tela.** noVNC servido pelo próprio Bunker, com versão e SHA-256 fixos. Uma conexão WebSocket, com a sessão da interface e a mesma conferência de origem, liga o navegador ao socket da máquina. Ela cai quando a sessão acaba.
- **Windows.** TPM virtual e inicialização segura, disco e rede em aparelhos que o Windows reconhece sem driver extra. A ISO chega por envio, porque o link da Microsoft vence em 24 horas.
- **Descartável.** O sistema instalado vira uma base só de leitura, e o uso fica numa camada que o Bunker joga fora.

## Testes
| O que provar | Como |
|---|---|
| XML certo, e nenhum texto do dono vira XML ou caminho | Unidade, função pura |
| Ações, travas, limites e erros | `virsh` de mentira, como já se faz com o `docker` |
| Isolamento da rede | Convidado iPXE de verdade no CI, sem KVM, com caso de controle |
| A tela chega ao navegador e cai ao sair | Navegador, contra um servidor VNC de mentira |
| Instalar um sistema inteiro | À mão, num servidor com KVM |

## Segurança
- **Entradas não confiáveis:** nome e tamanhos vindos da página; a ISO; tudo o que a máquina manda pela tela e pela rede.
- **Máquina contra a casa:** decisão 0019, com teste adversarial e controle.
- **Tela:** sem sessão, ou vinda de outra página, a conexão é recusada. Nenhuma porta de VNC fica aberta.
- **ISO:** a que não bate com o SHA-256 é apagada. A enviada pelo dono não tem conferência, e a tela diz isso.
- **Servidor cheio:** limites de memória, disco e tamanho de envio.
- Uma falha no próprio QEMU ou no KVM pode deixar a máquina escapar. O que reduz isso é atualizar o servidor; o Bunker não promete proteção contra esse caso.

## Agentes
Integração desligada. O usuário vai pesquisar e redesenhar essa parte antes. O que fica preparado: as ações passam por uma camada única de serviço, com as mesmas classes de risco da decisão 0012, e existe a máquina descartável. Nenhum agente entra nela neste marco.

## Fronteiras
- **Sempre:** `virsh` com argumentos em lista; só máquinas com nome `bunker-`.
- **Perguntar antes:** abrir porta, ligar a máquina à rede da casa, passar um aparelho do servidor para ela.
- **Nunca:** aceitar XML, caminho ou endereço de ISO vindo da página.

## Critérios de sucesso
1. Num servidor com KVM, do toque em "Criar" até a tela do instalador do Debian em menos de 1 minuto, com a ISO já baixada.
2. De dentro da máquina, a internet responde, e nem o roteador, nem o Tailscale, nem o servidor respondem.
3. A máquina marcada para ligar com o servidor volta sozinha depois de reiniciar.
4. A interface segue abaixo de 300 KB comprimida. O noVNC só é baixado ao abrir a tela.
5. Sem KVM, a página explica o que falta e o resto do Bunker funciona como antes.

## Fora de escopo
- Rede da casa, IPv6 e porta aberta para a máquina: o usuário escolheu isolada.
- Passar placa de vídeo, USB ou disco do servidor: decisão 0001.
- Cópias no tempo com nome e data: só existe o ponto limpo da máquina descartável.
- Som, área de transferência e pasta compartilhada.
- Rodar sem KVM: lento demais, e o usuário preferiu esperar o Xeon.

## Perguntas em aberto
- **Respondida em 2026-12-24:** a VM do Umbrel oferece KVM (`/dev/kvm` presente, 8 processadores, Ubuntu 26.04). A conferência à mão com Linux é nela.
- O Windows 11 pede 4 GB de memória e 64 GB de disco. Não cabe na VM de testes atual (5,8 GB e 42 GB): a M5 espera mais espaço ou o Xeon.
