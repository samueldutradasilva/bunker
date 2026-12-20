//! Estado real dos apps (lido do Docker) e as ações iniciar, parar e
//! reiniciar (T05), com executor e leitor falsos.

mod comum;

use axum::http::StatusCode;
use bunkerd::apps::docker::InfoConteiner;
use bunkerd::apps::docker::SituacaoDoConteiner::*;

fn c(nome: &str, s: bunkerd::apps::docker::SituacaoDoConteiner) -> InfoConteiner {
    InfoConteiner {
        nome: nome.into(),
        situacao: s,
    }
}

#[tokio::test]
async fn app_rodando_aparece_como_rodando() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    b.docker.definir(
        "bunker-vaultwarden",
        vec![c("bunker-vaultwarden-vaultwarden-1", Rodando)],
    );
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["estado"], "rodando");
    assert!(lista[0].get("motivo").is_none());
}

#[tokio::test]
async fn app_reiniciando_em_laco_mostra_problema_com_o_ultimo_log() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    b.docker.definir(
        "bunker-vaultwarden",
        vec![c("bunker-vaultwarden-vaultwarden-1", Reiniciando)],
    );
    b.docker.definir_log(
        "bunker-vaultwarden-vaultwarden-1",
        &[
            "iniciando",
            "lendo config",
            "erro: /data sem permissão",
            "saindo",
        ],
    );
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["estado"], "com-problema");
    assert_eq!(
        lista[0]["motivo"],
        "bunker-vaultwarden-vaultwarden-1: lendo config\nerro: /data sem permissão\nsaindo"
    );
}

#[tokio::test]
async fn parar_roda_stop_e_o_app_fica_parado_mesmo_com_codigo_de_sinal() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    let (status, _) = b.post("/apps/vaultwarden/parar").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(
        b.executor
            .historico_de("docker")
            .last()
            .unwrap()
            .ends_with(" stop")
    );
    // Depois do stop, o Docker mostra saída 137 (SIGKILL): não é problema.
    b.docker.definir(
        "bunker-vaultwarden",
        vec![c(
            "bunker-vaultwarden-vaultwarden-1",
            Parado { codigo: 137 },
        )],
    );
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["estado"], "parado");
}

#[tokio::test]
async fn iniciar_depois_de_parar_volta_a_considerar_quedas_como_problema() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    b.post("/apps/vaultwarden/parar").await;
    let (status, _) = b.post("/apps/vaultwarden/iniciar").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(
        b.executor
            .historico_de("docker")
            .last()
            .unwrap()
            .ends_with(" up -d --remove-orphans")
    );
    b.docker.definir(
        "bunker-vaultwarden",
        vec![c(
            "bunker-vaultwarden-vaultwarden-1",
            Parado { codigo: 137 },
        )],
    );
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["estado"], "com-problema");
}

#[tokio::test]
async fn reiniciar_roda_restart() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    let (status, _) = b.post("/apps/vaultwarden/reiniciar").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(
        b.executor
            .historico_de("docker")
            .last()
            .unwrap()
            .ends_with(" restart")
    );
}

#[tokio::test]
async fn acoes_em_app_nao_instalado_ou_fora_do_catalogo() {
    let b = comum::bancada();
    for acao in ["iniciar", "parar", "reiniciar"] {
        let (status, corpo) = b.post(&format!("/apps/vaultwarden/{acao}")).await;
        assert_eq!(status, StatusCode::CONFLICT, "{acao}: {corpo}");
        let (status, _) = b.post(&format!("/apps/nao-existe/{acao}")).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{acao}");
    }
    assert!(b.executor.historico().is_empty());
}

#[tokio::test]
async fn falha_ao_parar_nao_marca_o_app_como_parado_pelo_dono() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    b.executor.falhar_quando(" stop");
    let (status, _) = b.post("/apps/vaultwarden/parar").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    b.docker.definir(
        "bunker-vaultwarden",
        vec![c("bunker-vaultwarden-vaultwarden-1", Parado { codigo: 1 })],
    );
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["estado"], "com-problema");
}

#[tokio::test]
async fn docker_fora_do_ar_aparece_como_desconhecido_com_o_motivo() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    b.docker.desligar();
    let (status, lista) = b.get("/apps").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(lista[0]["estado"], "desconhecido");
    assert_eq!(lista[0]["motivo"], "não consegui conectar ao Docker");
}

#[tokio::test]
async fn app_em_instalacao_aparece_em_operacao() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await;
    let porteira = b.executor.segurar();
    let estado = b.estado.clone();
    let parada = tokio::spawn(async move { estado.gerenciador.reiniciar("vaultwarden").await });
    while !b
        .executor
        .historico()
        .iter()
        .any(|l| l.ends_with(" restart"))
    {
        tokio::task::yield_now().await;
    }
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["estado"], "em-operacao");
    porteira.add_permits(10);
    parada.await.unwrap().unwrap();
}
