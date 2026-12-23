//! Conversa com o `bunkerd`. Todo erro vira um texto pronto para a tela.

use bunker_core::api::{AppInstalado, Entrada, Erro};
use gloo_net::http::{Request, Response};

#[derive(Clone, PartialEq)]
pub enum Falha {
    /// A sessão acabou: a tela volta para o login.
    SemSessao,
    Mensagem(String),
}

async fn conferir(r: Result<Response, gloo_net::Error>) -> Result<Response, Falha> {
    let r = r.map_err(|_| Falha::Mensagem("O Bunker não respondeu. Confira a conexão.".into()))?;
    if r.ok() {
        return Ok(r);
    }
    let texto = r.json::<Erro>().await.map(|e| e.erro);
    match (r.status(), texto) {
        (401, Ok(t)) if t == "senha errada" => Err(Falha::Mensagem("Senha errada.".into())),
        (401, _) => Err(Falha::SemSessao),
        (_, Ok(t)) => Err(Falha::Mensagem(t)),
        (s, Err(_)) => Err(Falha::Mensagem(format!(
            "O Bunker respondeu com o erro {s}."
        ))),
    }
}

pub async fn entrar(senha: String) -> Result<(), Falha> {
    let pedido = Request::post("/api/entrar")
        .json(&Entrada { senha })
        .map_err(|_| Falha::Mensagem("Não consegui montar o pedido.".into()))?;
    conferir(pedido.send().await).await.map(|_| ())
}

pub async fn sair() -> Result<(), Falha> {
    conferir(Request::post("/api/sair").send().await)
        .await
        .map(|_| ())
}

pub async fn apps() -> Result<Vec<AppInstalado>, Falha> {
    conferir(Request::get("/api/apps").send().await)
        .await?
        .json()
        .await
        .map_err(|_| Falha::Mensagem("Não entendi a resposta do Bunker.".into()))
}

/// `id` vem da lista do próprio Bunker, que só tem letras, números e hífen.
pub async fn agir(id: &str, acao: &str) -> Result<(), Falha> {
    conferir(
        Request::post(&format!("/api/apps/{id}/{acao}"))
            .send()
            .await,
    )
    .await
    .map(|_| ())
}
