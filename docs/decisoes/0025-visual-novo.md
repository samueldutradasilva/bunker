# 0025: Tela inicial de atalhos, com barra embaixo e uma folha de opções

- Status: aceita (merge do PR 24, 2026-12-25)
- Data: 2026-12-25
- Decidido por: usuário (arranjo e cores), agente (o resto)
- Relaciona: [0002](0002-interface-leptos-csr.md), [0012](0012-integracao-agentica-no-bunker.md), [0014](0014-interface-sem-trunk.md)

## Contexto
O usuário pediu um visual inspirado no CasaOS (medidas ao lado, ícones no centro) e no umbrelOS (barra embaixo, busca, ícones arredondados). Tudo morava numa página só, que com as máquinas ficou comprida.

## Alternativas
Três desenhos, no computador e no celular:

| Opção | A favor | Contra |
|---|---|---|
| A. Medidas ao lado, apps no centro | Mais informação de uma vez | Sem busca nem barra; no celular, os comandos ficam longe do polegar |
| B. Só ícones, com barra embaixo | A mais limpa | Memória e disco a um toque de distância; não mostra o estado do app |
| C. Mistura das duas | Estado de tudo ao abrir; barra perto do polegar | Mais elementos na tela |

## Decisão
C, com as cores de A e B juntas: verde e azul acinzentado, menta e laranja. O modo claro ou escuro segue o aparelho.

- **Quatro seções com endereço próprio** (`#inicio`, `#instalar`, `#maquinas`, `#ajustes`), para o botão de voltar do celular funcionar.
- **Tocar no atalho abre o app** ou a tela da máquina. Os três pontos abrem uma folha com o resto: reiniciar, parar, log, atualizar, remover.
- **O painel da 0012 continua valendo.** Ele diz o que aparece no início e em que ordem. A largura dos blocos não tem mais efeito; o campo fica guardado para uma volta de versão.
- **Os ícones são nossos**, sem usar o logotipo de nenhum projeto. App sem desenho aparece com a primeira letra.
- **A fonte Figtree** (licença OFL, 19 KB) vai junto no repositório: a página não busca nada de fora.

O aviso de app com problema fica no topo de todas as seções.

## Consequências
- A interface passou de 210 para 243 KB comprimida; o limite é 300.
- App novo no catálogo precisa de um desenho em `interface/src/icones.rs`, ou fica com a letra.
- Trocar o fundo ficou para a etapa seguinte (decisão [0026](0026-fundos-prontos.md)).
