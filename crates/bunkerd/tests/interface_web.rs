//! A porta da interface: login, sessões e o que fica de fora dela.

mod comum;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use bunkerd::web::acesso::{Acesso, arquivo_de_acesso, definir_senha};
use bunkerd::web::{Arquivos, COOKIE, rotas_web};
use http_body_util::BodyExt;
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;

const SENHA: &str = "senha sintética de teste";

struct Web {
    bancada: comum::Bancada,
    acesso: Arc<Acesso>,
    rotas: axum::Router,
}

struct Resposta {
    status: StatusCode,
    cabecalhos: axum::http::HeaderMap,
    corpo: String,
}

fn web() -> Web {
    web_com(comum::bancada_de_teste())
}

fn web_com(bancada: comum::Bancada) -> Web {
    let pasta = tempfile::tempdir().unwrap();
    for nome in Arquivos::nomes() {
        std::fs::write(pasta.path().join(nome), nome).unwrap();
    }
    definir_senha(&arquivo_de_acesso(bancada.dados.path()), SENHA).unwrap();
    let acesso = Arc::new(Acesso::new(bancada.dados.path()));
    let rotas = rotas_web(
        bancada.estado.clone(),
        acesso.clone(),
        Arquivos::carregar(pasta.path()).unwrap(),
        bancada.dados.path(),
    );
    Web {
        bancada,
        acesso,
        rotas,
    }
}

impl Web {
    async fn pedir(
        &self,
        metodo: Method,
        caminho: &str,
        cookie: Option<&str>,
        corpo: &str,
    ) -> Resposta {
        self.pedir_de(
            metodo,
            caminho,
            cookie,
            corpo,
            Some("https://bunker.exemplo.ts.net"),
        )
        .await
    }

    async fn pedir_de(
        &self,
        metodo: Method,
        caminho: &str,
        cookie: Option<&str>,
        corpo: &str,
        origem: Option<&str>,
    ) -> Resposta {
        let mut p = Request::builder()
            .method(metodo)
            .uri(caminho)
            .header("host", "bunker.exemplo.ts.net");
        if let Some(o) = origem {
            p = p.header("origin", o);
        }
        if let Some(c) = cookie {
            p = p.header("cookie", format!("outro=1; {COOKIE}={c}"));
        }
        if !corpo.is_empty() {
            p = p.header("content-type", "application/json");
        }
        let r = self
            .rotas
            .clone()
            .oneshot(p.body(Body::from(corpo.to_string())).unwrap())
            .await
            .unwrap();
        let (partes, corpo) = r.into_parts();
        let corpo = corpo.collect().await.unwrap().to_bytes();
        Resposta {
            status: partes.status,
            cabecalhos: partes.headers,
            corpo: String::from_utf8_lossy(&corpo).into(),
        }
    }

    async fn tentar(&self, senha: &str) -> Resposta {
        self.pedir(
            Method::POST,
            "/api/entrar",
            None,
            &serde_json::json!({ "senha": senha }).to_string(),
        )
        .await
    }

    async fn entrar(&self) -> String {
        let r = self.tentar(SENHA).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.corpo);
        let c = r.cabecalhos["set-cookie"].to_str().unwrap().to_string();
        for parte in ["; Secure", "; HttpOnly", "; SameSite=Strict", "; Path=/;"] {
            assert!(c.contains(parte), "{c}");
        }
        assert!(!c.contains("Domain"));
        c.split(';')
            .next()
            .unwrap()
            .split_once('=')
            .unwrap()
            .1
            .to_string()
    }

    async fn apps(&self, cookie: Option<&str>) -> StatusCode {
        self.pedir(Method::GET, "/api/apps", cookie, "")
            .await
            .status
    }
}

