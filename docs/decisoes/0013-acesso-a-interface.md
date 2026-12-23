# 0013: A interface tem porta própria, senha definida no servidor e só sai pelo Tailscale

- Status: proposta (vira aceita com o merge do PR)
- Data: 2026-12-23
- Decidido por: agente
- Relaciona: [0001](0001-escopo-da-v1.md), [0006](0006-https-por-app-e-licenca.md), [0012](0012-integracao-agentica-no-bunker.md)

## Contexto
A API do marco 1 não tem login e só atende dentro do servidor. A interface precisa ser usada do celular, e controla todos os apps.

## Alternativas

| Pergunta | Escolhida | Rejeitada e por quê |
|---|---|---|
| Por onde a interface atende | Outra porta em loopback, com lista própria de rotas | Pôr login na API atual: a CLI teria de guardar uma credencial, e rota nova apareceria na interface sem ninguém decidir |
| Como sai do servidor | Tailscale Serve, com HTTPS | Rede local por HTTP: a senha passaria aberta no Wi-Fi |
| Quem é o dono | Uma senha | Só a identidade que o Tailscale manda no cabeçalho: qualquer programa no servidor que alcance a porta pode forjá-la |
| Onde a senha nasce | `bunkerd senha`, no servidor, direto no arquivo | Criar no primeiro acesso: quem chegasse antes ficaria com o servidor |
| Sessões | Na memória, 24 horas | Em arquivo: reiniciar o Bunker é raro, e entrar de novo custa pouco |

## Decisão
- Senha guardada com Argon2id, em arquivo que só o serviço lê. Trocar a senha encerra as sessões.
- Cookie `__Host-`, `Secure`, `HttpOnly` e `SameSite=Strict`. Pedido que muda algo precisa vir da própria página: os outros apps do tailnet podem contar como "mesmo site" para o navegador.
- Cinco erros seguidos pausam a entrada por 1 minuto, para todos.
- Segredos, instalação e remoção não existem nesta porta por enquanto.

## Consequências
- Quem está no tailnet pode manter a entrada pausada errando a senha de propósito. As sessões abertas continuam.
- **Risco que já existia:** a API local, sem login, atende qualquer programa do servidor, inclusive um app com "rede do host" (hoje, o Home Assistant). Ele poderia instalar, remover e ler segredos. A fatia I3 do [plano](../plans/interface-web.md) fecha isso.
- O acesso pela rede local sem Tailscale, previsto na 0001, espera HTTPS local.
