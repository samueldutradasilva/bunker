//! Testes da API chamando o router em memória, sem abrir porta.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn get_json(caminho: &str) -> (StatusCode, serde_json::Value) {
    let resposta = bunkerd::rotas()
        .oneshot(Request::get(caminho).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = resposta.status();
    let bytes = resposta.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

#[tokio::test]
async fn saude_responde_ok() {
    let (status, corpo) = get_json("/saude").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(corpo, serde_json::json!({ "status": "ok" }));
}

#[tokio::test]
async fn versao_traz_a_versao_do_bunkerd() {
    let (status, corpo) = get_json("/versao").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(corpo["bunkerd"], bunkerd::VERSAO);
}

#[tokio::test]
async fn rota_inexistente_da_404() {
    let (status, _) = get_json("/nao-existe").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
