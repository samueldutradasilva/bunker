# Plano: Máquinas virtuais (marco 3)

- Spec: [maquinas-virtuais](../specs/maquinas-virtuais.md)
- Data: 2026-12-24
- Execução: uma fatia por vez, cada uma num PR. Fatia nova só com o CI verde.

| Fatia | Entrega | Pronta quando | Bloqueada por |
|---|---|---|---|
| M1 | O Bunker diz se o servidor roda máquinas e o que falta. O instalador cria a rede e a regra de isolamento | O teste do convidado barra casa, Tailscale e servidor, e o controle sem a regra alcança os três | nenhuma |
| M2 | Lista de sistemas: baixar, conferir e apagar ISO, com progresso | ISO adulterada some e o erro aparece; disco cheio avisa antes | M1 |
| M3 | Criar, ligar, desligar, forçar, reiniciar, ligar com o servidor e remover | Nome malicioso não vira XML; limite de memória recusa; apagar disco exige o nome | M2 |
| M4 | Tela no navegador | Sem sessão ou de outra página não conecta; sair derruba a tela aberta | M3 |
| M4b | Sistema já instalado, com usuário, senha, teclado e janelas escolhidos na ficha | No CI, a máquina aceita a senha escolhida, desliga com `sudo` e entra de novo na segunda vez; a área de trabalho abre | M4 |
| M5 | Windows 11, com envio da ISO | O instalador do Windows abre num servidor com KVM | M4 |
| M6 | Máquina descartável | Arquivo criado some ao voltar ao ponto limpo; a base não muda | M4 |

M1 foi implementada em 2026-12-24 (decisão 0021). Conferida na VM do dono em 2026-12-25: "pronto para máquinas virtuais".

M2 foi implementada em 2026-12-25 (decisão 0022).

M3 foi implementada em 2026-12-25 (decisão 0023).

M4 foi implementada em 2026-12-25 (decisão 0024). Falta instalar um Linux inteiro à mão, na VM do dono.

M4 é o primeiro ponto em que dá para instalar um Linux inteiro. A conferência à mão é na VM de testes do dono, que oferece KVM (visto em 2026-12-24). A do Windows, na M5, espera mais memória e disco.

M4b foi implementada em 2026-12-25 (decisão 0027), depois de o dono achar o instalador difícil.

Em 2026-12-26 entrou o terminal no navegador, com copiar e colar (decisão 0028), a pedido do dono.