#[tokio::test]
async fn sem_sessao_nada_da_api_responde() {
    let w = web();
    w.bancada.post("/apps/whoami/instalar").await;
    let antes = w.bancada.executor.historico().len();
    for (metodo, caminho) in [
        (Method::GET, "/api/apps"),
        (Method::GET, "/api/versao"),
        (Method::POST, "/api/apps/whoami/parar"),
        (Method::POST, "/api/apps/whoami/iniciar"),
        (Method::POST, "/api/apps/whoami/reiniciar"),
        (Method::POST, "/api/sair"),
        (Method::GET, "/api/catalogo"),
        (Method::GET, "/api/apps/whoami/logs"),
        (Method::GET, "/api/operacoes"),
        (Method::POST, "/api/operacoes/whoami/dispensar"),
        (Method::POST, "/api/apps/segredo/instalar"),
        (Method::POST, "/api/apps/whoami/atualizar"),
        (Method::POST, "/api/apps/whoami/remover"),
        (Method::GET, "/api/recursos"),
        (Method::GET, "/api/maquinas"),
        (Method::GET, "/api/sistemas"),
        (Method::POST, "/api/sistemas/debian/baixar"),
        (Method::GET, "/api/virtuais"),
        (Method::POST, "/api/virtuais"),
        (Method::POST, "/api/virtuais/casa/ligar"),
        (Method::POST, "/api/virtuais/casa/remover"),
        (Method::POST, "/api/sobras/casa/apagar"),
        (Method::POST, "/api/sistemas/debian/apagar"),
        (Method::GET, "/api/painel"),
        (Method::PUT, "/api/painel"),
        (Method::POST, "/api/painel/desfazer"),
        (Method::POST, "/api/painel/padrao"),
        (Method::GET, "/api/nao-existe"),
    ] {
        for cookie in [None, Some(""), Some("inventado")] {
            let r = w.pedir(metodo.clone(), caminho, cookie, "").await;
            assert_eq!(
                r.status,
                StatusCode::UNAUTHORIZED,
                "{metodo} {caminho} {cookie:?}"
            );
            assert_eq!(r.corpo, r#"{"erro":"entre de novo"}"#);
        }
    }
    assert_eq!(
        w.bancada.executor.historico().len(),
        antes,
        "nenhum comando rodou"
    );
    // Controle: com sessão, a mesma ação roda.
    let c = w.entrar().await;
    assert_eq!(w.apps(Some(&c)).await, StatusCode::OK);
    let r = w
        .pedir(Method::POST, "/api/apps/whoami/parar", Some(&c), "")
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.corpo);
    assert!(w.bancada.executor.historico().len() > antes);
}

#[tokio::test]
async fn segredos_nao_existem_nem_para_quem_entrou() {
    let w = web();
    w.bancada.post("/apps/segredo/instalar").await;
    assert_eq!(
        w.bancada.get("/apps/segredo/segredos").await.0,
        StatusCode::OK,
        "controle: a API local tem"
    );
    let c = w.entrar().await;
    for (metodo, caminho) in [
        (Method::GET, "/api/apps/segredo/segredos"),
        (Method::POST, "/apps/segredo/remover?apagar_dados=true"),
        (Method::POST, "/apps/whoami/instalar"),
        (Method::GET, "/apps"),
        (Method::GET, "/apps/segredo/logs"),
        (Method::GET, "/apps/segredo/segredos"),
        (Method::GET, "/../acesso.json"),
        (Method::GET, "/acesso.json"),
    ] {
        let r = w.pedir(metodo.clone(), caminho, Some(&c), "").await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{metodo} {caminho}");
    }
}

#[tokio::test]
async fn pedido_de_outra_pagina_e_recusado_mesmo_com_sessao() {
    let w = web();
    w.bancada.post("/apps/whoami/instalar").await;
    let c = w.entrar().await;
    let antes = w.bancada.executor.historico().len();
    for origem in [
        None,
        Some("null"),
        Some("https://vaultwarden.exemplo.ts.net"),
        Some("https://bunker.exemplo.ts.net.mau.test"),
        Some("https://bunker.exemplo.ts.net:8443"),
    ] {
        for caminho in ["/api/apps/whoami/parar", "/api/entrar", "/api/sair"] {
            let r = w
                .pedir_de(Method::POST, caminho, Some(&c), "", origem)
                .await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{origem:?} {caminho}");
        }
    }
    assert_eq!(w.bancada.executor.historico().len(), antes);
    assert_eq!(
        w.apps(Some(&c)).await,
        StatusCode::OK,
        "controle: a sessão segue valendo"
    );
}

