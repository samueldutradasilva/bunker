# Linguagem do domínio do Bunker

- **Bunker**: o sistema inteiro (SO + daemon + interface).
- **App**: um software que o usuário instala pelo Bunker e que roda em um ou mais contêineres Docker. Ex.: Escuta, Vaultwarden.
- **Manifesto**: o arquivo que descreve um app para o Bunker (metadados + definição Docker Compose).
- **Catálogo**: a lista de apps que o Bunker sabe instalar. Só apps do catálogo podem ser instalados pelo MCP.
- **Máquina**: uma máquina virtual KVM/QEMU gerenciada pelo Bunker. Não confundir com o servidor físico.
- **Sistema**: um item da lista de ISOs que o Bunker sabe baixar e conferir. Ex.: Debian 13.
- **Disco guardado**: o disco de uma máquina removida sem apagar os dados (`Sobra`, no código). Dele a máquina volta igual.
- **Rede isolada**: a rede das máquinas, que chega à internet e não chega à casa (decisão 0019).
- **Servidor** (ou host): o computador físico ou a VM de testes onde o Bunker roda.
- **Marco**: uma etapa da V1 (ver decisão 0001).
