# 0016: Instalar e atualizar pela interface rodam no servidor, e permissão nova pede confirmação

- Status: proposta (vira aceita com o merge do PR)
- Data: 2026-12-24
- Decidido por: agente
- Relaciona: [0009](0009-atualizar-sobe-o-app.md), [0012](0012-integracao-agentica-no-bunker.md), [0013](0013-acesso-a-interface.md)

## Contexto
Baixar uma imagem leva minutos. No servidor HTTP que usamos, quando o celular apaga a tela e a conexão cai, o pedido é cancelado no meio, e o `docker` que ele chamou morre junto. O app ficaria pela metade.

Ao desenhar a tela, apareceu outro ponto: a instalação confere as permissões especiais, mas a atualização não conferia. Uma versão nova que passasse a pedir a rede do servidor receberia essa permissão sem o dono saber.

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. Tarefa no servidor, resposta imediata e lista de operações | Sobrevive à tela apagada; os outros aparelhos também veem | Um estado a mais, na memória |
| B. Manter a conexão aberta até o fim | Nenhum código novo | É o defeito descrito acima |
| C. Fila guardada em disco | Sobrevive a reinício do `bunkerd` | Complexo demais para um dono e poucos apps |

## Decisão
A. O pedido confere o que dá para conferir na hora (catálogo, permissão, app já instalado), começa a operação e responde 202. A página acompanha em `GET /api/operacoes`. A que falha fica na lista, com o motivo, até o dono dispensar ou tentar de novo.

O arquivo de estado passa a guardar as permissões que o dono confirmou em cada app. A atualização recusa a versão que pede algo fora dessa lista até haver confirmação, na tela ou com `--permitir`.

## Consequências
- Apps instalados antes desta versão não têm a lista: quem já usa permissão especial (hoje, o Home Assistant) confirma mais uma vez na próxima atualização.
- Se o `bunkerd` reiniciar no meio, a operação some da lista e o dono precisa pedir de novo.
- O comando `bunker` continua esperando o fim: interromper com Ctrl+C ainda cancela no meio.
- Pouco espaço em disco só gera aviso. O tamanho das imagens não é conhecido antes de baixar.
