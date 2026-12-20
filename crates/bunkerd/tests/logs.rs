//! Logs dos apps (T06): últimas linhas e acompanhamento ao vivo.

mod comum;

use axum::http::StatusCode;
use bunkerd::apps::docker::InfoConteiner;
use bunkerd::apps::docker::SituacaoDoConteiner::Rodando;
use http_body_util::BodyExt;
use std::sync::atomic::Ordering;
use std::time::Duration;

fn c(nome: &str) -> InfoConteiner {
    InfoConteiner {
        nome: nome.into(),
        situacao: Rodando,
    }
}

/// Lê pedaços do corpo até juntar `n` linhas (ou desistir em 2 s).
async fn ler_linhas(corpo: &mut axum::body::Body, n: usize) -> Vec<String> {
    let mut texto = String::new();
    while texto.lines().count() < n {
        let pedaco = tokio::time::timeout(Duration::from_secs(2), corpo.frame())
            .await
            .expect("o fluxo parou de mandar linhas")
            .expect("o fluxo terminou antes da hora")
            .unwrap();
        if let Ok(dados) = pedaco.into_data() {
            texto.push_str(std::str::from_utf8(&dados).unwrap());
        }
    }
    texto.lines().map(String::from).collect()
}

async fn com_vaultwarden_instalado() -> comum::Bancada {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    b.docker.definir(
        "bunker-vaultwarden",
        vec![c("bunker-vaultwarden-vaultwarden-1")],
    );
    b
}

#[tokio::test]
async fn ultimas_linhas_de_um_conteiner_sem_prefixo() {
    let b = com_vaultwarden_instalado().await;
    b.docker
        .definir_log("bunker-vaultwarden-vaultwarden-1", &["um", "dois", "três"]);
    let (status, corpo) = b.get("/apps/vaultwarden/logs?linhas=2").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(corpo, serde_json::json!({ "linhas": ["dois", "três"] }));
}

#[tokio::test]
async fn varios_conteineres_dizem_de_onde_veio_cada_linha() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    b.docker
        .definir("bunker-vaultwarden", vec![c("app-1"), c("db-1")]);
    b.docker.definir_log("app-1", &["subiu"]);
    b.docker.definir_log("db-1", &["pronto"]);
    let (_, corpo) = b.get("/apps/vaultwarden/logs").await;
    assert_eq!(
        corpo["linhas"],
        serde_json::json!(["app-1 | subiu", "db-1 | pronto"])
    );
}

#[tokio::test]
async fn pedido_de_linhas_demais_e_limitado() {
    let b = com_vaultwarden_instalado().await;
    let muitas: Vec<String> = (0..1500).map(|i| format!("linha {i}")).collect();
    let refs: Vec<&str> = muitas.iter().map(String::as_str).collect();
    b.docker
        .definir_log("bunker-vaultwarden-vaultwarden-1", &refs);
    let (_, corpo) = b.get("/apps/vaultwarden/logs?linhas=999999").await;
    let linhas = corpo["linhas"].as_array().unwrap();
    assert_eq!(linhas.len(), bunkerd::apps::gerenciador::MAXIMO_DE_LINHAS);
    assert_eq!(linhas.last().unwrap(), "linha 1499");
}

#[tokio::test]
async fn logs_de_app_nao_instalado_ou_fora_do_catalogo() {
    let b = comum::bancada();
    assert_eq!(
        b.get("/apps/vaultwarden/logs").await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        b.get("/apps/nao-existe/logs").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        b.abrir("/apps/vaultwarden/logs?seguir=true").await.0,
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn seguir_manda_as_ultimas_e_depois_as_novas_linhas() {
    let b = com_vaultwarden_instalado().await;
    b.docker.definir_log(
        "bunker-vaultwarden-vaultwarden-1",
        &["antiga 1", "antiga 2"],
    );
    let (status, mut corpo) = b.abrir("/apps/vaultwarden/logs?linhas=1&seguir=true").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ler_linhas(&mut corpo, 1).await, ["antiga 2"]);
    b.docker
        .escrever("bunker-vaultwarden-vaultwarden-1", "nova");
    assert_eq!(ler_linhas(&mut corpo, 1).await, ["nova"]);
}

#[tokio::test]
async fn largar_o_fluxo_fecha_o_acompanhamento() {
    let b = com_vaultwarden_instalado().await;
    let (_, mut corpo) = b.abrir("/apps/vaultwarden/logs?seguir=true").await;
    b.docker.escrever("bunker-vaultwarden-vaultwarden-1", "oi");
    ler_linhas(&mut corpo, 1).await;
    assert_eq!(b.docker.fluxos_abertos.load(Ordering::SeqCst), 1);
    drop(corpo); // o cliente desconectou
    assert_eq!(b.docker.fluxos_abertos.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn limite_de_acompanhamentos_simultaneos_e_liberado_ao_fechar() {
    let b = com_vaultwarden_instalado().await;
    let maximo = bunkerd::apps::gerenciador::MAXIMO_DE_ACOMPANHAMENTOS;
    let mut abertos = Vec::new();
    for _ in 0..maximo {
        let (status, corpo) = b.abrir("/apps/vaultwarden/logs?seguir=true").await;
        assert_eq!(status, StatusCode::OK);
        abertos.push(corpo);
    }
    let (status, corpo) = b.abrir("/apps/vaultwarden/logs?seguir=true").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    let erro = corpo.collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&erro).contains("acompanhamentos de log abertos"));

    abertos.pop();
    let (status, _) = b.abrir("/apps/vaultwarden/logs?seguir=true").await;
    assert_eq!(status, StatusCode::OK);
}
