//! Endereço HTTPS por app (T04), com o executor falso imitando o Tailscale.

mod comum;

use axum::http::StatusCode;

const STATUS_COM_TAG: &str = r#"{"MagicDNSSuffix":"tail73b6ba.ts.net","Self":{"DNSName":"ubuntu-server.tail73b6ba.ts.net.","Tags":["tag:bunker"]}}"#;
/// Como o `tailscale status --json` real fica depois da aprovação: a
/// máquina aparece como host dos Services em `CapMap."service-host"`.
const STATUS_APROVADO: &str = r#"{"MagicDNSSuffix":"tail73b6ba.ts.net","Self":{"Tags":["tag:bunker"],"CapMap":{"service-host":[{"svc:vaultwarden":["100.103.92.6"],"svc:escuta":["100.103.92.5","fd7a:115c:a1e0::92c:5c06"]}]}}}"#;
const STATUS_SEM_TAG: &str = r#"{"MagicDNSSuffix":"tail73b6ba.ts.net","Self":{"DNSName":"ubuntu-server.tail73b6ba.ts.net."}}"#;

#[tokio::test]
async fn instalar_publica_so_a_porta_web_e_devolve_o_endereco() {
    let b = comum::bancada();
    b.executor
        .responder("tailscale status --json", STATUS_APROVADO);
    let (status, corpo) = b.post("/apps/vaultwarden/instalar").await;
    assert_eq!(status, StatusCode::OK, "{corpo}");
    assert_eq!(corpo["endereco"], "https://vaultwarden.tail73b6ba.ts.net");
    assert!(corpo.get("aviso").is_none(), "{corpo}");
    assert_eq!(
        b.executor.historico_de("tailscale")[..2],
        [
            "tailscale status --json",
            "tailscale serve --service=svc:vaultwarden --https=443 127.0.0.1:18081",
        ]
    );
    // O endereço fica gravado e aparece na listagem.
    let (_, lista) = b.get("/apps").await;
    assert_eq!(
        lista[0]["endereco"],
        "https://vaultwarden.tail73b6ba.ts.net"
    );
}

#[tokio::test]
async fn publicar_so_depois_de_subir_o_app() {
    let b = comum::bancada();
    b.executor
        .responder("tailscale status --json", STATUS_COM_TAG);
    b.post("/apps/vaultwarden/instalar").await;
    let h = b.executor.historico();
    let up = h.iter().position(|l| l.contains(" up -d")).unwrap();
    let serve = h
        .iter()
        .position(|l| l.starts_with("tailscale serve --service"))
        .unwrap();
    assert!(up < serve, "{h:?}");
}

#[tokio::test]
async fn maquina_sem_tag_instala_o_app_mas_avisa_e_nao_publica() {
    let b = comum::bancada();
    b.executor
        .responder("tailscale status --json", STATUS_SEM_TAG);
    let (status, corpo) = b.post("/apps/vaultwarden/instalar").await;
    assert_eq!(status, StatusCode::OK, "{corpo}");
    assert!(corpo.get("endereco").is_none());
    assert!(
        corpo["aviso"].as_str().unwrap().contains("tag:bunker"),
        "{corpo}"
    );
    assert!(
        !b.executor
            .historico()
            .iter()
            .any(|l| l.starts_with("tailscale serve"))
    );
}

#[tokio::test]
async fn tailscale_fora_do_ar_nao_derruba_a_instalacao() {
    let b = comum::bancada();
    // Sem resposta combinada: o status vem vazio, como um Tailscale desligado.
    let (status, corpo) = b.post("/apps/vaultwarden/instalar").await;
    assert_eq!(status, StatusCode::OK, "{corpo}");
    assert!(corpo.get("endereco").is_none());
    assert!(corpo["aviso"].is_string(), "{corpo}");
}

#[tokio::test]
async fn serve_recusado_vira_aviso_com_o_motivo() {
    let b = comum::bancada();
    b.executor
        .responder("tailscale status --json", STATUS_COM_TAG);
    b.executor.falhar_quando("--service=svc:vaultwarden");
    let (status, corpo) = b.post("/apps/vaultwarden/instalar").await;
    assert_eq!(status, StatusCode::OK, "{corpo}");
    assert_eq!(
        corpo["aviso"],
        "o tailscale recusou: erro simulado pelo teste"
    );
}

#[tokio::test]
async fn remover_retira_o_endereco_antes_de_derrubar() {
    let b = comum::bancada();
    b.executor
        .responder("tailscale status --json", STATUS_COM_TAG);
    b.post("/apps/vaultwarden/instalar").await;
    let (status, _) = b.post("/apps/vaultwarden/remover").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let h = b.executor.historico();
    let clear = h
        .iter()
        .position(|l| l == "tailscale serve clear svc:vaultwarden")
        .unwrap_or_else(|| panic!("{h:#?}"));
    let down = h
        .iter()
        .rposition(|l| l.ends_with(" down --remove-orphans"))
        .unwrap();
    assert!(clear < down, "{h:?}");
}

