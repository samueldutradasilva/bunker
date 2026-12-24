# VM de testes

Os testes com Docker de verdade (`crates/bunkerd/tests/docker_real.rs`) rodam numa VM dedicada ao Bunker, por um runner próprio do GitHub Actions. O runner só faz conexões de saída para o GitHub: nenhuma porta da casa é aberta.

**Segurança.** O repositório é público. O workflow `Docker real (VM de testes)` roda em push nas branches `feat/**` e `fix/**` (só quem tem acesso de escrita consegue) ou à mão, e nunca por pull request. A VM é só do Bunker: o usuário `bunker-ci` está no grupo `docker`, o que equivale a ser root na VM.

## 1. Preparar a VM (uma vez)

Na VM, com um usuário que tenha `sudo`:

```sh
git clone https://github.com/samueldutradasilva/bunker
cd bunker
sudo bash scripts/preparar-vm.sh
```

## 2. Tailscale com tag (uma vez)

1. No painel do Tailscale (Access controls), crie a tag `tag:bunker` com você como dono (`tagOwners`).
2. Na VM: `sudo tailscale up --advertise-tags=tag:bunker`
3. No painel (DNS), ligue **HTTPS Certificates**.

## 2b. Endereços dos apps (uma vez)

1. Na VM, o operador do Tailscale é o usuário `bunker` do serviço; `scripts/instalar-bunker.sh` faz `tailscale set --operator=bunker` (decisão 0011). Até a T09 era o `bunker-ci`, para o teste `tailscale_real`, que agora só roda à mão.
2. Em https://login.tailscale.com/admin/services, defina os Services (porta `tcp:443`): `whoami`, `escuta`, `vaultwarden`, `home-assistant`.
3. Na política (JSON editor), aprovação automática e regra de acesso:

   ```json
   "autoApprovers": {
     "services": {
       "svc:whoami": ["tag:bunker"],
       "svc:escuta": ["tag:bunker"],
       "svc:vaultwarden": ["tag:bunker"],
       "svc:home-assistant": ["tag:bunker"],
       "svc:bunker": ["tag:bunker"]
     }
   },
   ```

   e, dentro de `"grants"`:

   ```json
   {
     "src": ["autogroup:member"],
     "dst": ["svc:whoami", "svc:escuta", "svc:vaultwarden", "svc:home-assistant", "svc:bunker"],
     "ip":  ["443"]
   },
   ```

Teste manual: abra o endereço HTTPS **uma vez** e espere até 1 minuto. O Let's Encrypt aceita só 5 certificados por nome por semana (veja `docs/aprendizados.md`).

## 3. Registrar o runner (uma vez)

1. No GitHub: repositório `bunker` → Settings → Actions → Runners → **New self-hosted runner** → Linux x64.
2. Na VM, entre como o usuário do runner: `sudo -iu bunker-ci`
3. Rode os comandos da página do GitHub, na ordem (download, conferência do checksum, `config.sh` com o token).
   No `config.sh`, quando perguntar os rótulos (labels), responda `bunker-vm`. O nome pode ser `bunker-vm`.
   Não rode o `./run.sh` que a página sugere: ele prende o terminal.
4. Saia (`exit`, sozinho, antes de colar o próximo comando) e instale como serviço, para ligar sozinho com a VM. A pasta pessoal do `bunker-ci` é fechada para outros usuários, então tudo vai num único `sudo`:

   ```sh
   sudo bash -c 'cd /home/bunker-ci/actions-runner && ./svc.sh install bunker-ci && ./svc.sh start && ./svc.sh status'
   ```

   O final deve mostrar `active (running)`.

O token do passo 3 vale por uma hora e só serve para registrar. Não precisa guardá-lo.

## Conferir

Em Settings → Actions → Runners, o `bunker-vm` aparece como **Idle**. Os testes rodam sozinhos a cada push numa branch `feat/**` ou `fix/**`; para rodar de novo, aba Actions → `Docker real (VM de testes)` → Run workflow.
