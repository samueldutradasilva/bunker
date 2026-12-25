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
| I7 | Remover, com a escolha dos dados | I5 | pronta (decisão 0018) |

A I3 veio cedo porque o risco já existia: um app com "rede do host" alcançava a API sem login.

A conferência manual da I2 é na VM: o CI não abre o endereço do Tailscale de verdade.

## Depois: visual novo (pedido do usuário em 2026-12-24)

Inspiração, sem copiar código, ícones ou imagens (o Umbrel é PolyForm Noncommercial, decisão 0001):
- **CasaOS:** fundo que o dono escolhe, medidas do servidor à esquerda, grade de ícones dos apps no centro.
- **umbrelOS:** barra de atalhos embaixo, busca no centro, ícones arredondados, simplicidade para uso em casa.

Decidido em 2026-12-25 ([0025](../decisoes/0025-visual-novo.md)): a opção C, mistura das duas.

| Etapa | Entrega |
|---|---|
| V1 | Tela inicial, barra, busca, folha de opções, cores novas nos modos claro e escuro. Feita em 2026-12-25 |
| V2 | Escolher o fundo em Ajustes. Feita em 2026-12-25 ([0026](../decisoes/0026-fundos-prontos.md)) |
