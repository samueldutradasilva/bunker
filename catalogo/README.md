# Catálogo

`sistemas.toml` lista os sistemas para máquinas virtuais. O resto são apps.

Uma pasta por app, com o mesmo nome do `id`. Cada pasta tem:

- `bunker.toml`: metadados
  - `id`: letras minúsculas, números e hífen, até 40
  - `nome`, `descricao`, `versao`
  - `porta_web`: porta em 127.0.0.1 onde a interface web do app atende
  - `permissoes` (opcional): `["rede-do-host"]`; o dono confirma na instalação (`--permitir`)
  - `dono_dos_dados` (opcional): uid com que o contêiner grava; o Bunker cria as subpastas de dados com esse dono (1 a 65534, nunca 0)
  - `segredos` (opcional): nomes de variáveis (`["CHAVE_API"]`) que o Bunker gera na instalação e entrega a todos os serviços; não podem aparecer no `environment` do compose
- `docker-compose.yml`: como subir os contêineres

O Bunker recusa manifestos que pedem poder sobre o servidor. Resumo das
regras (a lista completa está em `crates/bunker-core/src/validacao.rs`):

- só chaves de serviço conhecidas; `privileged`, `cap_add`, `devices`,
  `labels`, `build`, `env_file` e outras ficam de fora;
- no topo do compose, só `name` e `services`;
- volumes só como subpastas da pasta do app (`./dados:/dados`), sem `..`,
  `~`, variáveis, caminhos absolutos ou volumes nomeados;
- portas só em `127.0.0.1` (`"127.0.0.1:18080:80"`), e a `porta_web` tem
  que estar publicada (exceto com `rede-do-host`);
- `network_mode: host` só com a permissão `rede-do-host`;
- sem âncoras de mesclagem (`<<`) nem tags YAML (`!reset`, `!override`).

As versões das imagens são fixas. Atualizar um app = mudar a versão aqui.
