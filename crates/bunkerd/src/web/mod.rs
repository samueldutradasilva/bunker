//! A interface web: outra porta, com login (spec `interface-web`).
//!
//! A API local (`rotas`, sem login) continua como está, para a CLI. Esta
//! porta também só escuta em loopback: quem a leva para fora, com HTTPS, é
//! o Tailscale. Só as rotas listadas aqui existem para a interface; rota
//! nova na API local não aparece aqui sozinha.

pub mod acesso;
mod maquinas;
pub mod operacoes;
pub mod painel;
mod sistemas;
mod tela;

use crate::Estado;
use acesso::{Acesso, Recusa};
use axum::extract::{self, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use bunker_core::api;
use bunker_core::painel::Painel;
use operacoes::Operacoes;
use painel::Paineis;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// `__Host-`: o navegador só aceita com HTTPS, sem domínio e para o site
/// inteiro, então outro endereço do tailnet não consegue plantar um igual.
pub const COOKIE: &str = "__Host-bunker";

/// Quantas linhas do fim do log a página mostra.
const LINHAS_DE_LOG: usize = 200;

/// A página da tela de uma máquina.
const TELA: &str = "/tela.html";
/// A do terminal.
const TERMINAL: &str = "/terminal.html";

/// Vai em toda resposta a quem entrou. Quando muda, a página que está aberta
/// é de outra versão e se recarrega.
const VERSAO_DA_PAGINA: &str = "x-bunker-pagina";

/// Cada arquivo que a interface serve, e com que tipo. Nada além destes sai
/// do disco, então não há caminho para manipular.
const ARQUIVOS: [(&str, &str, &str); 23] = [
    ("/", "index.html", "text/html; charset=utf-8"),
    ("/estilo.css", "estilo.css", "text/css; charset=utf-8"),
    ("/inicio.js", "inicio.js", "text/javascript; charset=utf-8"),
    (
        "/interface.js",
        "interface.js",
        "text/javascript; charset=utf-8",
    ),
    (
        "/interface_bg.wasm",
        "interface_bg.wasm",
        "application/wasm",
    ),
    (TELA, "tela.html", "text/html; charset=utf-8"),
    ("/tela.js", "tela.js", "text/javascript; charset=utf-8"),
    (TERMINAL, "terminal.html", "text/html; charset=utf-8"),
    (
        "/terminal.js",
        "terminal.js",
        "text/javascript; charset=utf-8",
    ),
    ("/tema.js", "tema.js", "text/javascript; charset=utf-8"),
    ("/colar.js", "colar.js", "text/javascript; charset=utf-8"),
    ("/xterm.js", "xterm.js", "text/javascript; charset=utf-8"),
    ("/xterm.css", "xterm.css", "text/css; charset=utf-8"),
    ("/figtree.woff2", "figtree.woff2", "font/woff2"),
    ("/novnc.js", "novnc.js", "text/javascript; charset=utf-8"),
    ("/fundo-morros.webp", "fundo-morros.webp", "image/webp"),
    (
        "/fundo-morros-noite.webp",
        "fundo-morros-noite.webp",
        "image/webp",
    ),
    ("/fundo-mar.webp", "fundo-mar.webp", "image/webp"),
    (
        "/fundo-mar-noite.webp",
        "fundo-mar-noite.webp",
        "image/webp",
    ),
    (
        "/fundo-montanhas.webp",
        "fundo-montanhas.webp",
        "image/webp",
    ),
    (
        "/fundo-montanhas-noite.webp",
        "fundo-montanhas-noite.webp",
        "image/webp",
    ),
    ("/fundo-dunas.webp", "fundo-dunas.webp", "image/webp"),
    (
        "/fundo-dunas-noite.webp",
        "fundo-dunas-noite.webp",
        "image/webp",
    ),
];

/// Os arquivos da interface, lidos uma vez ao ligar.
#[derive(Clone)]
pub struct Arquivos(Arc<Vec<(&'static str, &'static str, axum::body::Bytes)>>);

impl Arquivos {
    /// Os nomes que `carregar` procura na pasta.
    pub fn nomes() -> [&'static str; ARQUIVOS.len()] {
        ARQUIVOS.map(|(_, nome, _)| nome)
    }

    pub fn carregar(pasta: &Path) -> std::io::Result<Self> {
        let mut lidos = Vec::new();
        for (rota, nome, tipo) in ARQUIVOS {
            let bytes = std::fs::read(pasta.join(nome))
                .map_err(|e| std::io::Error::new(e.kind(), format!("{nome}: {e}")))?;
            lidos.push((rota, tipo, bytes.into()));
        }
        Ok(Self(Arc::new(lidos)))
    }

    /// Muda quando qualquer arquivo muda.
    fn versao(&self) -> HeaderValue {
        let mut soma = Sha256::new();
        for (rota, _, bytes) in self.0.iter() {
            soma.update(format!("{rota} {}\n", bytes.len()));
            soma.update(bytes);
        }
        let curta: String = soma.finalize()[..8]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        HeaderValue::from_str(&curta).expect("só hexadecimal")
    }
}

#[derive(Clone)]
struct Web {
    acesso: Arc<Acesso>,
    paineis: Arc<Paineis>,
    dados: Arc<PathBuf>,
}

pub fn rotas_web(estado: Estado, acesso: Arc<Acesso>, arquivos: Arquivos, dados: &Path) -> Router {
    let web = Web {
        acesso,
        paineis: Arc::new(Paineis::new(dados)),
        dados: Arc::new(dados.to_path_buf()),
    };
    let virtuais = estado.virtuais.clone();
    let versao = arquivos.versao();
    let com_login = Router::new()
        .route("/versao", get(crate::versao))
        .route("/apps", get(crate::instalados))
        .route("/apps/{id}/iniciar", post(crate::iniciar))
        .route("/apps/{id}/parar", post(crate::parar))
        .route("/apps/{id}/reiniciar", post(crate::reiniciar))
        .route("/catalogo", get(crate::catalogo))
        .route("/maquinas", get(crate::maquinas_virtuais))
        .route("/apps/{id}/logs", get(logs))
        .with_state(estado.clone())
        .merge(sistemas::rotas(estado.clone()))
        .merge(maquinas::rotas(estado.clone()))
        .merge(operacoes::rotas(Operacoes::new(estado)))
        .merge(tela::rotas(virtuais, web.acesso.clone()))
        .merge(
            Router::new()
                .route("/sair", post(sair))
                .route("/recursos", get(recursos))
                .route("/painel", get(painel_atual).put(ajustar_painel))
                .route("/painel/desfazer", post(desfazer_painel))
                .route("/painel/padrao", post(painel_padrao))
                .with_state(web.clone()),
        )
        // O que não existe também pede login: não conta a ninguém o que há aqui.
        .fallback(async || erro(StatusCode::NOT_FOUND, "não encontrado"))
        .layer(middleware::map_response(move |mut r: Response| {
            r.headers_mut().insert(VERSAO_DA_PAGINA, versao.clone());
            std::future::ready(r)
        }))
        .layer(middleware::from_fn_with_state(web.clone(), exigir_sessao));
    let mut rotas = Router::new()
        .route("/api/entrar", post(entrar))
        .with_state(web)
        .nest("/api", com_login);
    for (rota, tipo, bytes) in arquivos.0.iter() {
        let (tipo, bytes) = (*tipo, bytes.clone());
        rotas = rotas.route(
            rota,
            get(async move || ([(header::CONTENT_TYPE, tipo)], bytes)),
        );
    }
    rotas
        .layer(axum::extract::DefaultBodyLimit::max(4 * 1024))
        .layer(middleware::from_fn(so_da_propria_pagina))
        .layer(middleware::from_fn(cabecalhos))
}

fn erro(status: StatusCode, texto: &str) -> Response {
    (status, Json(api::Erro { erro: texto.into() })).into_response()
}

/// Pedido que muda algo tem de vir da própria página. O cookie já é
/// `SameSite=Strict`; esta é a segunda trava, porque para o navegador os
/// outros apps do mesmo tailnet podem contar como "mesmo site".
async fn so_da_propria_pagina(pedido: Request, proximo: Next) -> Response {
    if !matches!(*pedido.method(), Method::GET | Method::HEAD) && !mesma_origem(pedido.headers()) {
        return erro(StatusCode::FORBIDDEN, "pedido de outra página recusado");
    }
    proximo.run(pedido).await
}

fn mesma_origem(cabecalhos: &HeaderMap) -> bool {
    let texto = |nome: HeaderName| cabecalhos.get(nome).and_then(|v| v.to_str().ok());
    let (Some(origem), Some(destino)) = (texto(header::ORIGIN), texto(header::HOST)) else {
        return false;
    };
    origem
        .strip_prefix("https://")
        .or_else(|| origem.strip_prefix("http://"))
        .is_some_and(|o| o.eq_ignore_ascii_case(destino))
}

/// Sem script embutido nem de fora. `wasm-unsafe-eval` só libera WebAssembly.
const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'; \
     img-src 'self'; font-src 'self'; form-action 'none'; base-uri 'none'; frame-ancestors 'none'";

async fn cabecalhos(pedido: Request, proximo: Next) -> Response {
    let caminho = pedido.uri().path();
    let (e_tela, e_terminal) = (caminho == TELA, caminho == TERMINAL);
    let e_foto = caminho.ends_with(".webp");
    let mut resposta = proximo.run(pedido).await;
    if e_tela {
        // O noVNC desenha pedaços da tela e o cursor com imagens `data:`.
        let com_imagens = CSP.replace("img-src 'self'", "img-src 'self' data:");
        let valor = HeaderValue::from_str(&com_imagens).expect("texto fixo");
        resposta
            .headers_mut()
            .insert(header::CONTENT_SECURITY_POLICY, valor);
    }
    if e_terminal {
        // O xterm.js escreve as próprias regras de cor e tamanho na página.
        let com_estilo = CSP.replace("style-src 'self'", "style-src 'self' 'unsafe-inline'");
        let valor = HeaderValue::from_str(&com_estilo).expect("texto fixo");
        resposta
            .headers_mut()
            .insert(header::CONTENT_SECURITY_POLICY, valor);
    }
    let ok = resposta.status().is_success();
    let h = resposta.headers_mut();
    for (nome, valor) in [
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::X_FRAME_OPTIONS, "DENY"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::CACHE_CONTROL, "no-store"),
    ] {
        h.insert(nome, HeaderValue::from_static(valor));
    }
    if e_foto && ok {
        // Não tem nada do dono e quase nunca muda: não viaja a cada visita.
        let um_dia = HeaderValue::from_static("private, max-age=86400");
        h.insert(header::CACHE_CONTROL, um_dia);
    }
    h.entry(header::CONTENT_SECURITY_POLICY)
        .or_insert(HeaderValue::from_static(CSP));
    resposta
}

