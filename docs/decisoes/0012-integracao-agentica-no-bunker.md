# 0012: O Bunker segue o padrão de integração com agentes, com tela descrita por dados

- Status: proposta (vira aceita com o merge do PR)
- Data: 2026-12-23
- Decidido por: usuário (o quê: agente pessoal, tela ajustável, canal do desenvolvedor), agente (o desenho)
- Complementa: decisão 0005, que continua valendo para protocolo e token

## Contexto
A decisão 0005 já prevê um servidor MCP no marco 4, com escopos ler e agir. O usuário agora quer também que a tela mude a pedido e que o desenvolvedor tenha um canal próprio. A interface web (marco 2) ainda não foi escrita, então dá para prever isso sem refazer nada.

## Alternativas
| Opção | A favor | Contra |
|---|---|---|
| A. Manter o MCP no marco 4 e preparar a base nos marcos 1 e 2 | Não atrasa o que está em curso; a base sai de graça | O agente só chega no marco 4 |
| B. Antecipar o MCP para antes da interface | Agente mais cedo | Tokens são criados na interface, que não existiria |

## Decisão
A.

| Marco | O que entra |
|---|---|
| 2, interface web | O painel nasce como lista de blocos validada no `bunker-core` (quais, em que ordem, tamanho), guardada por usuário, com desfazer e voltar ao padrão. Avisos de app com problema e o estado do sistema são fixos |
| 4, servidor MCP | O catálogo da 0005, mais `ver_painel` e `ajustar_painel` (reversíveis) e `diagnostico` com escopo próprio de desenvolvedor |

O escopo "agir" da 0005 se divide por risco:

| Ação | Classe |
|---|---|
| Iniciar app parado | Direta |
| Parar, reiniciar, instalar do catálogo e atualizar | Proposta, confirmada na interface. O dono pode liberar a execução direta por agente e por app |
| Remover app, apagar dados, mudar rede, segredos ou tokens | Fora do catálogo |

## Por quê
Logs de apps são texto que qualquer um pode escrever, e o agente os lê. Com execução direta, uma linha de log bem escrita poderia parar o Vaultwarden. A confirmação corta esse caminho, e a liberação por app devolve a rapidez onde o risco é baixo.

## Consequências
- A 0005 dava ao escopo "agir" execução direta. Esta decisão restringe o padrão e mantém a execução direta como escolha do dono.
- A spec do marco 2 precisa da seção "Agentes" e do catálogo de blocos do painel.
- Atualizar já existe no marco 1 e não estava na lista da 0005; entra como proposta.
