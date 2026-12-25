//! Instalar, atualizar e remover pela interface.
//!
//! Baixar uma imagem leva minutos, e o celular apaga a tela antes disso. Se
//! a operação vivesse dentro do pedido HTTP, ela morreria no meio junto com
//! a conexão. Por isso o pedido só confere, põe a operação para andar numa
//! tarefa própria e responde logo; a página acompanha por `GET /operacoes`.

use crate::{ErroApi, Estado, Permitidas};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use bunker_core::api::{Operacao, Remocao, TipoDeOperacao};
use bunker_core::manifesto::Permissao;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::apps::ErroApp;

/// O que pôr para andar.
enum Trabalho {
    Instalar(Vec<Permissao>),
    Atualizar(Vec<Permissao>),
    Remover { apagar_dados: bool },
}

/// Só na memória: se o `bunkerd` reiniciar, a operação morreu com ele.
#[derive(Clone)]
pub struct Operacoes {
    estado: Estado,
    lista: Arc<Mutex<BTreeMap<String, Operacao>>>,
}

pub fn rotas(operacoes: Operacoes) -> Router {
    Router::new()
        .route("/operacoes", get(listar))
        .route("/operacoes/{id}/dispensar", post(dispensar))
        .route("/apps/{id}/instalar", post(instalar))
        .route("/apps/{id}/atualizar", post(atualizar))
        .route("/apps/{id}/remover", post(remover))
        .with_state(operacoes)
}

impl Operacoes {
    pub fn new(estado: Estado) -> Self {
        Self {
            estado,
            lista: Arc::default(),
        }
    }

    /// Uma por app. Uma que falhou dá lugar à nova tentativa.
    fn comecar(&self, id: String, trabalho: Trabalho) -> Result<(), ErroApp> {
        let tipo = match trabalho {
            Trabalho::Instalar(_) => TipoDeOperacao::Instalar,
            Trabalho::Atualizar(_) => TipoDeOperacao::Atualizar,
            Trabalho::Remover { .. } => TipoDeOperacao::Remover,
        };
        {
            let mut lista = self.lista.lock().unwrap();
            if lista.get(&id).is_some_and(|o| o.erro.is_none()) {
                return Err(ErroApp::Ocupado(id));
            }
            let nova = Operacao {
                app: id.clone(),
                tipo,
                erro: None,
            };
            lista.insert(id.clone(), nova);
        }
        let gerenciador = self.estado.gerenciador.clone();
        let app = id.clone();
        let andando = tokio::spawn(async move {
            match trabalho {
                Trabalho::Instalar(permitidas) => {
                    let novo = gerenciador.instalar_permitindo(&app, &permitidas).await?;
                    Ok(format!("instalado na versão {}", novo.versao))
                }
                Trabalho::Atualizar(permitidas) => {
                    let novo = gerenciador.atualizar(&app, &permitidas).await?;
                    Ok(format!("atualizado para {}", novo.versao))
                }
                Trabalho::Remover { apagar_dados: true } => {
                    gerenciador.remover_e_apagar_dados(&app).await?;
                    Ok("removido, dados apagados".into())
                }
                Trabalho::Remover {
                    apagar_dados: false,
                } => {
                    gerenciador.remover(&app).await?;
                    Ok::<String, ErroApp>("removido, dados mantidos".into())
                }
            }
        });
        let lista = self.lista.clone();
        tokio::spawn(async move {
            // Esperar por fora garante um fim até se o trabalho entrar em pânico.
            let erro = match andando.await {
                Ok(Ok(feito)) => {
                    tracing::info!("interface: {id} {feito}");
                    None
                }
                Ok(Err(e)) => Some(e.to_string()),
                Err(_) => Some("a operação parou por um defeito do Bunker".into()),
            };
            let mut lista = lista.lock().unwrap();
            match erro {
                None => {
                    lista.remove(&id);
                }
                Some(e) => {
                    tracing::error!("interface: {id}: {e}");
                    if let Some(o) = lista.get_mut(&id) {
                        o.erro = Some(e);
                    }
                }
            }
        });
        Ok(())
    }
}

async fn listar(State(o): State<Operacoes>) -> Json<Vec<Operacao>> {
    Json(o.lista.lock().unwrap().values().cloned().collect())
}

async fn instalar(
    State(o): State<Operacoes>,
    Path(id): Path<String>,
    Query(pedido): Query<Permitidas>,
) -> Result<StatusCode, ErroApi> {
    let permitidas = pedido.lista();
    o.estado
        .gerenciador
        .conferir_instalacao(&id, &permitidas)
        .await?;
    o.comecar(id, Trabalho::Instalar(permitidas))?;
    Ok(StatusCode::ACCEPTED)
}

async fn atualizar(
    State(o): State<Operacoes>,
    Path(id): Path<String>,
    Query(pedido): Query<Permitidas>,
) -> Result<StatusCode, ErroApi> {
    let permitidas = pedido.lista();
    o.estado
        .gerenciador
        .conferir_atualizacao(&id, &permitidas)
        .await?;
    o.comecar(id, Trabalho::Atualizar(permitidas))?;
    Ok(StatusCode::ACCEPTED)
}

/// Apagar os dados não tem volta: além da tela, o servidor também exige o
/// nome do app escrito no pedido. Corpo estranho é recusado, nunca adivinhado.
async fn remover(
    State(o): State<Operacoes>,
    Path(id): Path<String>,
    corpo: String,
) -> Result<Response, ErroApi> {
    let Ok(pedido) = serde_json::from_str::<Remocao>(&corpo) else {
        return Ok(super::erro(StatusCode::BAD_REQUEST, "pedido inválido"));
    };
    if pedido.apagar_dados_de.as_ref().is_some_and(|n| *n != id) {
        return Ok(super::erro(
            StatusCode::BAD_REQUEST,
            "o nome digitado não é o deste app; nada foi removido",
        ));
    }
    o.estado.gerenciador.conferir_remocao(&id).await?;
    let apagar_dados = pedido.apagar_dados_de.is_some();
    o.comecar(id, Trabalho::Remover { apagar_dados })?;
    Ok(StatusCode::ACCEPTED.into_response())
}

/// Tira da lista o aviso de uma operação que falhou. A que anda fica.
async fn dispensar(State(o): State<Operacoes>, Path(id): Path<String>) -> StatusCode {
    let mut lista = o.lista.lock().unwrap();
    if lista.get(&id).is_some_and(|o| o.erro.is_some()) {
        lista.remove(&id);
    }
    StatusCode::NO_CONTENT
}
