# 0017: O log na interface é buscado a cada 2 segundos, sem conexão aberta

- Status: proposta (vira aceita com o merge do PR)
- Data: 2026-12-24
- Decidido por: agente
- Relaciona: [0013](0013-acesso-a-interface.md), [0015](0015-api-local-em-socket.md)

## Contexto
A API local já acompanha logs por uma conexão que fica aberta, para o comando `bunker apps logs --seguir`. A interface precisa de algo parecido no celular, onde a conexão cai sempre que a tela apaga.

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. Buscar as últimas 200 linhas a cada 2 s | Cada pedido confere a sessão; volta sozinho quando a tela acende; nada fica aberto | Até 2 s de atraso; um app que escreva mais de 200 linhas em 2 s tem linhas puladas |
| B. Usar a conexão contínua | Linha na hora, nenhuma pulada | Quem já saiu continuaria recebendo; ocupa uma das 4 vagas; precisa de código para religar |

## Decisão
A. A rota da interface devolve só o fim do log e ignora o pedido de seguir. Para ver tudo, o comando `bunker apps logs` continua valendo.

## Consequências
- Sair, ou a sessão vencer, para o log no pedido seguinte.
- O log pode ter dados sensíveis do app. Aparece só para quem entrou, como texto, e o navegador não o guarda (`no-store`).
