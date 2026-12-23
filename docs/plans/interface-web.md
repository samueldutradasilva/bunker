# Plano: Interface web (marco 2)

- Spec: [interface-web](../specs/interface-web.md)
- Data: 2026-12-23
- Execução: uma fatia por vez.

| Fatia | Entrega | Bloqueada por | Situação |
|---|---|---|---|
| I1 | Login, lista de apps com estado e endereço, iniciar, parar e reiniciar | nenhuma | em PR |
| I2 | Publicar a interface no Tailscale na VM e usar do celular | I1, dono na VM | |
| I3 | API local fechada para os apps: só a CLI e a interface alcançam | I1 | |
| I4 | Processador, memória e disco, em blocos que o dono arruma, com desfazer | I1 | |
| I5 | Catálogo: instalar, com o aviso de permissões, e atualizar | I1 | |
| I6 | Logs ao vivo | I1 | |
| I7 | Remover, com a escolha dos dados | I5 | |

A I3 vem cedo porque o risco já existe hoje: um app com "rede do host" alcança a API sem login. Caminho provável: trocar a porta 7171 por um socket Unix que só o dono e o serviço abrem. Muda como a CLI é usada (com `sudo` ou por um grupo), então passa pelo dono antes.

A conferência manual da I2 é na VM: o CI não abre o endereço do Tailscale de verdade.
