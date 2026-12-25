# Plano: Interface web (marco 2)

- Spec: [interface-web](../specs/interface-web.md)
- Data: 2026-12-23
- Execução: uma fatia por vez.

| Fatia | Entrega | Bloqueada por | Situação |
|---|---|---|---|
| I1 | Login, lista de apps com estado e endereço, iniciar, parar e reiniciar | nenhuma | pronta |
| I2 | Publicar a interface no Tailscale na VM e usar do celular | I1, dono na VM | pronta: aberta do celular do dono em 2026-12-24 |
| I3 | API local fechada para os apps: só a CLI e a interface alcançam | I1 | pronta (decisão 0015) |
| I4 | Processador, memória e disco, em blocos que o dono arruma, com desfazer | I1 | pronta |
| I5 | Catálogo: instalar, com o aviso de permissões, e atualizar | I1 | pronta (decisão 0016) |
| I6 | Logs ao vivo | I1 | pronta (decisão 0017) |
| I7 | Remover, com a escolha dos dados | I5 | em PR (decisão 0018) |

A I3 veio cedo porque o risco já existia: um app com "rede do host" alcançava a API sem login.

A conferência manual da I2 é na VM: o CI não abre o endereço do Tailscale de verdade.
