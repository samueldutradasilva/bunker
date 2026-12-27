# 0029: Fotos de fundo prontas, ao lado dos desenhos

- Status: aceita (merge do PR 30, 2026-12-26)
- Data: 2026-12-26
- Decidido por: usuário (as fotos e as cores), agente (como entram)
- Relaciona: [0026](0026-fundos-prontos.md)

## Contexto
O usuário pediu os mesmos temas com aspecto real. As quatro imagens foram geradas por inteligência artificial no Canva dele, a pedido dele, e aprovadas uma a uma.

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. Fotos prontas na lista de fundos | O texto continua legível em todas, porque são conferidas aqui | Escolha limitada |
| B. Trocar os desenhos pelas fotos | Lista menor | Tira o fundo de quem gosta do desenho |
| C. Envio de foto pelo dono | Pessoal | Pede envio e conferência de imagem no servidor |

## Decisão
A. Quatro fotos (morros, mar, montanhas e dunas), antes dos desenhos na lista. O padrão e a tela de entrar continuam com o desenho Morros.

- **Noite.** Cada foto tem uma versão noturna, usada quando o aparelho está no modo escuro. `scripts/fazer-fundos.py` a faz a partir da original: escurece, esfria as cores e transforma o sol em lua.
- **Texto.** Atrás de uma foto pode haver qualquer cor. O texto solto da tela inicial ganha uma placa, e o teste mede o contraste dela.
- **Peso.** De 30 a 130 KB por foto. É o único arquivo da página que o navegador guarda, por um dia, porque não tem nada do dono.

## Consequências
- Voltar para uma versão anterior do Bunker com uma foto escolhida devolve o painel ao padrão, como já acontecia com os desenhos.
- Abrir Ajustes carrega as quatro fotos do modo em uso, para as miniaturas.
- Os originais, de 1600 por 899, não ficam no repositório.
