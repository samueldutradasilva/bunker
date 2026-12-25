//! Biblioteca do `bunkerd`.
//!
//! O `main.rs` só lê a configuração e liga o servidor. Toda a lógica fica
//! aqui, para que os testes consigam montar o mesmo servidor sem abrir
//! portas de verdade.

pub mod apps;
pub mod maquinas;
pub mod recursos;
pub mod soquete;
pub mod web;

use apps::{ErroApp, Gerenciador};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use bunker_core::api::{self, AppDoCatalogo, Saude, Versao};
use bunker_core::endereco::EnderecoLocal;
use bunker_core::manifesto::Permissao;
use futures_util::StreamExt;
use std::sync::Arc;
use tokio::net::{TcpListener, UnixListener};

/// Versão deste binário, lida do `Cargo.toml` na compilação.
pub const VERSAO: &str = env!("CARGO_PKG_VERSION");

/// O que as rotas compartilham. `Arc` permite que várias requisições ao
/// mesmo tempo usem o mesmo gerenciador sem copiá-lo.
#[derive(Clone)]
pub struct Estado {
    pub gerenciador: Arc<Gerenciador>,
    pub maquinas: Arc<maquinas::Maquinas>,
    pub sistemas: Arc<maquinas::sistemas::Sistemas>,
    pub virtuais: Arc<maquinas::virtuais::Virtuais>,
}

/// Monta as rotas da API. Um `Router` do axum é uma tabela
/// "caminho + método HTTP → função que responde".
pub fn rotas(estado: Estado) -> Router {
    Router::new()
        .route("/saude", get(saude))
        .route("/versao", get(versao))
        .route("/catalogo", get(catalogo))
        .route("/apps", get(instalados))
        .route("/maquinas", get(maquinas_virtuais))
        .route("/apps/{id}/instalar", post(instalar))
        .route("/apps/{id}/remover", post(remover))
        .route("/apps/{id}/logs", get(logs))
        .route("/apps/{id}/atualizar", post(atualizar))
        .route("/apps/{id}/segredos", get(segredos))
        .route("/apps/{id}/iniciar", post(iniciar))
        .route("/apps/{id}/parar", post(parar))
        .route("/apps/{id}/reiniciar", post(reiniciar))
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
    Json(
        estado
            .gerenciador
            .catalogo()
            .apps()
            .map(AppDoCatalogo::from)
            .collect(),
    )
}

async fn maquinas_virtuais(State(estado): State<Estado>) -> Json<api::Maquinas> {
    Json(estado.maquinas.conferir().await)
}

async fn instalados(State(estado): State<Estado>) -> Result<Json<Vec<api::AppInstalado>>, ErroApi> {
    if let Err(e) = estado.gerenciador.revisar_avisos().await {
        tracing::warn!("ao revisar avisos do Tailscale: {e}");
    }
    let arquivo = estado.gerenciador.instalados().await?;
    let mut lista = Vec::new();
    for (id, app) in arquivo.apps {
        lista.push(para_api(&estado.gerenciador, id, app).await);
    }
    Ok(Json(lista))
}

async fn para_api(
    g: &Gerenciador,
    id: String,
    app: apps::estado::AppInstalado,
) -> api::AppInstalado {
    let situacao = g.situacao(&id, &app).await;
    let nome = g.catalogo().obter(&id).map(|m| m.metadados.nome.clone());
    api::AppInstalado {
        nome: nome.unwrap_or_else(|| id.clone()),
        versao_disponivel: g.versao_disponivel(&id, &app.versao),
        permissoes_novas: g.permissoes_novas(&id, &app),
        id,
        versao: app.versao,
        endereco: app.endereco,
        aviso: app.aviso,
        estado: situacao.estado.into(),
        motivo: situacao.motivo,
    }
}

/// O que `instalar` e `atualizar` recebem.
#[derive(serde::Deserialize)]
struct Permitidas {
    /// Permissões confirmadas pelo dono, separadas por vírgula
    /// (`?permitir=rede-do-host`). Nome desconhecido não confirma nada.
    #[serde(default)]
    permitir: String,
}

impl Permitidas {
    fn lista(&self) -> Vec<Permissao> {
        self.permitir
            .split(',')
            .filter_map(|n| Permissao::pelo_nome(n.trim()))
            .collect()
    }
}

async fn instalar(
    State(estado): State<Estado>,
    Path(id): Path<String>,
    axum::extract::Query(pedido): axum::extract::Query<Permitidas>,
) -> Result<Json<api::AppInstalado>, ErroApi> {
    let app = estado
        .gerenciador
        .instalar_permitindo(&id, &pedido.lista())
        .await?;
    tracing::info!("app {id} {} instalado", app.versao);
    Ok(Json(para_api(&estado.gerenciador, id, app).await))
}

#[derive(serde::Deserialize)]
struct PedidoDeLogs {
    linhas: Option<usize>,
    #[serde(default)]
    seguir: bool,
}