#[tokio::test]
async fn remover_app_sem_endereco_nao_mexe_no_tailscale() {
    let b = comum::bancada();
    b.post("/apps/vaultwarden/instalar").await; // sem Tailscale: sem endereço
    b.post("/apps/vaultwarden/remover").await;
    assert!(
        !b.executor
            .historico()
            .iter()
            .any(|l| l.contains("serve clear"))
    );
}

#[tokio::test]
async fn estado_antigo_sem_endereco_continua_legivel() {
    // Formato gravado pela T03, antes de existir o campo `endereco`.
    let b = comum::bancada();
    std::fs::write(
        b.dados.path().join("estado.json"),
        r#"{"formato":1,"apps":{"vaultwarden":{"versao":"0.1.0"}}}"#,
    )
    .unwrap();
    let (_, lista) = b.get("/apps").await;
    assert_eq!(lista[0]["id"], "vaultwarden");
    assert!(lista[0].get("endereco").is_none());
}

#[tokio::test]
async fn service_sem_aprovacao_tem_endereco_mas_avisa_aguardando() {
    let b = comum::bancada();
    // Tag presente, mas a máquina ainda não é host aprovado de nenhum Service.
    b.executor
        .responder("tailscale status --json", STATUS_COM_TAG);
    let (status, corpo) = b.post("/apps/vaultwarden/instalar").await;
    assert_eq!(status, StatusCode::OK, "{corpo}");
    assert_eq!(corpo["endereco"], "https://vaultwarden.tail73b6ba.ts.net");
    let aviso = corpo["aviso"].as_str().unwrap();
    assert!(aviso.starts_with("aguardando o Tailscale"), "{aviso}");
    assert!(aviso.contains("admin/services"), "{aviso}");
    // Conferiu a aprovação mais de uma vez antes de desistir.
    let consultas = b
        .executor
        .historico_de("tailscale")
        .iter()
        .filter(|l| l.as_str() == "tailscale status --json")
        .count();
    assert!(consultas > 2, "{consultas}");
}

#[tokio::test]
async fn aprovacao_de_outro_service_nao_conta() {
    let b = comum::bancada();
    b.executor
        .responder("tailscale status --json", STATUS_APROVADO);
    // svc:home-assistant não está no service-host do STATUS_APROVADO.
    let (_, corpo) = b
        .post("/apps/home-assistant/instalar?permitir=rede-do-host")
        .await;
    assert!(
        corpo["aviso"]
            .as_str()
            .unwrap_or("")
            .starts_with("aguardando o Tailscale"),
        "{corpo}"
    );
}

#[tokio::test]
async fn aviso_some_quando_a_aprovacao_chega_depois() {
    let b = comum::bancada();
    b.executor
        .responder("tailscale status --json", STATUS_COM_TAG);
    let (_, corpo) = b.post("/apps/vaultwarden/instalar").await;
    assert!(
        corpo["aviso"]
            .as_str()
            .unwrap()
            .starts_with("aguardando o Tailscale"),
        "{corpo}"
    );

    // Ainda sem aprovação: o aviso continua.
    let (_, lista) = b.get("/apps").await;
    assert!(lista[0]["aviso"].is_string(), "{lista}");

    // A aprovação chega: a próxima listagem já não mostra o aviso, e o
    // estado gravado também muda.
    b.executor
        .responder("tailscale status --json", STATUS_APROVADO);
    let (_, lista) = b.get("/apps").await;
    assert!(lista[0].get("aviso").is_none(), "{lista}");
    assert_eq!(
        lista[0]["endereco"],
        "https://vaultwarden.tail73b6ba.ts.net"
    );
    let estado = std::fs::read_to_string(b.dados.path().join("estado.json")).unwrap();
    assert!(!estado.contains("aguardando"), "{estado}");
}

#[tokio::test]
async fn aviso_de_app_sem_endereco_nao_e_apagado_pela_aprovacao_de_outro() {
    let b = comum::bancada();
    // Tailscale fora do ar na instalação: sem endereço, com aviso.
    b.post("/apps/vaultwarden/instalar").await;
    b.executor
        .responder("tailscale status --json", STATUS_APROVADO);
    let (_, lista) = b.get("/apps").await;
    assert!(
        lista[0]["aviso"].is_string(),
        "sem endereço, o aviso fica: {lista}"
    );
}
