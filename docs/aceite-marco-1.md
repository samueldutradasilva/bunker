# Roteiro de aceite do marco 1 (T09)

Confere os 8 critérios de sucesso da spec `docs/specs/gerenciador-de-apps.md` na VM `ubuntu-server`, com os três apps reais. Cada passo diz o que rodar e o que guardar como evidência (saída do terminal ou captura de tela). Os comandos com `sudo` são do dono; nada aqui roda sozinho. Desde a [decisão 0015](decisoes/0015-api-local-em-socket.md), o comando `bunker` pede `sudo` ou o grupo `bunker-dono`.

## 0. Preparar

1. Na VM, numa cópia atualizada do repositório: `git pull` e depois `sudo bash scripts/instalar-bunker.sh`.
   Evidência: o fim da saída, com `bunker versao` e o catálogo.
2. Login no GitHub Container Registry para o serviço (a imagem do Escuta é privada). Crie um token clássico só com `read:packages` em GitHub → Settings → Developer settings → Personal access tokens. Na VM:
   ```
   sudo -u bunker -H env DOCKER_CONFIG=/var/lib/bunker/.docker docker login ghcr.io -u samueldutradasilva
   ```
   Cole o token quando pedir a senha. Ele fica em `/var/lib/bunker/.docker/config.json`, legível só pelo serviço.
3. Conferir o uid da imagem do Escuta (o manifesto diz 999):
   ```
   sudo -u bunker -H env DOCKER_CONFIG=/var/lib/bunker/.docker docker run --rm --entrypoint id ghcr.io/samueldutradasilva/escuta:0.1.0
   ```
   Evidência: `uid=999(escuta)`. Se for outro número, pare: o `dono_dos_dados` do catálogo precisa mudar antes de seguir.
4. Na política do Tailscale (admin → Access controls), os Services `svc:escuta`, `svc:vaultwarden` e `svc:home-assistant` precisam existir e estar no `autoApprovers` de `tag:bunker`, com uma regra de acesso para cada `svc:...`. Veja `docs/vm-de-testes.md`.

## 1. O catálogo lista os três apps

`bunker apps catalogo`
Evidência: Escuta, Vaultwarden e Home Assistant, este com o aviso de permissão especial.

## 2. Escuta rodando em HTTPS, com microfone no celular

1. `bunker apps instalar escuta`
2. `bunker apps` deve mostrar `rodando` e `https://escuta.tail73b6ba.ts.net`. Se aparecer "aguardando o Tailscale", espere um minuto e liste de novo: o aviso some sozinho quando a aprovação chega.
3. `ls -ln /var/lib/bunker/apps/escuta` (com sudo): a pasta `modelos` tem dono 999.
4. `bunker apps segredo escuta` mostra a `ESCUTA_CHAVE_API`.
5. No celular, com o Tailscale ligado, abra o endereço **uma vez** e espere até 1 minuto (o primeiro acesso emite o certificado; veja o limite de 5 por semana em `docs/aprendizados.md`). Use o modo ao vivo com o microfone.
Evidência: saída de `bunker apps`, `ls -ln` e uma captura do celular transcrevendo.

## 3. Vaultwarden com o app oficial do Bitwarden

1. `bunker apps instalar vaultwarden`
2. No navegador do celular, abra `https://vaultwarden.tail73b6ba.ts.net` e crie a conta.
3. No app Bitwarden: tela de login → região/servidor "auto-hospedado" → `https://vaultwarden.tail73b6ba.ts.net` → entrar.
Evidência: captura do app logado. Observação: o cadastro fica aberto para quem estiver no seu tailnet; fechar o cadastro (`SIGNUPS_ALLOWED=false`) fica como melhoria do catálogo.

## 4. Home Assistant: aviso antes, funcionando depois

1. `bunker apps instalar home-assistant` → recusado, explicando a "rede do host" e o comando para confirmar.
2. `bunker apps instalar home-assistant --permitir rede-do-host`
3. Abra `https://home-assistant.tail73b6ba.ts.net` e faça o cadastro inicial.
Evidência: a recusa do passo 1 e uma captura da tela inicial.

## 5. Parar, iniciar, reiniciar, atualizar e remover nos três

Para cada app (`escuta`, `vaultwarden`, `home-assistant`), conferindo `bunker apps` depois de cada linha:
```
bunker apps parar <id>        # estado: parado
bunker apps iniciar <id>      # estado: rodando
bunker apps reiniciar <id>    # estado: rodando
bunker apps logs <id> -n 20
```
Atualizar: o catálogo da VM está na última versão, então `bunker apps atualizar <id>` deve responder que já está na versão do catálogo. A troca de versão com volta automática foi provada pelo teste `atualiza_e_volta_quando_a_versao_nova_falha` (docker-real).
Remover, no fim (depois do passo 6):
```
bunker apps remover vaultwarden                  # dados ficam em /var/lib/bunker/apps/vaultwarden
bunker apps instalar vaultwarden                 # volta com a mesma conta
bunker apps remover vaultwarden --apagar-dados   # a pasta some
```
Evidência: a sequência de saídas.

## 6. Depois de reiniciar a VM, tudo volta sozinho

1. Antes: `bunker apps parar home-assistant` (para conferir que um app parado continua parado).
2. `sudo reboot`
3. Depois de subir: `systemctl is-active bunkerd` e `bunker apps`.
Evidência: `active`; Escuta e Vaultwarden `rodando`; Home Assistant `parado`; os endereços HTTPS abrindo de novo.

## 7. Manifestos adversariais recusados

Coberto pela tabela de `crates/bunker-core/tests/validacao.rs`, que roda no CI a cada PR.
Evidência: o job `verificar` verde no último PR do marco.

## 8. CI verde

`cargo test`, `cargo clippy -D warnings` e `cargo fmt --check` no job `verificar`, e o `docker-real` na VM.
Evidência: os checks do último PR do marco.

## Resultado

| Critério | Resultado | Evidência |
|---|---|---|
| 1 | | |
| 2 | | |
| 3 | | |
| 4 | | |
| 5 | | |
| 6 | | |
| 7 | | |
| 8 | | |
