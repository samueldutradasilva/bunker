# 0015: A API local sai da porta 7171 e vai para um socket Unix

- Status: aceita
- Data: 2026-12-23
- Decidido por: usuário, por proposta do agente
- Relaciona: [0010](0010-servico-dono-dos-dados-e-segredos.md), [0013](0013-acesso-a-interface.md)

## Contexto
A API do comando `bunker` não tem login e atendia em `127.0.0.1:7171`. Qualquer programa do servidor a alcançava. Um app com "rede do host", como o Home Assistant, divide o `127.0.0.1` com o servidor, então poderia instalar e remover apps e ler os segredos dos outros.

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. Socket Unix com dono e grupo | O sistema confere quem abre; contêiner não enxerga o arquivo; nenhuma senha para guardar | O comando passa a pedir `sudo` ou um grupo |
| B. Continuar na porta, com uma chave num arquivo | Muda pouco | Mais um segredo para criar, trocar e proteger; a porta continua à vista dos apps |
| C. Tirar a permissão "rede do host" | Fecha sem mexer na API | O Home Assistant precisa dela para achar aparelhos na rede |

## Decisão
A. O socket fica em `/run/bunker/api.sock`, aberto ao serviço, ao root e ao grupo `bunker-dono`. O grupo começa vazio de pessoas: o dono escolhe quem entra. O tipo do Rust que atende a API só aceita socket, então ela não volta a uma porta por engano.

## Consequências
- Quem está no grupo `bunker-dono` controla todos os apps e lê os segredos. Trate como o grupo `docker`.
- O grupo é separado do `bunker`, que também dá leitura à pasta de dados.
- `BUNKERD_ENDERECO` e `--endereco` deixam de existir; no lugar, `BUNKERD_SOQUETE` e `--soquete`.
- A interface continua em `127.0.0.1:7172`, com login. Um app com "rede do host" ainda chega à tela de entrada e pode errar a senha até pausá-la.
- O validador de manifestos já impede montar pastas de fora da pasta do app, o que inclui `/run/bunker`.
