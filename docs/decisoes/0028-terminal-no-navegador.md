# 0028: O terminal da máquina é a porta serial, mostrada como texto

- Status: aceita (merge do PR 27, 2026-12-26)
- Data: 2026-12-26
- Decidido por: usuário (copiar e colar, para usar a ajuda de uma IA), agente (como)
- Relaciona: [0024](0024-tela-no-navegador.md), [0027](0027-sistema-pronto.md)

## Contexto
A tela da máquina chega ao navegador como imagem. Dá para mandar texto, mas não para copiar um erro.

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. Porta serial da máquina, num socket do servidor | Não usa rede nem conta nova; mostra até a partida; funciona sem internet | Atende uma página por vez; não sabe o tamanho da janela |
| B. SSH do Bunker para a máquina | Várias janelas; tamanho certo | Chave do Bunker em cada máquina, e uma porta aberta nela |
| C. Área de transferência pela tela (agente do SPICE) | Copia e cola entre janelas | Só com área de trabalho; não ajuda na tela de texto |

## Decisão
A, com o xterm.js no navegador. C pode vir depois, para as máquinas com janelas.

- **Quem entra.** As mesmas travas da tela: sessão do Bunker, mesma página, e a conexão cai quando a sessão acaba. A máquina ainda pede usuário e senha.
- **Uma página por vez.** Abrir de novo fecha o anterior, que diz o motivo.
- **Tamanho.** Ao entrar, a máquina pergunta ao terminal. Se a janela mudar depois, é preciso sair e entrar.
- **Colar.** Uma linha vai direto, sem a quebra do fim. Várias aparecem antes numa caixa, porque cada quebra pode rodar um comando.
- **Regra de estilo.** O xterm.js escreve estilos na página. A permissão para isso vale só em `/terminal.html`; script de fora continua proibido.
- **Só em sistema preparado pelo Bunker.** Num instalado à mão, ninguém atende na porta serial. As máquinas preparadas antes ganham a porta na próxima vez que forem ligadas.

Na mesma mudança, toda resposta a quem entrou traz a versão da página. Quando ela muda, a página aberta se recarrega, menos no meio de um formulário.

## Consequências
- Fechar a página não sai da conta: quem abrir o terminal depois, com a senha do Bunker, continua de onde parou. `exit` sai.
- O que a máquina escreveu com o terminal fechado não aparece depois.
- Mais 435 KB de JavaScript, só na página do terminal.
