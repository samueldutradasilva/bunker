# Mapa de capacidades da V1

Cada linha é um módulo com spec própria, escrita na ordem das dependências.

| # | Módulo | O que entrega | Depende de | Marco |
|---|---|---|---|---|
| 1 | Gerenciador de apps | Daemon `bunkerd`, catálogo, manifesto, instalar/iniciar/parar/reiniciar/atualizar/remover, logs, API HTTP local, CLI `bunker`, HTTPS dos apps pelo Tailscale | — | 1 |
| 2 | Interface web | Login de um usuário, painel do sistema em blocos ajustáveis (decisão 0012), catálogo, logs ao vivo; API passa a aceitar acesso remoto autenticado | 1 | 2 |
| 3 | Máquinas | VMs via libvirt: criar por ISO, ligar/desligar, tela no navegador | 1, 2 | 3 |
| 4 | Servidor MCP | `/mcp` com tokens por agente, escopos ler/agir/desenvolvedor, propostas confirmadas na interface (decisão 0012), auditoria | 1 (e o login de 2 para criar tokens) | 4 |
| 5 | Imagem do SO | Debian + Rugix A/B, watchdog, primeira configuração com Tailscale | 1–4 | 5 |
