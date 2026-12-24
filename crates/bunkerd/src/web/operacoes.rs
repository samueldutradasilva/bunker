//! Instalar e atualizar pela interface.
//!
//! Baixar uma imagem leva minutos, e o celular apaga a tela antes disso. Se
//! a operação vivesse dentro do pedido HTTP, ela morreria no meio junto com
//! a conexão. Por isso o pedido só confere, põe a operação para andar numa
//! tarefa própria e responde logo; a página acompanha por `GET /operacoes`.

use crate::{ErroApi, Estado, Permitidas};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use bunker_core::api::{Operacao, TipoDeOperacao};
use bunker_core::manifesto::Permissao;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::apps::ErroApp;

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
    fn comecar(
        &self,
        id: String,
        tipo: TipoDeOperacao,
        permitidas: Vec<Permissao>,
    ) -> Result<(), ErroApp> {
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
        let trabalho = tokio::spawn(async move {
            match tipo {
                TipoDeOperacao::Instalar => {
                    gerenciador.instalar_permitindo(&app, &permitidas).await
                }
                TipoDeOperacao::Atualizar => gerenciador.atualizar(&app, &permitidas).await,
            }
        });
        let lista = self.lista.clone();
        tokio::spawn(async move {
            // Esperar por fora garante um fim até se o trabalho entrar em pânico.
            let erro = match trabalho.await {
                Ok(Ok(app)) => {
                    tracing::info!("interface: {id} agora na versão {}", app.versao);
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
    o.comecar(id, TipoDeOperacao::Instalar, permitidas)?;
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
    o.comecar(id, TipoDeOperacao::Atualizar, permitidas)?;
    Ok(StatusCode::ACCEPTED)
}

/// Tira da lista o aviso de uma operação que falhou. A que anda fica.
async fn dispensar(State(o): State<Operacoes>, Path(id): Path<String>) -> StatusCode {
    let mut lista = o.lista.lock().unwrap();
    if lista.get(&id).is_some_and(|o| o.erro.is_some()) {
        lista.remove(&id);
    }
    StatusCode::NO_CONTENT
}
