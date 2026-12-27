# Interface web

O `bunkerd` atende a interface em `127.0.0.1:7172`. Quem a leva ao celular, com HTTPS, é o Tailscale. Ela não abre pelo IP da rede local: sem HTTPS, a senha passaria aberta no Wi-Fi.

## Primeira vez, no servidor

1. Defina a senha, com 12 caracteres ou mais:
   ```
   sudo -u bunker bunkerd --dados /var/lib/bunker senha
   ```
2. No painel do Tailscale, crie o Service com o nome `bunker`, sem `svc:` na frente (o Tailscale põe sozinho), e autorize a máquina, como nos apps (`docs/vm-de-testes.md`).
3. Publique:
   ```
   sudo -u bunker tailscale serve --service=svc:bunker --https=443 127.0.0.1:7172
   ```
4. Abra `https://bunker.<seu-tailnet>.ts.net` uma vez e espere até um minuto. O limite é de 5 certificados por semana para o mesmo nome (`docs/aprendizados.md`).

Esqueceu a senha? Repita o passo 1. Isso também encerra as sessões abertas.

## O que dá para fazer hoje

A barra de baixo leva às quatro partes: Início, Instalar, Máquinas e Ajustes.

**Início** mostra o uso de processador, memória e disco (o disco em que ficam os dados dos apps), e um atalho para cada app e máquina. Tocar no atalho abre o app, ou a tela da máquina ligada. Os três pontos abrem as opções: iniciar, parar, reiniciar, log, atualizar e remover. A busca filtra os atalhos.

**Ajustes** escolhe o fundo, o que aparece no início e em que ordem. Vale para todos os seus aparelhos. "Desfazer" volta a última mudança. O aviso de app com problema aparece sempre. É também onde se sai.

As cores seguem o modo claro ou escuro do aparelho, ou o que for escolhido em **Ajustes → Aparência** (decisão [0030](decisoes/0030-escolha-do-modo-escuro.md)). `tema.js` aplica a escolha antes de a página aparecer.

**Instalar** mostra o catálogo. "Atualizar para…" aparece nas opções do app quando há versão nova. Os dois pedem confirmação, mostram a permissão especial que o app pede e avisam quando há menos de 5 GB livres. A operação roda no servidor: dá para fechar a página. Se falhar, o motivo fica na tela até você dispensar ou tentar de novo.

Na primeira atualização do Home Assistant, a tela pergunta de novo pela rede do servidor, porque o Bunker só passou a guardar essa resposta agora.

"Log" mostra as últimas 200 linhas do app e busca de novo a cada 2 segundos. Se você subir para ler, a tela não puxa de volta para o fim.

"Remover" para o app e mantém os dados: ao instalar de novo, ele volta com eles. Para apagar os dados junto, marque a opção e escreva o nome do app. Não tem volta.

**Máquinas** diz se o servidor pode ter máquinas e, se não, o que falta. No terminal, `bunker maquinas` mostra o mesmo.

Com o servidor pronto, o bloco lista os sistemas: Ubuntu Server e Debian. "Baixar" traz o arquivo do site oficial e confere se é igual ao publicado. Dá para fechar a página. "Cancelar" e "Apagar" liberam o espaço.

O jeito mais fácil é baixar um sistema já instalado (Ubuntu ou Debian). Ao criar a máquina, escolha usuário, senha, teclado e se quer janelas. Ela liga pronta, e basta entrar com essa conta. Com janelas, a primeira vez leva uns 10 minutos e precisa de internet: a máquina reinicia sozinha no fim e abre as janelas. O Bunker não guarda a senha de um jeito que dê para ler depois. Os instaladores continuam logo abaixo, para fazer tudo à mão.

Para copiar e colar texto, abra o **Terminal** da máquina e entre com o usuário e a senha dela. Selecione para copiar, ou use "Copiar tudo". Uma máquina criada antes do terminal existir o ganha quando for desligada e ligada de novo. Na tela, o botão **Colar** digita o texto copiado.

Com um sistema baixado, aparece "Criar máquina". Escolha nome, memória, processadores e disco; a página diz os máximos, que deixam 2 GB para o servidor.

"Abrir tela" mostra a máquina numa página nova. No computador, clique nela e digite. No celular, toque em "Teclado": aparecem as teclas que faltam nele, como Tab e as setas. Sair do Bunker fecha as telas abertas.

"Desligar" pede ao sistema que desligue. Se ele não obedecer, "Forçar desligamento" é como tirar da tomada. "Remover" guarda o disco, e "Trazer de volta" refaz a máquina. Para apagar o disco, escreva o nome dela. Não tem volta.

Ver segredos, e apagar os dados de um app que já foi removido, continuam só na linha de comando.

## A barra de baixo cresce sob o mouse

No computador, o botão sob o mouse cresce e os vizinhos crescem um pouco menos. O pedido do dono, em 2026-12-26, tomou a barra do umbrelOS como inspiração. O nome fica sempre visível, sem depender do mouse. No celular não há aproximação, então o botão só responde ao toque. Quem pediu menos movimento ao sistema operacional vê a barra parada.
