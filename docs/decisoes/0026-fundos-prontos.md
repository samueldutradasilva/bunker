# 0026: O fundo é escolhido entre desenhos prontos e faz parte do painel

- Status: proposta (vira aceita com o merge do PR)
- Data: 2026-12-25
- Decidido por: usuário, por proposta do agente
- Relaciona: [0012](0012-integracao-agentica-no-bunker.md), [0025](0025-visual-novo.md)

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. Desenhos prontos | Texto sempre legível; sem envio de arquivo; menos de 10 KB | Escolha limitada |
| B. Foto enviada pelo dono | Pessoal | Pede envio e conferência de imagem no servidor, e uma camada escura para o texto aparecer |

## Decisão
A, com cinco: Morros (o padrão), Mar, Montanhas, Dunas e Liso. Cada um tem cores para o modo claro e o escuro. O teste no navegador mede o contraste do texto com cada cor e recusa abaixo de 4,5.

A escolha é guardada no painel, junto do que aparece no início. Vale para todos os aparelhos, e "Desfazer" e "Voltar ao padrão" também servem para ela. O servidor só aceita um nome da lista.

A tela de entrar mostra sempre Morros: quem não entrou não fica sabendo de nada do dono.

## Consequências
- Voltar para uma versão do Bunker anterior a esta, com outro fundo escolhido, devolve o painel ao padrão. Nada além da aparência se perde.
- A foto do dono pode entrar depois, como mais um valor da lista.
