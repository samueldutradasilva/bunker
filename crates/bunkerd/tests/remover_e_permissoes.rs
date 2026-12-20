//! T08: remover com escolha sobre os dados, e confirmação de permissões
//! especiais na instalação. Cada proteção tem o ataque e o caso legítimo.

mod comum;

use axum::http::StatusCode;
use std::fs;
use std::os::unix::fs::symlink;

/// Uma pasta fora da raiz do Bunker, com um arquivo que nunca pode sumir.
fn vitima() -> tempfile::TempDir {
    let fora = tempfile::tempdir().unwrap();
    fs::write(fora.path().join("importante.txt"), "não apague").unwrap();
    fora
}

#[tokio::test]
async fn remover_sem_pedir_mantem_os_dados() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    fs::write(b.dados.path().join("apps/vaultwarden/data/db.sqlite3"), "x").unwrap();
    let (status, _) = b.post("/apps/vaultwarden/remover").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(
        b.dados
            .path()
            .join("apps/vaultwarden/data/db.sqlite3")
            .is_file()
    );
    let (status, _) = b.post("/apps/vaultwarden/remover?apagar_dados=false").await;
    assert_eq!(status, StatusCode::CONFLICT, "já não está instalado");
    assert!(
        b.dados
            .path()
            .join("apps/vaultwarden/data/db.sqlite3")
            .is_file()
    );
}

#[tokio::test]
async fn apagar_dados_apaga_so_a_pasta_do_app() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    b.post("/apps/home-assistant/instalar?permitir=rede-do-host")
        .await;
    let (status, _) = b.post("/apps/vaultwarden/remover?apagar_dados=true").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!b.dados.path().join("apps/vaultwarden").exists());
    assert!(
        b.dados.path().join("apps/home-assistant/config").is_dir(),
        "o outro app fica"
    );
    assert!(b.dados.path().join("estado.json").is_file());
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn da_para_apagar_os_dados_depois_de_remover() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    b.post("/apps/vaultwarden/remover").await;
    let docker_antes = b.executor.historico_de("docker").len();
    let (status, _) = b.post("/apps/vaultwarden/remover?apagar_dados=true").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!b.dados.path().join("apps/vaultwarden").exists());
    assert_eq!(
        b.executor.historico_de("docker").len(),
        docker_antes,
        "só apaga a pasta; nada de Docker"
    );
}

#[tokio::test]
async fn pasta_de_dados_trocada_por_link_nao_e_seguida() {
    let b = comum::bancada();
    let fora = vitima();
    b.post("/apps/vaultwarden/instalar").await;
    let dados = b.dados.path().join("apps/vaultwarden");
    fs::remove_dir_all(&dados).unwrap();
    symlink(fora.path(), &dados).unwrap();
    let (status, corpo) = b.post("/apps/vaultwarden/remover?apagar_dados=true").await;
    assert_eq!(status, StatusCode::CONFLICT, "{corpo}");
    assert!(
        corpo["erro"].as_str().unwrap().starts_with(
            "o app \"vaultwarden\" foi removido, mas os dados não puderam ser apagados"
        ),
        "{corpo}"
    );
    assert!(fora.path().join("importante.txt").is_file());
}

#[tokio::test]
async fn pasta_apps_trocada_por_link_nao_e_seguida() {
    let b = comum::bancada();
    let fora = vitima();
    fs::create_dir(fora.path().join("vaultwarden")).unwrap();
    fs::write(fora.path().join("vaultwarden/importante.txt"), "não apague").unwrap();
    symlink(fora.path(), b.dados.path().join("apps")).unwrap();
    let (status, _) = b.post("/apps/vaultwarden/remover?apagar_dados=true").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(fora.path().join("vaultwarden/importante.txt").is_file());
}

#[tokio::test]
async fn id_com_ponto_ponto_nao_chega_a_apagar_nada() {
    let b = comum::bancada();
    for id in ["..", "..%2F..", "..%2F..%2Fetc", "vaultwarden%2F.."] {
        let (status, _) = b
            .post(&format!("/apps/{id}/remover?apagar_dados=true"))
            .await;
        assert!(
            status == StatusCode::NOT_FOUND || status == StatusCode::BAD_REQUEST,
            "{id}: {status}"
        );
    }
    assert!(b.dados.path().exists());
}

#[tokio::test]
async fn home_assistant_sem_confirmar_a_rede_do_host_e_recusado() {
    let b = comum::bancada();
    let (status, corpo) = b.post("/apps/home-assistant/instalar").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let erro = corpo["erro"].as_str().unwrap();
    assert!(erro.contains("rede-do-host"), "{erro}");
    assert!(
        erro.ends_with("bunker apps instalar home-assistant --permitir rede-do-host"),
        "{erro}"
    );
    assert!(
        b.executor.historico().is_empty(),
        "nenhum comando antes da confirmação"
    );
    assert!(!b.dados.path().join("apps/home-assistant").exists());
    let (_, lista) = b.get("/apps").await;
    assert!(lista.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn confirmacao_com_nome_errado_ou_vazio_nao_vale() {
    let b = comum::bancada();
    for q in [
        "?permitir=",
        "?permitir=rede-do-hots",
        "?permitir=REDE-DO-HOST",
        "?outra=rede-do-host",
    ] {
        let (status, _) = b.post(&format!("/apps/home-assistant/instalar{q}")).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{q}");
    }
    assert!(b.executor.historico().is_empty());
}

#[tokio::test]
async fn home_assistant_com_confirmacao_instala() {
    let b = comum::bancada();
    let (status, corpo) = b
        .post("/apps/home-assistant/instalar?permitir=rede-do-host")
        .await;
    assert_eq!(status, StatusCode::OK, "{corpo}");
    assert_eq!(corpo["id"], "home-assistant");
}

#[tokio::test]
async fn app_sem_permissao_especial_nao_precisa_confirmar() {
    let b = comum::bancada();
    let (status, _) = b.post("/apps/vaultwarden/instalar").await;
    assert_eq!(status, StatusCode::OK);
}
