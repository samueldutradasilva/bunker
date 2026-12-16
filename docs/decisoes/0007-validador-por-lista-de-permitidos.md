# 0007: O validador de manifestos aceita só o que está numa lista de permitidos

- Status: aceita
- Data: 2026-12-15
- Decidido por: agente (para revisão do usuário no PR da T02)
- Pesquisa: decisão 0004 (controlar o Docker equivale a root); spec do gerenciador de apps, seção Segurança

## Contexto
A spec listava chaves perigosas para recusar (`privileged`, `cap_add`, `devices`...). Ao escrever o validador, apareceram caminhos que essa lista não cobria.

## Alternativas
| Opção | A favor | Contra |
|---|---|---|
| A. Lista de proibidas | Aceita qualquer compose que não use as chaves conhecidas | Deixa passar o que ninguém pensou: `networks` com rede externa `host`, `develop.watch` e `label_file` lendo pastas do servidor, `deploy` reservando dispositivos, `labels` se passando pelo projeto de outro app |
| B. Lista de permitidas | O que não foi pensado é recusado por padrão | Um app legítimo que precise de uma chave nova exige mudar o validador |

## Decisão
B. Só chaves conhecidas no serviço; no topo, só `name` e `services`. Volumes só `./...`; portas só em `127.0.0.1`; `network_mode` só `host`, com permissão. Âncoras `<<` e tags YAML são recusadas, porque o Docker as resolve e o validador não veria o resultado.

## Consequências
- Apps de vários contêineres continuam funcionando, pela rede padrão do projeto Compose.
- Nova chave legítima = mudança no validador + caso na tabela de testes.
- Links simbólicos dentro da pasta do app só podem ser checados na instalação (T03).
