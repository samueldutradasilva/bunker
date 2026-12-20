//! Segredos gerados na instalação e dono das pastas de dados (T09a).

mod comum;

use axum::http::StatusCode;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};

fn compose_instalado(b: &comum::Bancada, id: &str) -> String {
    fs::read_to_string(
        b.dados
            .path()
            .join(format!("compose/{id}/docker-compose.yml")),
    )
    .unwrap()
}

#[test]
fn catalogo_real_declara_a_chave_do_escuta_sem_valor() {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalogo/escuta");
    let meta = fs::read_to_string(raiz.join("bunker.toml")).unwrap();
    assert!(meta.contains("segredos = [\"ESCUTA_CHAVE_API\"]"), "{meta}");
    let compose = fs::read_to_string(raiz.join("docker-compose.yml")).unwrap();
    assert!(
        !compose.contains("ESCUTA_CHAVE_API"),
        "a senha nunca vai para o catálogo"
    );
}

#[tokio::test]
async fn segredo_entra_no_compose_privado_e_aparece_para_o_dono() {
    let b = comum::bancada_de_teste();
    let (status, corpo) = b.post("/apps/segredo/instalar").await;
    assert_eq!(status, StatusCode::OK, "{corpo}");
    let (status, segredos) = b.get("/apps/segredo/segredos").await;
    assert_eq!(status, StatusCode::OK);
    let chave = segredos["CHAVE_DE_TESTE"].as_str().unwrap().to_string();
    assert_eq!(chave.len(), 64);
    assert!(compose_instalado(&b, "segredo").contains(&chave));
    let modo = fs::metadata(b.dados.path().join("compose/segredo/docker-compose.yml"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(
        modo, 0o600,
        "o compose com a senha não pode ser lido por outros"
    );
}

#[tokio::test]
async fn chave_sobrevive_a_remover_sem_apagar_e_some_ao_apagar_dados() {
    let b = comum::bancada_de_teste();
    b.post("/apps/segredo/instalar").await;
    let (_, antes) = b.get("/apps/segredo/segredos").await;
    b.post("/apps/segredo/remover").await;
    b.post("/apps/segredo/instalar").await;
    let (_, depois) = b.get("/apps/segredo/segredos").await;
    assert_eq!(
        antes, depois,
        "reinstalar mantém a chave que os sistemas já usam"
    );

    let (status, _) = b.post("/apps/segredo/remover?apagar_dados=true").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!b.dados.path().join("segredos/segredo.json").exists());
    b.post("/apps/segredo/instalar").await;
    let (_, nova) = b.get("/apps/segredo/segredos").await;
    assert_ne!(nova, antes, "depois de apagar os dados, é outra instalação");
}

#[tokio::test]
async fn segredos_de_app_nao_instalado_ou_fora_do_catalogo() {
    let b = comum::bancada();
    assert_eq!(b.get("/apps/escuta/segredos").await.0, StatusCode::CONFLICT);
    assert_eq!(
        b.get("/apps/nao-existe/segredos").await.0,
        StatusCode::NOT_FOUND
    );
    b.post("/apps/vaultwarden/instalar").await;
    let (status, corpo) = b.get("/apps/vaultwarden/segredos").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(corpo, serde_json::json!({}));
}

#[tokio::test]
async fn pasta_de_dados_fica_com_o_dono_do_manifesto() {
    let b = comum::bancada();
    let eu = fs::metadata(b.dados.path()).unwrap().uid();
    let (status, corpo) = b.post("/apps/escuta/instalar").await;
    let modelos = b.dados.path().join("apps/escuta/modelos");
    if eu == 0 {
        // Como root, o chown funciona: a pasta passa para o uid 999.
        assert_eq!(status, StatusCode::OK, "{corpo}");
        assert_eq!(fs::metadata(&modelos).unwrap().uid(), 999);
        // E apagar os dados funciona mesmo com arquivos do contêiner.
        fs::write(modelos.join("modelo.bin"), "x").unwrap();
        std::os::unix::fs::lchown(modelos.join("modelo.bin"), Some(999), Some(999)).unwrap();
        b.post("/apps/escuta/remover?apagar_dados=true").await;
        assert!(!b.dados.path().join("apps/escuta").exists());
    } else {
        // Sem CAP_CHOWN, a instalação falha com a explicação certa e desfaz.
        assert_eq!(status, StatusCode::CONFLICT, "{corpo}");
        assert!(
            corpo["erro"].as_str().unwrap().contains("CAP_CHOWN"),
            "{corpo}"
        );
        let (_, lista) = b.get("/apps").await;
        assert!(lista.as_array().unwrap().is_empty());
    }
}
