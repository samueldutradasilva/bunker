//! Instalar e remover com o executor falso: confere os comandos pedidos
//! ao Docker, as pastas criadas e o que é desfeito quando algo falha.

mod comum;

use axum::http::StatusCode;
use std::fs;

#[tokio::test]
async fn instalar_baixa_e_sobe_o_app_com_projeto_e_pastas_do_bunker() {
    let b = comum::bancada();
    let (status, corpo) = b.post("/apps/vaultwarden/instalar").await;
    assert_eq!(status, StatusCode::OK, "{corpo}");
    assert_eq!(corpo["versao"], "1.37.5");

    let raiz = b.dados.path().display().to_string();
    let base = format!(
        "docker compose --project-name bunker-vaultwarden --file {raiz}/compose/vaultwarden/docker-compose.yml --project-directory {raiz}/apps/vaultwarden --env-file {raiz}/compose/vaultwarden/vazio.env"
    );
    assert_eq!(
        b.executor.historico_de("docker"),
        [
            format!("{base} pull"),
            format!("{base} up -d --remove-orphans")
        ]
    );
    assert!(b.dados.path().join("apps/vaultwarden/data").is_dir());
    let compose = fs::read_to_string(
        b.dados
            .path()
            .join("compose/vaultwarden/docker-compose.yml"),
    )
    .unwrap();
    assert!(compose.contains("vaultwarden/server:1.37.5"));

    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["id"], "vaultwarden");
    assert_eq!(lista[0]["versao"], "1.37.5");
}

#[tokio::test]
async fn falha_ao_subir_desfaz_tudo_e_explica_em_portugues() {
    let b = comum::bancada();
    b.executor.falhar_quando(" up ");
    let (status, corpo) = b.post("/apps/vaultwarden/instalar").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(
        corpo["erro"],
        "o Docker falhou ao iniciar: erro simulado pelo teste"
    );
    let historico = b.executor.historico();
    assert!(
        historico
            .last()
            .unwrap()
            .ends_with(" down --remove-orphans"),
        "{historico:?}"
    );
    assert!(!b.dados.path().join("apps/vaultwarden").exists());
    assert!(!b.dados.path().join("compose/vaultwarden").exists());
    assert_eq!(b.get("/apps").await.1, serde_json::json!([]));
}

#[tokio::test]
async fn falha_ao_baixar_imagem_nao_tenta_subir() {
    let b = comum::bancada();
    b.executor.falhar_quando(" pull");
    let (status, corpo) = b.post("/apps/vaultwarden/instalar").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(
        corpo["erro"]
            .as_str()
            .unwrap()
            .contains("baixar as imagens")
    );
    assert!(!b.executor.historico().iter().any(|c| c.contains(" up ")));
}

#[tokio::test]
async fn falha_mantem_dados_que_ja_existiam() {
    let b = comum::bancada();
    let antigos = b.dados.path().join("apps/vaultwarden/data");
    fs::create_dir_all(&antigos).unwrap();
    fs::write(antigos.join("db.sqlite3"), "cofre").unwrap();
    b.executor.falhar_quando(" up ");
    b.post("/apps/vaultwarden/instalar").await;
    assert_eq!(
        fs::read_to_string(antigos.join("db.sqlite3")).unwrap(),
        "cofre"
    );
}

#[tokio::test]
async fn app_fora_do_catalogo_da_404_sem_tocar_em_nada() {
    let b = comum::bancada();
    for id in [
        "nao-existe",
        "..%2F..%2Fetc",
        "vaultwarden%3B%20rm%20-rf%20%2F",
    ] {
        let (status, _) = b.post(&format!("/apps/{id}/instalar")).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{id}");
    }
    assert!(b.executor.historico().is_empty());
    assert_eq!(fs::read_dir(b.dados.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn instalar_duas_vezes_da_conflito() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    let (status, corpo) = b.post("/apps/vaultwarden/instalar").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(corpo["erro"], "o app \"vaultwarden\" já está instalado");
}

#[tokio::test]
async fn link_simbolico_na_pasta_de_dados_e_recusado_antes_do_docker() {
    let b = comum::bancada();
    let fora = tempfile::tempdir().unwrap();
    fs::create_dir_all(b.dados.path().join("apps/vaultwarden")).unwrap();
    std::os::unix::fs::symlink(fora.path(), b.dados.path().join("apps/vaultwarden/data")).unwrap();
    let (status, corpo) = b.post("/apps/vaultwarden/instalar").await;
    assert_eq!(status, StatusCode::CONFLICT, "{corpo}");
    assert!(corpo["erro"].as_str().unwrap().contains("link simbólico"));
    assert!(
        !b.executor
            .historico()
            .iter()
            .any(|c| c.contains(" pull") || c.contains(" up "))
    );
    // O link e a pasta para onde ele aponta continuam lá.
    assert!(fora.path().exists());
}

#[tokio::test]
async fn remover_derruba_o_projeto_e_mantem_os_dados() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    fs::write(
        b.dados.path().join("apps/vaultwarden/data/db.sqlite3"),
        "cofre",
    )
    .unwrap();
    let (status, _) = b.post("/apps/vaultwarden/remover").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(
        b.executor
            .historico()
            .last()
            .unwrap()
            .ends_with(" down --remove-orphans")
    );
    assert!(
        b.dados
            .path()
            .join("apps/vaultwarden/data/db.sqlite3")
            .exists()
    );
    assert!(!b.dados.path().join("compose/vaultwarden").exists());
    assert_eq!(b.get("/apps").await.1, serde_json::json!([]));
}

#[tokio::test]
async fn remover_app_nao_instalado_da_conflito() {
    let b = comum::bancada();
    let (status, corpo) = b.post("/apps/vaultwarden/remover").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(corpo["erro"], "o app \"vaultwarden\" não está instalado");
}

#[tokio::test]
async fn estado_sobrevive_a_um_novo_gerenciador() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    // Outro gerenciador na mesma pasta = o bunkerd depois de reiniciar.
    let novo = bunkerd::apps::Gerenciador::new(
        comum::catalogo_do_repositorio(),
        b.dados.path(),
        b.executor.clone(),
    );
    let estado = novo.instalados().await.unwrap();
    assert!(estado.apps.contains_key("vaultwarden"));
}

#[tokio::test]
async fn segunda_operacao_no_mesmo_app_recebe_ocupado() {
    let b = comum::bancada();
    let porteira = b.executor.segurar();
    let estado = b.estado.clone();
    // Primeira instalação fica parada no `docker compose pull`.
    let primeira = tokio::spawn(async move { estado.gerenciador.instalar("vaultwarden").await });
    while b.executor.historico().is_empty() {
        tokio::task::yield_now().await;
    }
    let (status, corpo) = b.post("/apps/vaultwarden/remover").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(
        corpo["erro"]
            .as_str()
            .unwrap()
            .contains("em outra operação")
    );
    // Outro app não é afetado pela trava do vaultwarden.
    let outro = b.estado.gerenciador.instalados().await;
    assert!(outro.is_ok());

    porteira.add_permits(10);
    primeira.await.unwrap().unwrap();
}