/// `GET /apps/{id}/logs?linhas=N`: JSON `{"linhas": [...]}`.
/// Com `&seguir=true`: texto puro, uma linha por vez, até o cliente sair.
async fn logs(
    State(estado): State<Estado>,
    Path(id): Path<String>,
    axum::extract::Query(pedido): axum::extract::Query<PedidoDeLogs>,
) -> Result<Response, ErroApi> {
    let n = pedido.linhas.unwrap_or(100);
    if pedido.seguir {
        let fluxo = estado.gerenciador.acompanhar_logs(&id, n).await?;
        let corpo = axum::body::Body::from_stream(
            fluxo.map(|linha| Ok::<_, std::convert::Infallible>(format!("{linha}\n"))),
        );
        Ok((
            [(
                axum::http::header::CONTENT_TYPE,
                "text/plain; charset=utf-8",
            )],
            corpo,
        )
            .into_response())
    } else {
        let linhas = estado.gerenciador.logs(&id, n).await?;
        Ok(Json(api::Logs { linhas }).into_response())
    }
}

/// `GET /apps/{id}/segredos`: os valores gerados para o app. Só pela API
/// local (socket); nunca vão para log.
async fn segredos(
    State(estado): State<Estado>,
    Path(id): Path<String>,
) -> Result<Json<std::collections::BTreeMap<String, String>>, ErroApi> {
    Ok(Json(estado.gerenciador.segredos(&id).await?))
}

async fn atualizar(
    State(estado): State<Estado>,
    Path(id): Path<String>,
    axum::extract::Query(pedido): axum::extract::Query<Permitidas>,
) -> Result<Json<api::AppInstalado>, ErroApi> {
    let app = estado.gerenciador.atualizar(&id, &pedido.lista()).await?;
    tracing::info!("app {id} atualizado para {}", app.versao);
    Ok(Json(para_api(&estado.gerenciador, id, app).await))
}

async fn iniciar(
    State(estado): State<Estado>,
    Path(id): Path<String>,
) -> Result<StatusCode, ErroApi> {
    estado.gerenciador.iniciar(&id).await?;
    tracing::info!("app {id} iniciado");
    Ok(StatusCode::NO_CONTENT)
}

async fn parar(
    State(estado): State<Estado>,
    Path(id): Path<String>,
) -> Result<StatusCode, ErroApi> {
    estado.gerenciador.parar(&id).await?;
    tracing::info!("app {id} parado");
    Ok(StatusCode::NO_CONTENT)
}

async fn reiniciar(
    State(estado): State<Estado>,
    Path(id): Path<String>,
) -> Result<StatusCode, ErroApi> {
    estado.gerenciador.reiniciar(&id).await?;
    tracing::info!("app {id} reiniciado");
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
struct PedidoDeRemocao {
    #[serde(default)]
    apagar_dados: bool,
}

async fn remover(
    State(estado): State<Estado>,
    Path(id): Path<String>,
    axum::extract::Query(pedido): axum::extract::Query<PedidoDeRemocao>,
) -> Result<StatusCode, ErroApi> {
    if pedido.apagar_dados {
        estado.gerenciador.remover_e_apagar_dados(&id).await?;
        tracing::info!("app {id} removido, dados apagados");
    } else {
        estado.gerenciador.remover(&id).await?;
        tracing::info!("app {id} removido, dados mantidos");
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Converte os erros de app em respostas HTTP com corpo `{"erro": ...}`.
pub struct ErroApi(ErroApp);

impl From<ErroApp> for ErroApi {
    fn from(e: ErroApp) -> Self {
        Self(e)
    }
}

impl IntoResponse for ErroApi {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            ErroApp::ForaDoCatalogo(_) => StatusCode::NOT_FOUND,
            ErroApp::PermissaoNaoConfirmada { .. } => StatusCode::FORBIDDEN,
            ErroApp::DadosNaoApagados { .. } => StatusCode::CONFLICT,
            ErroApp::Ocupado(_)
            | ErroApp::JaInstalado(_)
            | ErroApp::JaAtualizado { .. }
            | ErroApp::NaoInstalado(_)
            | ErroApp::Pasta(_) => StatusCode::CONFLICT,
            ErroApp::Docker { .. }
            | ErroApp::SemDocker(_)
            | ErroApp::Leitura(_)
            | ErroApp::AtualizacaoDesfeita { .. }
            | ErroApp::VoltaFalhou { .. } => StatusCode::BAD_GATEWAY,
            ErroApp::MuitosAcompanhamentos(_) => StatusCode::TOO_MANY_REQUESTS,
            ErroApp::Estado(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        if status.is_server_error() {
            tracing::error!("{}", self.0);
        }
        (
            status,
            Json(api::Erro {
                erro: self.0.to_string(),
            }),
        )
            .into_response()
    }
}

/// Abre a porta da interface. Recebe um `EnderecoLocal`, então só consegue escutar
/// em loopback: o tipo garante isso antes de chegar aqui.
pub async fn escutar(endereco: EnderecoLocal) -> std::io::Result<TcpListener> {
    TcpListener::bind(endereco.socket_addr()).await
}

/// Atende a API local, sem login, até o processo terminar. Recebe um socket
/// Unix, então não há como pô-la numa porta por engano.
pub async fn servir(listener: UnixListener, estado: Estado) -> std::io::Result<()> {
    axum::serve(listener, rotas(estado)).await
}
