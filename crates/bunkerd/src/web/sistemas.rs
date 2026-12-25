//! As rotas dos sistemas das máquinas. Da página só vem o `id`; endereço e
//! SHA-256 são da lista do Bunker.

use crate::Estado;
use crate::maquinas::sistemas::ErroSistema;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use bunker_core::api::SistemaDisponivel;

pub fn rotas(estado: Estado) -> Router {
    Router::new()
        .route("/sistemas", get(listar))
        .route("/sistemas/{id}/baixar", post(baixar))
        .route("/sistemas/{id}/apagar", post(apagar))
        .with_state(estado)
}

impl IntoResponse for ErroSistema {
    fn into_response(self) -> Response {
        let status = match self {
            Self::ForaDaLista => StatusCode::NOT_FOUND,
            Self::JaBaixado | Self::Ocupado => StatusCode::CONFLICT,
            Self::SemEspaco { .. } => StatusCode::INSUFFICIENT_STORAGE,
            Self::Pasta(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        super::erro(status, &self.to_string())
    }
}

async fn listar(State(e): State<Estado>) -> Json<Vec<SistemaDisponivel>> {
    Json(e.sistemas.listar().await)
}

async fn baixar(
    State(e): State<Estado>,
    Path(id): Path<String>,
) -> Result<StatusCode, ErroSistema> {
    e.sistemas.baixar(&id).await?;
    tracing::info!("interface: baixando o sistema {id}");
    Ok(StatusCode::ACCEPTED)
}

async fn apagar(
    State(e): State<Estado>,
    Path(id): Path<String>,
) -> Result<StatusCode, ErroSistema> {
    e.sistemas.apagar(&id).await?;
    tracing::info!("interface: sistema {id} apagado");
    Ok(StatusCode::NO_CONTENT)
}
