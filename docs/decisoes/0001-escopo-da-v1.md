# 0001: A V1 do Bunker é um sistema operacional próprio em Rust, entregue em 5 marcos

- Status: aceita
- Data: 2026-12-15
- Decidido por: usuário, em entrevista conduzida pelo agente
- Pesquisa: nenhuma; fatos sobre o Umbrel conferidos em https://github.com/getumbrel/umbrel (2026-12-15)

## Contexto
O usuário quer um servidor doméstico inspirado no Umbrel, escrito principalmente em Rust. O Umbrel é licenciado sob PolyForm Noncommercial 1.0.0, então o Bunker se inspira em ideias e design, sem copiar código. O usuário tem experiência mínima em Rust e pediu explicações em formato de tutorial.

## Decisões tomadas na entrevista

| Tema | Decisão | Observação |
|---|---|---|
| Público e licença | Uso pessoal, publicado como código aberto (MIT ou Apache-2.0) | Licença exata fica para o primeiro commit |
| Forma de entrega | Sistema operacional completo (imagem bootável) | O agente recomendou daemon sobre Debian/Ubuntu; o usuário escolheu o SO. A imagem vem no último marco |
| Hardware | Testes na VM `ubuntu-server` do Umbrel; depois um servidor Xeon (ainda sem discos definidos) | ARM/Raspberry Pi fora da V1 |
| Convivência | Roda ao lado do Umbrel atual, sem tocá-lo | |
| Apps | Contêineres Docker, manifesto próprio baseado em Docker Compose | Compatibilidade com a loja do Umbrel fora da V1 |
| Interface | Rust também no frontend (WebAssembly) | Biblioteca decidida na 0002 |
| Acesso | Rede local + Tailscale embutido no SO, HTTPS com certificados do Tailscale | Nenhuma porta aberta para a internet |
| Atualização de apps | Manual, com aviso de versão nova | |
| MCP | Consultar status, logs e apps; instalar (só do catálogo), iniciar, parar, reiniciar; token obrigatório | Remover apps e apagar dados ficam fora do MCP |
| Nome | Bunker; repositório `bunker` na conta pessoal do GitHub do usuário | |

## Marcos da V1
1. Gerenciador de apps (instalar, iniciar, parar, atualizar, remover, logs), testado na VM Ubuntu.
2. Interface web: login de um usuário, painel do sistema, catálogo.
3. Máquinas virtuais (KVM/QEMU): criar a partir de ISO, ligar/desligar, tela no navegador.
4. Servidor MCP.
5. Imagem bootável do SO com tudo acima.

## Catálogo
Primeiros: Escuta (software do usuário, já tem Dockerfile e rota `/saude`), Vaultwarden, Home Assistant.
Depois: Nextcloud, nó Bitcoin (podado na VM, completo no Xeon), Hermes Agent (Nous Research) ligado ao MCP do Bunker.
Excluído pelo usuário: interface de chat do Claude.

## Fora da V1
Vários usuários, Photos, Storage Manager/RAID, backups, GPU, compatibilidade com a loja do Umbrel, snapshots e passagem de dispositivos em VMs, atualização automática de apps, exposição direta à internet.

## Premissas aceitas pelo usuário
- Dados dos apps numa pasta única do sistema (algo como `/bunker/data/<app>`), num disco; pode mudar de volume depois.
- App que cai: o Docker tenta reiniciar; o painel mostra "com problema" e o último log. Sem notificação na V1.

## Critério de sucesso
A imagem do Bunker dá boot no Xeon e os apps do catálogo rodam tão bem quanto no Umbrel, acessíveis com HTTPS de fora de casa pelo Tailscale.

## Pendências do usuário
- Publicar a imagem Docker do Escuta no GitHub Container Registry.
- Criar o repositório `bunker` no GitHub.

## Consequências
- O SO só é construído no marco 5; até lá, tudo é testável num Ubuntu comum, o que mantém o ciclo de teste rápido.
- HTTPS em todos os apps é requisito (microfone do Escuta e apps do Bitwarden exigem).
- Instalar pelo MCP exige trava de catálogo: um assistente de IA não pode instalar nada de fora.
