# Spec: Interface web (V1, marco 2)

- Status: proposta
- Data: 2026-12-23
- Decisões: [0002](../decisoes/0002-interface-leptos-csr.md), [0012](../decisoes/0012-integracao-agentica-no-bunker.md), [0013](../decisoes/0013-acesso-a-interface.md), [0014](../decisoes/0014-interface-sem-trunk.md)

## Problema
Cuidar dos apps hoje exige abrir um terminal no servidor. O dono quer ver do celular se está tudo bem e resolver o comum com um toque.

## Histórias
1. Entrar com uma senha, do celular ou do computador, pelo Tailscale.
2. Ver os apps, o estado de cada um, o endereço e o motivo de um problema.
3. Iniciar, parar e reiniciar.
4. Ver processador, memória e disco do servidor.
5. Escolher quais blocos o painel mostra, em que ordem e tamanho, com desfazer e voltar ao padrão.
6. Instalar do catálogo, com o aviso das permissões especiais antes.
7. Atualizar quando houver versão nova, e remover escolhendo o que acontece com os dados.
8. Acompanhar os logs ao vivo.

## Agentes
Nenhum agente entra neste marco; o MCP é o marco 4. O que fica pronto para ele:

- **Tela por dados:** o painel é uma lista de blocos validada no `bunker-core`. Agente nenhum manda HTML ou estilo.
- **Parte fixa:** o aviso de app com problema e a falha de conexão aparecem sempre.
- **Classes de risco:** as da decisão 0012. A confirmação das propostas usa a sessão desta interface.
- **Texto de app é dado:** log e motivo aparecem como texto, nunca como HTML.

## Fora
Vários usuários, acesso pela rede local sem Tailscale, tela de máquinas virtuais (marco 3), aviso no celular.

## Critérios de sucesso
1. Do celular, no Tailscale, o dono entra e reinicia um app em menos de 30 segundos.
2. Sem sessão, nenhuma rota da API responde além de `entrar`.
3. A interface tem até 300 KB comprimida.
4. Com o `bunkerd` fora do ar, a página avisa, e volta sozinha quando ele sobe.
5. Tudo dá para usar com o teclado e numa tela de 390 px.
