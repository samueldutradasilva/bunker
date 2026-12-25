//! Montagem comum dos testes: catálogo do repositório, pasta de dados
//! temporária e executor falso.

#![allow(dead_code)]

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use bunker_core::catalogo::Catalogo;
use bunkerd::apps::Gerenciador;
use bunkerd::apps::executor::ExecutorFalso;
use bunkerd::maquinas::{Maquinas, sistemas::Sistemas, virtuais::Virtuais};
use http_body_util::BodyExt;
use std::path::Path;
use std::sync::Arc;
use tower::ServiceExt;

const LISTA_DE_SISTEMAS: &str = include_str!("../../../../catalogo/sistemas.toml");

pub struct Bancada {
    pub estado: bunkerd::Estado,
    pub executor: Arc<ExecutorFalso>,
    pub docker: Arc<bunkerd::apps::docker::LeitorFalso>,
    pub dados: tempfile::TempDir,
}

pub fn catalogo_do_repositorio() -> Arc<Catalogo> {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalogo");
    Arc::new(Catalogo::carregar(&raiz).unwrap().0)
}

pub fn bancada() -> Bancada {
    bancada_com(catalogo_do_repositorio())
}

/// Bancada com o catálogo de teste (`tests/catalogo-teste`), que tem apps
/// mínimos para casos que o catálogo real não cobre sozinho.
#[allow(dead_code)]
pub fn bancada_de_teste() -> Bancada {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/catalogo-teste");
    let (catalogo, recusados) = Catalogo::carregar(&raiz).unwrap();
    assert!(recusados.is_empty(), "{recusados:?}");
    bancada_com(Arc::new(catalogo))
}

fn bancada_com(catalogo: Arc<Catalogo>) -> Bancada {
    let executor = Arc::new(ExecutorFalso::default());
    let docker = Arc::new(bunkerd::apps::docker::LeitorFalso::default());
    let dados = tempfile::tempdir().unwrap();
    let gerenciador = Gerenciador::new(catalogo, dados.path(), executor.clone())
        .sem_espera_do_tailscale()
        .com_leitor(docker.clone());
    let sistemas = bunker_core::sistemas::ler(LISTA_DE_SISTEMAS).unwrap();
    let sistemas = Arc::new(Sistemas::new(sistemas, dados.path(), executor.clone()));
    let maquinas = Arc::new(Maquinas::new(executor.clone()).com_sinais_em(dados.path()));
    Bancada {
        estado: bunkerd::Estado {
            gerenciador: Arc::new(gerenciador),
            virtuais: Arc::new(Virtuais::new(
                maquinas.clone(),
                sistemas.clone(),
                dados.path(),
            )),
            maquinas,
            sistemas,
        },
        executor,
        docker,
        dados,
    }
}

impl Bancada {
    pub async fn pedir(&self, metodo: Method, caminho: &str) -> (StatusCode, serde_json::Value) {
        let resposta = bunkerd::rotas(self.estado.clone())
            .oneshot(
                Request::builder()
                    .method(metodo)
                    .uri(caminho)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = resposta.status();
        let bytes = resposta.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap_or_default())
    }

    /// Pedido cuja resposta é um fluxo: devolve o status e o corpo cru,
    /// para o teste ler pedaço por pedaço (ou largar).
    pub async fn abrir(&self, caminho: &str) -> (StatusCode, axum::body::Body) {
        let resposta = bunkerd::rotas(self.estado.clone())
            .oneshot(Request::get(caminho).body(Body::empty()).unwrap())
            .await
            .unwrap();
        (resposta.status(), resposta.into_body())
    }

    pub async fn get(&self, caminho: &str) -> (StatusCode, serde_json::Value) {
        self.pedir(Method::GET, caminho).await
    }

    pub async fn post(&self, caminho: &str) -> (StatusCode, serde_json::Value) {
        self.pedir(Method::POST, caminho).await
    }
}
