# Bunker

Servidor doméstico em Rust, inspirado no [Umbrel](https://github.com/getumbrel/umbrel).
Nenhum código do Umbrel é usado.

Em desenvolvimento: marco 1 (gerenciador de apps). Veja o
[escopo da V1](docs/decisoes/0001-escopo-da-v1.md) e o
[plano do marco 1](docs/plans/gerenciador-de-apps.md).

## Rodando

Precisa do Rust (https://rustup.rs).

```sh
export BUNKERD_SOQUETE=/tmp/bunker.sock BUNKERD_DADOS=/tmp/bunker-dados
cargo run -p bunkerd               # liga o daemon
cargo run -p bunker -- versao      # em outro terminal, com o mesmo export
```

### A interface web

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
scripts/compilar-interface.sh
cargo run -p bunkerd --example interface_de_mentira   # Docker de mentira, em http://localhost:7172
```

No servidor de verdade, veja [docs/interface-web.md](docs/interface-web.md).

## Desenvolvendo

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Organização

- `crates/bunker-core`: tipos compartilhados (formatos da API, endereço local)
- `crates/bunkerd`: o daemon
- `crates/bunker`: a linha de comando
- `interface/`: a interface web, em Leptos
- `docs/`: decisões, pesquisas, especificações e planos

## Licença

Apache-2.0. Veja [LICENSE](LICENSE).