#[tokio::test]
async fn sair_vencer_e_trocar_a_senha_encerram_a_sessao() {
    let w = web();
    let (a, b) = (w.entrar().await, w.entrar().await);
    let r = w.pedir(Method::POST, "/api/sair", Some(&a), "").await;
    assert!(
        r.cabecalhos["set-cookie"]
            .to_str()
            .unwrap()
            .contains("Max-Age=0")
    );
    assert_eq!(w.apps(Some(&a)).await, StatusCode::UNAUTHORIZED);
    assert_eq!(
        w.apps(Some(&b)).await,
        StatusCode::OK,
        "sair de um aparelho não sai do outro"
    );

    definir_senha(
        &arquivo_de_acesso(w.bancada.dados.path()),
        "outra senha sintética",
    )
    .unwrap();
    assert_eq!(w.apps(Some(&b)).await, StatusCode::UNAUTHORIZED);
    assert_eq!(w.tentar(SENHA).await.status, StatusCode::UNAUTHORIZED);

    definir_senha(&arquivo_de_acesso(w.bancada.dados.path()), SENHA).unwrap();
    let c = w.entrar().await;
    w.acesso.adiantar(Duration::from_secs(23 * 3600));
    assert_eq!(w.apps(Some(&c)).await, StatusCode::OK);
    w.acesso.adiantar(Duration::from_secs(3601));
    assert_eq!(w.apps(Some(&c)).await, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn cinco_erros_juntos_pausam_ate_a_senha_certa() {
    let w = web();
    let rs = futures_util::future::join_all((0..12).map(|i| w.tentar_n(i))).await;
    let com = |s: StatusCode| rs.iter().filter(|r| **r == s).count();
    assert_eq!(com(StatusCode::UNAUTHORIZED), 5, "{rs:?}");
    assert_eq!(com(StatusCode::TOO_MANY_REQUESTS), 7, "{rs:?}");
    assert_eq!(w.tentar(SENHA).await.status, StatusCode::TOO_MANY_REQUESTS);
    w.acesso.adiantar(Duration::from_secs(61));
    assert_eq!(w.tentar(SENHA).await.status, StatusCode::NO_CONTENT);
}

impl Web {
    async fn tentar_n(&self, n: usize) -> StatusCode {
        self.tentar(&format!("senha errada {n}")).await.status
    }
}

#[tokio::test]
async fn sem_senha_definida_ou_com_arquivo_estragado_ninguem_entra() {
    let w = web();
    let c = w.entrar().await;
    let arquivo = arquivo_de_acesso(w.bancada.dados.path());
    for estrago in ["", "{", r#"{"formato":1,"senha":""}"#] {
        std::fs::write(&arquivo, estrago).unwrap();
        assert_eq!(w.apps(Some(&c)).await, StatusCode::UNAUTHORIZED);
        assert_ne!(w.tentar("").await.status, StatusCode::NO_CONTENT);
    }
    std::fs::remove_file(&arquivo).unwrap();
    let r = w.tentar(SENHA).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert!(r.corpo.contains("bunkerd senha"));
}

#[test]
fn senha_curta_e_recusada_e_o_arquivo_so_o_dono_le() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let arquivo = arquivo_de_acesso(d.path());
    assert!(definir_senha(&arquivo, "curta").is_err());
    assert!(definir_senha(&arquivo, &"x".repeat(201)).is_err());
    assert!(!arquivo.exists());
    std::fs::write(arquivo.with_extension("tmp"), "resto antigo").unwrap();
    definir_senha(&arquivo, SENHA).unwrap();
    assert_eq!(
        std::fs::metadata(&arquivo).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let texto = std::fs::read_to_string(&arquivo).unwrap();
    assert!(texto.contains("argon2id") && !texto.contains(SENHA));
}

#[tokio::test]
async fn arquivos_da_pagina_com_tipo_certo_e_cabecalhos_de_seguranca() {
    let w = web();
    for (caminho, nome, tipo) in [
        ("/", "index.html", "text/html"),
        ("/estilo.css", "estilo.css", "text/css"),
        ("/inicio.js", "inicio.js", "text/javascript"),
        ("/interface.js", "interface.js", "text/javascript"),
        (
            "/interface_bg.wasm",
            "interface_bg.wasm",
            "application/wasm",
        ),
    ] {
        let r = w.pedir(Method::GET, caminho, None, "").await;
        assert_eq!((r.status, r.corpo.as_str()), (StatusCode::OK, nome));
        assert!(
            r.cabecalhos["content-type"]
                .to_str()
                .unwrap()
                .starts_with(tipo)
        );
    }
    // Só a foto de fundo, que não tem nada do dono, fica guardada no aparelho.
    let foto = w.pedir(Method::GET, "/fundo-mar.webp", None, "").await;
    assert_eq!(foto.cabecalhos["cache-control"], "private, max-age=86400");
    let falsa = w.pedir(Method::GET, "/nada.webp", None, "").await;
    assert_eq!(falsa.cabecalhos["cache-control"], "no-store");
    for caminho in ["/", "/api/apps", "/nada"] {
        let r = w.pedir(Method::GET, caminho, None, "").await;
        let csp = r.cabecalhos["content-security-policy"].to_str().unwrap();
        assert!(
            csp.contains("default-src 'none'")
                && !csp.contains("unsafe-inline")
                && !csp.contains("'unsafe-eval'")
        );
        assert_eq!(r.cabecalhos["cache-control"], "no-store");
        assert_eq!(r.cabecalhos["x-frame-options"], "DENY");
    }
}

#[tokio::test]
async fn painel_guarda_desfaz_e_volta_ao_padrao() {
    let w = web();
    let c = w.entrar().await;
    let pedir = async |m: Method, caminho: &str, corpo: &str| {
        let r = w.pedir(m, caminho, Some(&c), corpo).await;
        assert_eq!(r.status, StatusCode::OK, "{caminho}: {}", r.corpo);
        r.corpo
    };
    let padrao = pedir(Method::GET, "/api/painel", "").await;
    let novo = r#"{"blocos":[{"tipo":"disco","largo":true}]}"#;
    // Repetir o pedido não gasta o desfazer.
    for _ in 0..2 {
        assert_eq!(pedir(Method::PUT, "/api/painel", novo).await, novo);
    }
    assert_eq!(pedir(Method::GET, "/api/painel", "").await, novo);
    let desfeito = pedir(Method::POST, "/api/painel/desfazer", "").await;
    assert_eq!(desfeito, padrao);
    let com_fundo = r#"{"blocos":[],"fundo":"mar"}"#;
    assert_eq!(
        pedir(Method::PUT, "/api/painel", com_fundo).await,
        com_fundo
    );
    assert_eq!(pedir(Method::POST, "/api/painel/padrao", "").await, padrao);
    // Arquivo estragado, ou de uma versão com outros blocos, cai no padrão.
    pedir(Method::PUT, "/api/painel", novo).await;
    let arquivo = w.bancada.dados.path().join("painel.json");
    let texto = std::fs::read_to_string(&arquivo).unwrap();
    for ruim in ["{".to_string(), texto.replace("disco", "bloco-do-futuro")] {
        std::fs::write(&arquivo, ruim).unwrap();
        assert_eq!(pedir(Method::GET, "/api/painel", "").await, padrao);
    }
}

#[tokio::test]
async fn painel_fora_do_catalogo_e_recusado_sem_mudar_nada() {
    let w = web();
    let c = w.entrar().await;
    for ruim in [
        "",
        "[]",
        r#"{}"#,
        r#"{"blocos":[{"tipo":"<script>","largo":true}]}"#,
        r#"{"blocos":[{"tipo":"disco","largo":true},{"tipo":"disco","largo":false}]}"#,
        r#"{"blocos":[{"tipo":"disco","largo":true,"html":"x"}]}"#,
        r#"{"blocos":[],"css":"x"}"#,
        r#"{"blocos":[{"tipo":"disco","largo":"sim"}]}"#,
    ] {
        let r = w.pedir(Method::PUT, "/api/painel", Some(&c), ruim).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{ruim}");
        assert_eq!(r.corpo, r#"{"erro":"painel inválido"}"#);
    }
    let grande = " ".repeat(5000);
    let r = w.pedir(Method::PUT, "/api/painel", Some(&c), &grande).await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(!w.bancada.dados.path().join("painel.json").exists());
}

impl Web {
    async fn postar(&self, c: &str, caminho: &str) -> Resposta {
        self.pedir(Method::POST, caminho, Some(c), "").await
    }

    async fn ler(&self, c: &str, caminho: &str) -> serde_json::Value {
        let r = self.pedir(Method::GET, caminho, Some(c), "").await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.corpo);
        serde_json::from_str(&r.corpo).unwrap()
    }

    /// Espera as operações em andamento acabarem e devolve as que falharam.
    async fn fim_das_operacoes(&self, c: &str) -> serde_json::Value {
        for _ in 0..500 {
            let lista = self.ler(c, "/api/operacoes").await;
            if lista
                .as_array()
                .unwrap()
                .iter()
                .all(|o| !o["erro"].is_null())
            {
                return lista;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("a operação não acabou");
    }

    /// Finge que o app foi instalado numa versão antiga, com `permissoes`
    /// confirmadas (`None`: o estado é de antes de o campo existir).
    fn envelhecer(&self, id: &str, permissoes: Option<&[&str]>) {
        let arquivo = self.bancada.dados.path().join("estado.json");
        let mut e: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&arquivo).unwrap()).unwrap();
        e["apps"][id]["versao"] = "0.0.1".into();
        match permissoes {
            Some(p) => e["apps"][id]["permissoes"] = p.into(),
            None => {
                e["apps"][id].as_object_mut().unwrap().remove("permissoes");
            }
        }
        std::fs::write(&arquivo, e.to_string()).unwrap();
    }
}

#[tokio::test]
async fn instalar_responde_logo_e_segue_sem_depender_da_conexao() {
    let w = web();
    let c = w.entrar().await;
    let porteira = w.bancada.executor.segurar();
    // A resposta volta com o Docker ainda parado no primeiro comando.
    let r = w.postar(&c, "/api/apps/whoami/instalar").await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.corpo);
    assert_eq!(
        w.ler(&c, "/api/operacoes").await,
        serde_json::json!([{"app": "whoami", "tipo": "instalar", "erro": null}])
    );
    // Segundo toque no botão, ou aviso dispensado cedo: a operação fica.
    let r = w.postar(&c, "/api/apps/whoami/instalar").await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    w.postar(&c, "/api/operacoes/whoami/dispensar").await;
    assert_eq!(
        w.ler(&c, "/api/operacoes").await.as_array().unwrap().len(),
        1
    );
    porteira.add_permits(100);
    assert_eq!(w.fim_das_operacoes(&c).await, serde_json::json!([]));
    assert_eq!(w.ler(&c, "/api/apps").await[0]["id"], "whoami");
    let r = w.postar(&c, "/api/apps/whoami/instalar").await;
    assert_eq!(r.status, StatusCode::CONFLICT, "já está instalado");
}

#[tokio::test]
async fn instalacao_que_falha_deixa_o_motivo_ate_dispensar_ou_tentar_de_novo() {
    let w = web();
    let c = w.entrar().await;
    for sair in ["dispensar", "tentar"] {
        w.bancada.executor.falhar_uma_vez(" pull");
        let r = w.postar(&c, "/api/apps/whoami/instalar").await;
        assert_eq!(r.status, StatusCode::ACCEPTED);
        let falhas = w.fim_das_operacoes(&c).await;
        let erro = falhas[0]["erro"].as_str().unwrap();
        assert!(erro.contains("baixar as imagens"), "{erro}");
        assert_eq!(w.ler(&c, "/api/apps").await, serde_json::json!([]));
        if sair == "dispensar" {
            w.postar(&c, "/api/operacoes/whoami/dispensar").await;
        } else {
            w.postar(&c, "/api/apps/whoami/instalar").await;
        }
        assert_eq!(w.fim_das_operacoes(&c).await, serde_json::json!([]));
    }
    assert_eq!(w.ler(&c, "/api/apps").await[0]["id"], "whoami");
}

#[tokio::test]
async fn permissao_especial_so_com_confirmacao_e_fora_do_catalogo_nunca() {
    let w = web_com(comum::bancada());
    let c = w.entrar().await;
    let catalogo = w.ler(&c, "/api/catalogo").await;
    let ha = catalogo.as_array().unwrap().iter();
    let ha = ha.clone().find(|a| a["id"] == "home-assistant").unwrap();
    assert_eq!(ha["permissoes"], serde_json::json!(["rede-do-host"]));
    for (caminho, status) in [
        ("home-assistant/instalar", StatusCode::FORBIDDEN),
        (
            "home-assistant/instalar?permitir=tudo",
            StatusCode::FORBIDDEN,
        ),
        ("nao-existe/instalar", StatusCode::NOT_FOUND),
        ("..%2F..%2Fetc/instalar", StatusCode::NOT_FOUND),
        ("vaultwarden/atualizar", StatusCode::CONFLICT),
    ] {
        let r = w.postar(&c, &format!("/api/apps/{caminho}")).await;
        assert_eq!(r.status, status, "{caminho}: {}", r.corpo);
    }
    assert_eq!(w.ler(&c, "/api/operacoes").await, serde_json::json!([]));
    assert!(w.bancada.executor.historico_de("docker").is_empty());
    // Controle: com a confirmação, instala.
    w.postar(
        &c,
        "/api/apps/home-assistant/instalar?permitir=rede-do-host",
    )
    .await;
    assert_eq!(w.fim_das_operacoes(&c).await, serde_json::json!([]));
    assert_eq!(w.ler(&c, "/api/apps").await[0]["id"], "home-assistant");
}

#[tokio::test]
async fn atualizar_pergunta_so_o_que_o_dono_ainda_nao_permitiu() {
    let w = web_com(comum::bancada());
    let c = w.entrar().await;
    let instalar = "/apps/home-assistant/instalar?permitir=rede-do-host";
    assert_eq!(w.bancada.post(instalar).await.0, StatusCode::OK);
    let atualizar = "/api/apps/home-assistant/atualizar";

    for antigas in [None, Some(&[][..]), Some(&["permissao-do-futuro"][..])] {
        w.envelhecer("home-assistant", antigas);
        let antes = w.bancada.executor.historico_de("docker").len();
        let app = &w.ler(&c, "/api/apps").await[0];
        assert_eq!(
            app["permissoes_novas"],
            serde_json::json!(["rede-do-host"]),
            "{antigas:?}"
        );
        assert_eq!(w.postar(&c, atualizar).await.status, StatusCode::FORBIDDEN);
        // A mesma regra na API do comando, com o comando certo no texto.
        let (status, corpo) = w.bancada.post("/apps/home-assistant/atualizar").await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let erro = corpo["erro"].as_str().unwrap();
        assert!(
            erro.ends_with("bunker apps atualizar home-assistant --permitir rede-do-host"),
            "{erro}"
        );
        assert_eq!(
            w.bancada.executor.historico_de("docker").len(),
            antes,
            "nada rodou"
        );
    }
    // Confirmada uma vez, fica guardada: a próxima não pergunta.
    let r = w
        .postar(&c, &format!("{atualizar}?permitir=rede-do-host"))
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.corpo);
    assert_eq!(w.fim_das_operacoes(&c).await, serde_json::json!([]));
    let texto = std::fs::read_to_string(w.bancada.dados.path().join("estado.json")).unwrap();
    assert!(texto.contains("rede-do-host"), "{texto}");
    w.envelhecer("home-assistant", Some(&["rede-do-host"]));
    let app = &w.ler(&c, "/api/apps").await[0];
    assert!(app.get("permissoes_novas").is_none(), "{app}");
    assert_eq!(w.postar(&c, atualizar).await.status, StatusCode::ACCEPTED);
    assert_eq!(w.fim_das_operacoes(&c).await, serde_json::json!([]));
    assert_ne!(w.ler(&c, "/api/apps").await[0]["versao"], "0.0.1");
}

