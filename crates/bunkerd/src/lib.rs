//! Biblioteca do `bunkerd`.
//!
//! O `main.rs` só lê a configuração e liga o servidor. Toda a lógica fica
//! aqui, para que os testes consigam montar o mesmo servidor sem abrir
//! portas de verdade.

use axum::extract::State;
use axum::{Json, Router, routing::get};
use bunker_core::api::{AppDoCatalogo, Saude, Versao};
use bunker_core::catalogo::Catalogo;
use bunker_core::endereco::EnderecoLocal;
use std::sync::Arc;
use tokio::net::TcpListener;

/// Versão deste binário, lida do `Cargo.toml` na compilação.
pub const VERSAO: &str = env!("CARGO_PKG_VERSION");

/// O que as rotas compartilham. `Arc` permite que várias requisições ao
/// mesmo tempo leiam o mesmo catálogo sem copiá-lo.
#[derive(Clone)]
pub struct Estado {
    pub catalogo: Arc<Catalogo>,
}

/// Monta as rotas da API. Um `Router` do axum é uma tabela
/// "caminho + método HTTP → função que responde".
pub fn rotas(estado: Estado) -> Router {
    Router::new()
        .route("/saude", get(saude))
        .route("/versao", get(versao))
        .route("/catalogo", get(catalogo))
        .with_state(estado)
}

async fn saude() -> Json<Saude> {
    Json(Saude {
        status: "ok".into(),
    })
}

async fn versao() -> Json<Versao> {
    Json(Versao {
        bunkerd: VERSAO.into(),
    })
}

async fn catalogo(State(estado): State<Estado>) -> Json<Vec<AppDoCatalogo>> {
    Json(estado.catalogo.apps().map(AppDoCatalogo::from).collect())
}

/// Abre a porta. Recebe um `EnderecoLocal`, então só consegue escutar
/// em loopback: o tipo garante isso antes de chegar aqui.
pub async fn escutar(endereco: EnderecoLocal) -> std::io::Result<TcpListener> {
    TcpListener::bind(endereco.socket_addr()).await
}

/// Atende requisições até o processo terminar.
pub async fn servir(listener: TcpListener, estado: Estado) -> std::io::Result<()> {
    axum::serve(listener, rotas(estado)).await
}
