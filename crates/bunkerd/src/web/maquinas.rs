//! As rotas das máquinas. Da página vêm só nome, números e o `id` do sistema.
//!
//! Cada mudança roda numa tarefa própria: se a página fechar no meio, o
//! pedido é cancelado, mas a mudança vai até o fim.

use crate::Estado;
use crate::maquinas::virtuais::{Acao, ErroMaquina, Virtuais};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use bunker_core::api::{ListaDeMaquinas, NovaMaquina, RemocaoDeMaquina};
use std::sync::Arc;

pub fn rotas(estado: Estado) -> Router {
    Router::new()
        .route("/virtuais", get(listar).post(criar))
        .route("/virtuais/{nome}/remover", post(remover))
        .route("/virtuais/{nome}/{acao}", post(agir))
        .route("/sobras/{nome}/trazer-de-volta", post(trazer_de_volta))
        .route("/sobras/{nome}/apagar", post(apagar_sobra))
        .with_state(estado.virtuais)
}

impl IntoResponse for ErroMaquina {
    fn into_response(self) -> Response {
        let status = match self {
            Self::NomeInvalido | Self::NomeNaoConfere | Self::Conta(_) | Self::ForaDoLimite(_) => {
                StatusCode::BAD_REQUEST
            }
            Self::NaoExiste => StatusCode::NOT_FOUND,
            Self::NaoPode(_) | Self::ServidorNaoPronto(_) => StatusCode::CONFLICT,
            Self::Libvirt(_) => StatusCode::BAD_GATEWAY,
            Self::Pasta(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        if status.is_server_error() {
            tracing::error!("máquinas: {self}");
        }
        super::erro(status, &self.to_string())
    }
}

type Dono = State<Arc<Virtuais>>;

async fn ate_o_fim(
    feito: String,
    mudanca: impl Future<Output = Result<(), ErroMaquina>> + Send + 'static,
) -> Response {
    let tarefa = tokio::spawn(async move {
        let r = mudanca.await;
        if r.is_ok() {
            tracing::info!("interface: máquina {feito}");
        }
        r
    });
    match tarefa.await {
        Ok(Ok(())) => StatusCode::NO_CONTENT.into_response(),
        Ok(Err(e)) => e.into_response(),
        Err(_) => super::erro(
            StatusCode::INTERNAL_SERVER_ERROR,
            "a operação parou por um defeito do Bunker",
        ),
    }
}

async fn listar(State(v): Dono) -> Result<Json<ListaDeMaquinas>, ErroMaquina> {
    v.listar().await.map(Json)
}

fn invalido() -> Response {
    super::erro(StatusCode::BAD_REQUEST, "pedido inválido")
}

async fn criar(State(v): Dono, corpo: String) -> Response {
    let Ok(pedido) = serde_json::from_str::<NovaMaquina>(&corpo) else {
        return invalido();
    };
    ate_o_fim("criada".into(), async move { v.criar(pedido).await }).await
}

async fn agir(State(v): Dono, Path((nome, acao)): Path<(String, String)>) -> Response {
    let Some(acao) = Acao::pelo_nome(&acao) else {
        return super::erro(StatusCode::NOT_FOUND, "não encontrado");
    };
    ate_o_fim(
        format!("{acao:?}"),
        async move { v.agir(&nome, acao).await },
    )
    .await
}

async fn remover(State(v): Dono, Path(nome): Path<String>, corpo: String) -> Response {
    let Ok(pedido) = serde_json::from_str::<RemocaoDeMaquina>(&corpo) else {
        return invalido();
    };
    ate_o_fim("removida".into(), async move {
        v.remover(&nome, pedido.apagar_disco_de.as_deref()).await
    })
    .await
}

async fn trazer_de_volta(State(v): Dono, Path(nome): Path<String>) -> Response {
    ate_o_fim("trazida de volta".into(), async move {
        v.trazer_de_volta(&nome).await
    })
    .await
}

async fn apagar_sobra(State(v): Dono, Path(nome): Path<String>, corpo: String) -> Response {
    let Ok(RemocaoDeMaquina {
        apagar_disco_de: Some(digitado),
    }) = serde_json::from_str(&corpo)
    else {
        return invalido();
    };
    ate_o_fim("apagada".into(), async move {
        v.apagar_sobra(&nome, &digitado).await
    })
    .await
}