#[tokio::test]
async fn log_do_app_vem_como_texto_curto_e_nunca_fica_aberto() {
    use bunkerd::apps::docker::{InfoConteiner, SituacaoDoConteiner};
    let w = web();
    let c = w.entrar().await;
    assert_eq!(
        w.pedir(Method::GET, "/api/apps/whoami/logs", Some(&c), "")
            .await
            .status,
        StatusCode::CONFLICT,
        "não instalado"
    );
    assert_eq!(
        w.pedir(Method::GET, "/api/apps/nao-existe/logs", Some(&c), "")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    w.bancada.post("/apps/whoami/instalar").await;
    let conteiner = InfoConteiner {
        nome: "w-1".into(),
        situacao: SituacaoDoConteiner::Rodando,
    };
    w.bancada.docker.definir("bunker-whoami", vec![conteiner]);
    let todas: Vec<String> = (0..500).map(|n| format!("linha {n}")).collect();
    let todas: Vec<&str> = todas.iter().map(String::as_str).collect();
    w.bancada.docker.definir_log("w-1", &todas);
    // Quem pede para seguir, ou pede linhas demais, recebe o mesmo: um fim.
    for q in ["", "?seguir=true", "?linhas=100000"] {
        let pedido = async {
            w.ler(&c, &format!("/api/apps/whoami/logs{q}")).await["linhas"]
                .as_array()
                .unwrap()
                .clone()
        };
        let linhas = tokio::time::timeout(Duration::from_secs(5), pedido)
            .await
            .expect("a resposta não acabou");
        assert_eq!(linhas.len(), 200, "{q}");
        assert_eq!(linhas[199], "linha 499");
    }
}

#[tokio::test]
async fn remover_mantem_os_dados_e_so_apaga_com_o_nome_do_app() {
    let w = web_com(comum::bancada());
    let c = w.entrar().await;
    let banco = w
        .bancada
        .dados
        .path()
        .join("apps/vaultwarden/data/db.sqlite3");
    let instalar = async || {
        let r = w.bancada.post("/apps/vaultwarden/instalar").await;
        assert_eq!(r.0, StatusCode::OK);
    };
    let remover = async |consulta: &str, corpo: &str| {
        let caminho = format!("/api/apps/vaultwarden/remover{consulta}");
        w.pedir(Method::POST, &caminho, Some(&c), corpo)
            .await
            .status
    };
    instalar().await;
    std::fs::write(&banco, "senhas sintéticas").unwrap();

    let antes = w.bancada.executor.historico().len();
    for ruim in [
        "",
        "null",
        r#"{"apagar_dados_de":""}"#,
        r#"{"apagar_dados_de":"escuta"}"#,
        r#"{"apagar_dados_de":"VAULTWARDEN"}"#,
        r#"{"apagar_dados_de":true}"#,
        r#"{"apagar_dados":true}"#,
    ] {
        assert_eq!(remover("", ruim).await, StatusCode::BAD_REQUEST, "{ruim}");
    }
    assert_eq!(w.bancada.executor.historico().len(), antes, "nada rodou");
    assert_eq!(w.ler(&c, "/api/apps").await[0]["id"], "vaultwarden");

    // O jeito da API local de pedir para apagar não vale aqui.
    assert_eq!(
        remover("?apagar_dados=true", "{}").await,
        StatusCode::ACCEPTED
    );
    assert_eq!(w.fim_das_operacoes(&c).await, serde_json::json!([]));
    assert_eq!(w.ler(&c, "/api/apps").await, serde_json::json!([]));
    assert!(banco.is_file(), "os dados ficam");
    assert_eq!(
        remover("", "{}").await,
        StatusCode::CONFLICT,
        "já não está instalado"
    );

    // Instalar de novo encontra os mesmos dados; com o nome certo, somem.
    instalar().await;
    assert!(banco.is_file());
    let certo = r#"{"apagar_dados_de":"vaultwarden"}"#;
    assert_eq!(remover("", certo).await, StatusCode::ACCEPTED);
    assert_eq!(w.fim_das_operacoes(&c).await, serde_json::json!([]));
    assert!(!w.bancada.dados.path().join("apps/vaultwarden").exists());
}

#[tokio::test]
async fn remocao_que_falha_mantem_o_app_e_mostra_o_motivo() {
    let w = web_com(comum::bancada());
    let c = w.entrar().await;
    w.bancada.post("/apps/vaultwarden/instalar").await;
    w.bancada.executor.falhar_uma_vez(" down");
    let caminho = "/api/apps/vaultwarden/remover";
    let certo = r#"{"apagar_dados_de":"vaultwarden"}"#;
    w.pedir(Method::POST, caminho, Some(&c), certo).await;
    let falhas = w.fim_das_operacoes(&c).await;
    assert_eq!(falhas[0]["tipo"], "remover");
    assert!(falhas[0]["erro"].as_str().unwrap().contains("remover"));
    assert_eq!(w.ler(&c, "/api/apps").await[0]["id"], "vaultwarden");
    assert!(
        w.bancada
            .dados
            .path()
            .join("apps/vaultwarden/data")
            .is_dir()
    );
}

#[tokio::test]
async fn sistemas_so_aceitam_o_que_esta_na_lista_e_da_propria_pagina() {
    let w = web();
    let c = w.entrar().await;
    let lista = w.ler(&c, "/api/sistemas").await;
    assert_eq!(lista[0]["id"], "ubuntu-pronto");
    assert_eq!(lista[0]["situacao"], "por-baixar");
    for (id, status) in [
        ("outro", StatusCode::NOT_FOUND),
        ("..%2Fapps", StatusCode::NOT_FOUND),
        ("https%3A%2F%2Fexemplo.org%2Fa.iso", StatusCode::NOT_FOUND),
        ("debian", StatusCode::NO_CONTENT),
    ] {
        let r = w
            .pedir(
                Method::POST,
                &format!("/api/sistemas/{id}/apagar"),
                Some(&c),
                "",
            )
            .await;
        assert_eq!(r.status, status, "{id}: {}", r.corpo);
    }
    let de_fora = w
        .pedir_de(
            Method::POST,
            "/api/sistemas/debian/baixar",
            Some(&c),
            "",
            Some("https://outro.exemplo.ts.net"),
        )
        .await;
    assert_eq!(de_fora.status, StatusCode::FORBIDDEN);
    assert_eq!(w.bancada.executor.historico_de("curl").len(), 0);
}

#[tokio::test]
async fn maquinas_recusam_pedido_estranho_ou_de_outra_pagina() {
    let w = web();
    let c = w.entrar().await;
    let com_xml = r#"{"nome":"a","sistema":"debian","memoria_gb":1,"processadores":1,"disco_gb":5,"xml":"<x/>"}"#;
    for (caminho, corpo, status) in [
        ("/api/virtuais", com_xml, StatusCode::BAD_REQUEST),
        ("/api/virtuais", "{}", StatusCode::BAD_REQUEST),
        ("/api/virtuais/a/explodir", "", StatusCode::NOT_FOUND),
        ("/api/virtuais/..%2Fa/ligar", "", StatusCode::BAD_REQUEST),
        ("/api/virtuais/a/remover", "", StatusCode::BAD_REQUEST),
        ("/api/sobras/a/apagar", "{}", StatusCode::BAD_REQUEST),
        (
            "/api/sobras/a/apagar",
            r#"{"apagar_disco_de":"b"}"#,
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let r = w.pedir(Method::POST, caminho, Some(&c), corpo).await;
        assert_eq!(r.status, status, "{caminho} {corpo}: {}", r.corpo);
    }
    let fora = Some("https://outro.exemplo.ts.net");
    let r = w
        .pedir_de(Method::POST, "/api/virtuais/a/forcar", Some(&c), "", fora)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(w.bancada.executor.historico_de("virsh").len(), 0);
}
