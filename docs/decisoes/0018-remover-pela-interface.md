# 0018: Remover pela interface mantém os dados, e apagar exige o nome do app

- Status: aceita
- Data: 2026-12-24
- Decidido por: usuário, por proposta do agente
- Relaciona: [0012](0012-integracao-agentica-no-bunker.md), [0016](0016-operacoes-longas-pela-interface.md)

## Contexto
A pasta de um app pode guardar as senhas da casa (Vaultwarden). Apagá-la não tem volta, e no celular é fácil tocar no botão errado.

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. Remover mantém; apagar pede o nome do app, conferido no servidor | Um toque errado não apaga nada; um pedido malfeito também não | Mais um passo quando a intenção é mesmo apagar |
| B. Pergunta "tem certeza?" | Simples | Vira toque automático |
| C. Apagar só pela linha de comando | Mais seguro | Obriga a abrir o terminal |

## Decisão
A. O pedido leva o nome escrito pelo dono, e o servidor recusa se for diferente do app. Corpo vazio ou com campo desconhecido também é recusado. O `?apagar_dados=true` da API local não vale na interface.

## Consequências
- Remover segue como operação no servidor (decisão 0016). Se o app sair mas os dados não puderem ser apagados, o motivo fica na tela.
- Para agentes, nada muda: remover e apagar dados continuam fora do catálogo deles (decisão 0012).
- Os dados que ficam ocupam disco sem aparecer na tela. Para apagá-los depois: `bunker apps remover <app> --apagar-dados`.
