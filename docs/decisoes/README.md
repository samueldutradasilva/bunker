# Decisões

| Nº | Decisão | Decidido por | Data | Status | Pesquisa |
|---|---|---|---|---|---|
| 0001 | Escopo da V1: SO próprio em Rust, 5 marcos | usuário | 2026-12-15 | aceita | — |
| 0002 | Interface em Leptos (CSR) servida pelo axum | agente, aprovado pelo usuário | 2026-12-15 | aceita | [interface-web-rust](../pesquisa/2026-12-15-interface-web-rust.md) |
| 0003 | Imagem Debian + Rugix (A/B com rollback) | agente, aprovado pelo usuário | 2026-12-15 | aceita | [imagem-do-sistema](../pesquisa/2026-12-15-imagem-do-sistema.md) |
| 0004 | Apps via `docker compose` + bollard; VMs via libvirt/virsh + noVNC | agente, aprovado pelo usuário | 2026-12-15 | aceita | [conteineres-e-vms](../pesquisa/2026-12-15-conteineres-e-vms.md) |
| 0005 | MCP com `rmcp` em `/mcp` e token por agente | agente, aprovado pelo usuário | 2026-12-15 | aceita | [servidor-mcp](../pesquisa/2026-12-15-servidor-mcp.md) |
| 0006 | Nome HTTPS por app (Tailscale Services); licença Apache-2.0 | usuário | 2026-12-15 | aceita | docs do Tailscale |
| 0007 | Validador de manifestos por lista de permitidos | agente | 2026-12-15 | aceita | — |
| 0008 | Testes com Docker real na VM do Umbrel, por runner próprio | usuário | 2026-12-17 | aceita | — |
| 0009 | Atualizar sempre sobe o app, mesmo parado pelo dono | agente, aprovado pelo usuário | 2026-12-20 | aceita | — |
| 0010 | bunkerd com usuário próprio + CAP_CHOWN; dono dos dados e segredos no manifesto | usuário | 2026-12-20 | aceita | — |
| 0011 | Operador do Tailscale na VM é o serviço `bunker`; teste real do Tailscale sai do CI | usuário | 2026-12-20 | aceita | — |
| 0012 | Integração com agentes: painel descrito por dados e ações por classe de risco | usuário (o quê), agente (como) | 2026-12-23 | proposta | [servidor-mcp](../pesquisa/2026-12-15-servidor-mcp.md) |
| 0013 | Interface em porta própria, senha definida no servidor, só pelo Tailscale | agente | 2026-12-23 | proposta | — |
| 0014 | Interface montada com `wasm-bindgen`, sem o Trunk | agente | 2026-12-23 | proposta | — |
| 0015 | API local num socket Unix, para o root e o grupo `bunker-dono` | usuário, por proposta do agente | 2026-12-23 | aceita | — |
| 0016 | Instalar e atualizar pela interface rodam no servidor; permissão nova na atualização pede confirmação | agente | 2026-12-24 | aceita | — |
| 0017 | O log na interface é buscado a cada 2 s, sem conexão aberta | agente | 2026-12-24 | aceita | — |
| 0018 | Remover pela interface mantém os dados; apagar exige o nome do app, conferido no servidor | usuário, por proposta do agente | 2026-12-24 | aceita | — |
| 0019 | Máquinas virtuais navegam, mas não alcançam a casa, por regra própria do nftables | usuário (o quê), agente (como) | 2026-12-24 | aceita | [conteineres-e-vms](../pesquisa/2026-12-15-conteineres-e-vms.md) |
| 0020 | O libvirt guarda e liga as máquinas; o Bunker só mexe nas que criou | agente | 2026-12-24 | aceita | [conteineres-e-vms](../pesquisa/2026-12-15-conteineres-e-vms.md) |
| 0021 | A rede das máquinas só liga com a regra de isolamento, reposta a cada minuto | agente | 2026-12-24 | aceita | — |
| 0022 | Os sistemas das máquinas são baixados pelo `curl`; só o arquivo conferido ganha o nome definitivo | usuário (lista pronta), agente (como) | 2026-12-25 | aceita | — |
| 0023 | Remover guarda o disco; 2 GB de folga; o QEMU atravessa a pasta do Bunker sem listar | agente | 2026-12-25 | aceita | — |
| 0024 | A tela da máquina é o noVNC, numa página à parte; o Bunker só passa os bytes | agente | 2026-12-25 | aceita | — |
| 0025 | Tela inicial de atalhos, com barra embaixo, busca e folha de opções | usuário (arranjo e cores), agente (o resto) | 2026-12-25 | aceita | — |
| 0026 | O fundo é escolhido entre desenhos prontos e faz parte do painel | usuário, por proposta do agente | 2026-12-25 | aceita | — |
| 0027 | A máquina nasce de uma imagem oficial já instalada, com a conta, o teclado e, se o dono quiser, a área de trabalho | usuário (o quê), agente (como) | 2026-12-25 | aceita | — |
| 0028 | O terminal da máquina é a porta serial dela, como texto que dá para copiar | usuário (o quê), agente (como) | 2026-12-26 | aceita | — |
| 0029 | Quatro fotos prontas de fundo, com versão de dia e de noite | usuário (o quê), agente (como) | 2026-12-26 | aceita | — |
| 0030 | O modo claro ou escuro é escolhido em Ajustes e vale para cada aparelho | usuário (o quê), agente (como) | 2026-12-27 | proposta | — |
| 0031 | Painéis de vidro fosco, com o fundo aproximado do tom do painel para o texto continuar legível | usuário (o quê), agente (como) | 2026-12-27 | proposta | — |
