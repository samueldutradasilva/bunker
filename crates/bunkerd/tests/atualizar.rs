//! Atualizar apps (T07): aviso de versão nova, atualização e volta à
//! versão anterior quando falha.

mod comum;

use axum::http::StatusCode;
use std::fs;

const COMPOSE_ANTIGO: &str = "services:\n  vaultwarden:\n    image: vaultwarden/server:1.36.0\n    ports:\n    - 127.0.0.1:18081:80\n    volumes:\n    - ./data:/data\n";

/// Vaultwarden instalado na versão 1.36.0; o catálogo tem a 1.37.5.
async fn com_versao_antiga() -> comum::Bancada {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    let estado = b.dados.path().join("estado.json");
    let texto = fs::read_to_string(&estado)
        .unwrap()
        .replace("1.37.5", "1.36.0");
    fs::write(&estado, texto).unwrap();
    fs::write(
        b.dados
            .path()
            .join("compose/vaultwarden/docker-compose.yml"),
        COMPOSE_ANTIGO,
    )
    .unwrap();
    b
}

fn compose_instalado(b: &comum::Bancada) -> String {
    fs::read_to_string(
        b.dados
            .path()
            .join("compose/vaultwarden/docker-compose.yml"),
    )
    .unwrap()
}

#[tokio::test]
async fn listagem_avisa_a_versao_nova_do_catalogo() {
    let b = com_versao_antiga().await;
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["versao"], "1.36.0");
    assert_eq!(lista[0]["versao_disponivel"], "1.37.5");
}

#[tokio::test]
async fn sem_versao_nova_nao_ha_aviso() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    let (_, lista) = b.get("/apps").await;
    assert!(lista[0].get("versao_disponivel").is_none(), "{lista}");
}

#[tokio::test]
async fn atualizar_troca_o_compose_baixa_sobe_e_grava_a_versao() {
    let b = com_versao_antiga().await;
    let antes = b.executor.historico_de("docker").len();
    let (status, corpo) = b.post("/apps/vaultwarden/atualizar").await;
    assert_eq!(status, StatusCode::OK, "{corpo}");
    assert_eq!(corpo["versao"], "1.37.5");
    assert!(corpo.get("versao_disponivel").is_none());
    assert!(compose_instalado(&b).contains("vaultwarden/server:1.37.5"));
    let novos: Vec<String> = b.executor.historico_de("docker")[antes..].to_vec();
    assert!(novos[0].ends_with(" pull"), "{novos:?}");
    assert!(novos[1].ends_with(" up -d --remove-orphans"), "{novos:?}");
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["versao"], "1.37.5");
}

#[tokio::test]
async fn falha_ao_baixar_volta_o_compose_antigo_e_sobe_de_novo() {
    let b = com_versao_antiga().await;
    b.executor.falhar_quando(" pull");
    let (status, corpo) = b.post("/apps/vaultwarden/atualizar").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    let erro = corpo["erro"].as_str().unwrap();
    assert!(
        erro.starts_with("a atualização falhou e o app continua na versão 1.36.0:"),
        "{erro}"
    );
    assert_eq!(compose_instalado(&b), COMPOSE_ANTIGO);
    assert!(
        b.executor
            .historico_de("docker")
            .last()
            .unwrap()
            .ends_with(" up -d --remove-orphans")
    );
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["versao"], "1.36.0");
    assert_eq!(lista[0]["versao_disponivel"], "1.37.5");
}

#[tokio::test]
async fn falha_ao_subir_tambem_volta_a_versao_anterior() {
    let b = com_versao_antiga().await;
    // Falha só no primeiro "up" (o da versão nova); a volta sobe normal.
    b.executor.falhar_uma_vez(" up -d");
    let antes = b.executor.historico_de("docker").len();
    let (status, corpo) = b.post("/apps/vaultwarden/atualizar").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(
        corpo["erro"]
            .as_str()
            .unwrap()
            .contains("continua na versão 1.36.0"),
        "{corpo}"
    );
    let ups = b.executor.historico_de("docker")[antes..]
        .iter()
        .filter(|l| l.ends_with(" up -d --remove-orphans"))
        .count();
    assert_eq!(ups, 2, "um up da versão nova e um da volta");
    assert_eq!(compose_instalado(&b), COMPOSE_ANTIGO);
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["versao"], "1.36.0");
}

#[tokio::test]
async fn atualizar_o_que_ja_esta_na_versao_do_catalogo_da_conflito() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    let (status, corpo) = b.post("/apps/vaultwarden/atualizar").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        corpo["erro"],
        "o app \"vaultwarden\" já está na versão 1.37.5, a mesma do catálogo"
    );
}

#[tokio::test]
async fn atualizar_app_nao_instalado_ou_fora_do_catalogo() {
    let b = comum::bancada();
    assert_eq!(
        b.post("/apps/vaultwarden/atualizar").await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        b.post("/apps/nao-existe/atualizar").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn atualizar_limpa_a_marca_de_parado_pelo_dono() {
    let b = com_versao_antiga().await;
    b.post("/apps/vaultwarden/parar").await;
    b.post("/apps/vaultwarden/atualizar").await;
    let estado = fs::read_to_string(b.dados.path().join("estado.json")).unwrap();
    assert!(!estado.contains("\"parado\""), "{estado}");
}

#[tokio::test]
async fn quando_a_volta_tambem_falha_o_erro_nao_promete_que_o_app_esta_rodando() {
    let b = com_versao_antiga().await;
    b.executor.falhar_quando(" up -d");
    let (status, corpo) = b.post("/apps/vaultwarden/atualizar").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    let erro = corpo["erro"].as_str().unwrap();
    assert!(!erro.contains("continua na versão"), "{erro}");
    assert!(erro.contains("o app pode estar parado"), "{erro}");
    // O compose antigo volta mesmo assim, e o estado não finge a versão nova.
    assert_eq!(compose_instalado(&b), COMPOSE_ANTIGO);
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["versao"], "1.36.0");
}