fn codigo_da_sessao(cabecalhos: &HeaderMap) -> Option<&str> {
    cabecalhos
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

async fn exigir_sessao(State(web): State<Web>, pedido: Request, proximo: Next) -> Response {
    match codigo_da_sessao(pedido.headers()) {
        Some(codigo) if web.acesso.sessao_vale(codigo) => proximo.run(pedido).await,
        _ => erro(StatusCode::UNAUTHORIZED, "entre de novo"),
    }
}

fn cookie(valor: &str, segundos: u32) -> [(HeaderName, String); 1] {
    [(
        header::SET_COOKIE,
        format!("{COOKIE}={valor}; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age={segundos}"),
    )]
}

async fn entrar(State(web): State<Web>, Json(pedido): Json<api::Entrada>) -> Response {
    match web.acesso.entrar(pedido.senha).await {
        Ok(Ok(codigo)) => {
            tracing::info!("interface: o dono entrou");
            (StatusCode::NO_CONTENT, cookie(&codigo, 24 * 3600)).into_response()
        }
        Ok(Err(Recusa::SenhaErrada)) => {
            tracing::warn!("interface: senha errada");
            erro(StatusCode::UNAUTHORIZED, "senha errada")
        }
        Ok(Err(Recusa::MuitasTentativas)) => erro(
            StatusCode::TOO_MANY_REQUESTS,
            "muitas tentativas; espere 1 minuto",
        ),
        Ok(Err(Recusa::SemSenha)) => erro(
            StatusCode::CONFLICT,
            "a interface ainda não tem senha; no servidor, rode: sudo -u bunker bunkerd senha",
        ),
        Err(e) => {
            tracing::error!("interface: falha ao entrar: {e}");
            erro(
                StatusCode::INTERNAL_SERVER_ERROR,
                "não consegui conferir a senha",
            )
        }
    }
}

async fn sair(State(web): State<Web>, cabecalhos: HeaderMap) -> Response {
    if let Some(codigo) = codigo_da_sessao(&cabecalhos) {
        web.acesso.sair(codigo);
    }
    (StatusCode::NO_CONTENT, cookie("", 0)).into_response()
}

/// O fim do log de um app. Só o fim: o acompanhamento contínuo da API local
/// ficaria aberto depois de a sessão acabar (decisão 0017).
async fn logs(
    State(estado): State<Estado>,
    extract::Path(id): extract::Path<String>,
) -> Result<Json<api::Logs>, crate::ErroApi> {
    let linhas = estado.gerenciador.logs(&id, LINHAS_DE_LOG).await?;
    Ok(Json(api::Logs { linhas }))
}

async fn recursos(State(web): State<Web>) -> Response {
    match crate::recursos::medir(&web.dados).await {
        Ok(r) => Json(r).into_response(),
        Err(e) => {
            tracing::error!("ao medir o servidor: {e}");
            erro(
                StatusCode::INTERNAL_SERVER_ERROR,
                "não consegui medir o servidor",
            )
        }
    }
}

async fn painel_atual(State(web): State<Web>) -> Json<Painel> {
    Json(web.paineis.atual())
}

/// Lê o corpo como texto para a recusa não devolver o que foi mandado.
async fn ajustar_painel(State(web): State<Web>, corpo: String) -> Response {
    match serde_json::from_str::<Painel>(&corpo) {
        Ok(novo) => painel_gravado(web.paineis.ajustar(novo)),
        Err(_) => erro(StatusCode::BAD_REQUEST, "painel inválido"),
    }
}

async fn desfazer_painel(State(web): State<Web>) -> Response {
    painel_gravado(web.paineis.desfazer())
}

async fn painel_padrao(State(web): State<Web>) -> Response {
    painel_gravado(web.paineis.voltar_ao_padrao())
}

fn painel_gravado(r: std::io::Result<Painel>) -> Response {
    match r {
        Ok(p) => Json(p).into_response(),
        Err(e) => {
            tracing::error!("ao guardar o painel: {e}");
            erro(
                StatusCode::INTERNAL_SERVER_ERROR,
                "não consegui guardar o painel",
            )
        }
    }
}
