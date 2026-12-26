# 0027: A máquina nasce com o sistema já instalado

- Status: aceita (merge do PR 26, 2026-12-26)
- Data: 2026-12-25
- Decidido por: usuário (mais fácil que o instalador; escolher entre texto e janelas), agente (como)
- Relaciona: [0022](0022-baixar-sistemas.md), [0023](0023-ciclo-das-maquinas.md), [0024](0024-tela-no-navegador.md)

## Contexto
O usuário instalou um Linux pela tela do Bunker e achou difícil. O teclado deu erro no caminho. No Umbrel foi mais fácil. O instalador da distribuição pergunta idioma, teclado, disco, rede e conta, e nada disso o Bunker precisa perguntar daquele jeito.

## Alternativas

| Opção | A favor | Contra |
|---|---|---|
| A. Imagem de nuvem da distribuição, preparada pelo cloud-init | Oficial; 0,4 a 0,8 GB; liga pronta | Precisa de um disco de preparo; a área de trabalho é instalada depois |
| B. Responder ao instalador por arquivo | Usa o ISO que já temos | Um formato por distribuição; leva bem mais tempo; falha no meio é difícil de explicar |
| C. Imagem montada por nós | Viria com janelas | Teríamos de manter, assinar e hospedar |

## Decisão
A. Os instaladores continuam, recolhidos na página, para quem quer fazer à mão.

- **Conta.** O dono escolhe usuário e senha. O Bunker guarda só a senha embaralhada (SHA-512, 200 mil voltas), que é como o Linux a guarda. Ela não passa por linha de comando nem por log. SSH por senha fica desligado.
- **Texto do dono.** O preparo é escrito em JSON, que o cloud-init lê como YAML. Um texto não vira outra instrução.
- **Teclado.** ABNT2 ou americano. A tela do Bunker passa a saber qual é, para o teclado do celular mandar as teclas certas, com acento.
- **Janelas.** XFCE, por ser leve, e um navegador. São pedidos 2 GB de memória e 10 GB de disco. Quem instala é um serviço dentro da máquina, que tenta de novo ao ligar se faltou internet.
- **cloud-init.** Roda uma vez e se desliga.

## Consequências
- A imagem do Ubuntu é conferida contra a lista assinada. O Debian não assina a lista das imagens prontas: ali a confiança é no HTTPS do site oficial, e o workflow compara as duas somas.
- Quando sair imagem nova, o workflow "Sistemas" avisa. Em 2026-12-25, os dois sites ainda ofereciam as de oito meses antes.
- A senha não pode ser vista nem trocada pelo Bunker.
- O Debian só com texto baixa o programa do teclado na primeira vez. Sem internet, o console fica com o teclado americano até a próxima vez que ligar com rede.
- O disco do preparo fica junto da máquina, com a senha embaralhada que o disco dela já tem.
- Esta imagem serve de base para a máquina descartável (M6).
