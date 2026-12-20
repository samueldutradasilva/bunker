# Aprendizados

## Lista de proibidas deixa passar o que ninguém pensou (2026-12-15)
O validador de manifestos começou recusando chaves perigosas conhecidas. Ao escrever, apareceram `networks` com rede externa `host`, `develop.watch` e `labels`. Trocado por lista de permitidas (decisão 0007). Mesmo assim, o verificador separado achou três formas que passavam: `tmpfs` com `source`, `ports` como texto (ignorado em silêncio) e `./x` sem `:` (vira volume anônimo). Regra: todo campo que o validador não consegue interpretar vira violação, nunca é pulado. Coberto pelos casos na tabela de `crates/bunker-core/tests/validacao.rs`.

## Leitura de arquivos segue links simbólicos (2026-12-15)
`std::fs::read_to_string` e `Path::is_dir` seguem links. O catálogo agora confere `symlink_metadata` antes de ler. A mesma checagem vale para a pasta de dados do app na T03.

## A pasta inteira do app não pode ser montada (2026-12-15)
Com `.:/x`, um app grava um `.env` na pasta do projeto, e o `docker compose` lê esse arquivo na próxima execução (inclusive variáveis `COMPOSE_*`). O validador agora exige subpasta (`./dados`), o compose instalado fica numa pasta separada que só o Bunker escreve (`<raiz>/compose/<id>/`) e toda chamada passa `--env-file` vazio.

## `sudo -i` quebra comandos de várias linhas (2026-12-19)
`sudo -iu usuario bash -c '<várias linhas>'` junta as linhas antes de passar ao shell de login, e um `if` vira erro de sintaxe ("unexpected end of file"). Aconteceu na primeira execução do `scripts/preparar-vm.sh` na VM. Usar `sudo -u usuario -H bash -c '<uma linha>'`.

## Pasta pessoal fechada no Ubuntu recente (2026-12-19)
Na VM, `cd /home/bunker-ci/...` com o usuário do dono deu "Permission denied": a pasta pessoal de cada usuário é fechada para os outros. `sudo cd` não existe; usar `sudo bash -c 'cd ... && ...'`. Também: colar `exit` junto com outros comandos faz o shell que está fechando engolir as linhas seguintes.
