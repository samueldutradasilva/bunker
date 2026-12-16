# Aprendizados

## Lista de proibidas deixa passar o que ninguém pensou (2026-12-15)
O validador de manifestos começou recusando chaves perigosas conhecidas. Ao escrever, apareceram `networks` com rede externa `host`, `develop.watch` e `labels`. Trocado por lista de permitidas (decisão 0007). Mesmo assim, o verificador separado achou três formas que passavam: `tmpfs` com `source`, `ports` como texto (ignorado em silêncio) e `./x` sem `:` (vira volume anônimo). Regra: todo campo que o validador não consegue interpretar vira violação, nunca é pulado. Coberto pelos casos na tabela de `crates/bunker-core/tests/validacao.rs`.

## Leitura de arquivos segue links simbólicos (2026-12-15)
`std::fs::read_to_string` e `Path::is_dir` seguem links. O catálogo agora confere `symlink_metadata` antes de ler. A mesma checagem vale para a pasta de dados do app na T03.
