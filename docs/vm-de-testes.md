# VM de testes

Os testes com Docker de verdade (`crates/bunkerd/tests/docker_real.rs`) rodam numa VM dedicada ao Bunker, por um runner próprio do GitHub Actions. O runner só faz conexões de saída para o GitHub: nenhuma porta da casa é aberta.

**Segurança.** O repositório é público. O workflow `Docker real (VM de testes)` só roda quando é disparado à mão, por quem tem acesso de escrita, e nunca por pull request. A VM é só do Bunker: o usuário `bunker-ci` está no grupo `docker`, o que equivale a ser root na VM.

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

## 3. Registrar o runner (uma vez)

1. No GitHub: repositório `bunker` → Settings → Actions → Runners → **New self-hosted runner** → Linux x64.
2. Na VM, entre como o usuário do runner: `sudo -iu bunker-ci`
3. Rode os comandos da página do GitHub, na ordem (download, conferência do checksum, `config.sh` com o token).
   No `config.sh`, quando perguntar os rótulos (labels), responda `bunker-vm`. O nome pode ser `bunker-vm`.
4. Saia (`exit`) e instale como serviço, para ligar sozinho com a VM:

   ```sh
   cd /home/bunker-ci/actions-runner
   sudo ./svc.sh install bunker-ci
   sudo ./svc.sh start
   ```

O token do passo 3 vale por uma hora e só serve para registrar. Não precisa guardá-lo.

## Conferir

Em Settings → Actions → Runners, o `bunker-vm` aparece como **Idle**. Para rodar os testes: aba Actions → `Docker real (VM de testes)` → Run workflow, escolhendo a branch.
