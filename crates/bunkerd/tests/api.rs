//! Testes da API chamando o router em memória, sem abrir porta.

mod comum;

use axum::http::StatusCode;

#[tokio::test]
async fn saude_responde_ok() {
    let (status, corpo) = comum::bancada().get("/saude").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(corpo, serde_json::json!({ "status": "ok" }));
}

#[tokio::test]
async fn versao_traz_a_versao_do_bunkerd() {
    let (status, corpo) = comum::bancada().get("/versao").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(corpo["bunkerd"], bunkerd::VERSAO);
}

#[tokio::test]
async fn rota_inexistente_da_404() {
    let (status, _) = comum::bancada().get("/nao-existe").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn catalogo_lista_os_apps_com_permissoes() {
    let (status, corpo) = comum::bancada().get("/catalogo").await;
    assert_eq!(status, StatusCode::OK);
    let ids: Vec<_> = corpo
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["escuta", "home-assistant", "vaultwarden"]);
    assert_eq!(corpo[1]["permissoes"], serde_json::json!(["rede-do-host"]));
}
