//! Conversa com o `bunkerd`. Todo erro vira um texto pronto para a tela.

use bunker_core::api::{
    AppDoCatalogo, AppInstalado, Entrada, Erro, ListaDeMaquinas, Logs, Maquinas, NovaMaquina,
    Operacao, Recursos, Remocao, RemocaoDeMaquina, SistemaDisponivel,
};
use bunker_core::manifesto::Permissao;
use bunker_core::painel::Painel;
use gloo_net::http::{Request, Response};
use leptos::prelude::{document, window};

#[derive(Clone, PartialEq)]
pub enum Falha {
    /// A sessão acabou: a tela volta para o login.
    SemSessao,
    Mensagem(String),
}

/// O Bunker foi atualizado com a página aberta: carrega a nova, a não ser que o
/// dono esteja no meio de um formulário ou de uma pergunta. Aí fica para depois.
fn conferir_versao(r: &Response) {
    thread_local!(static VISTA: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) });
    let Some(agora) = r.headers().get("x-bunker-pagina") else {
        return;
    };
    let mudou = VISTA.with_borrow_mut(|v| *v.get_or_insert_with(|| agora.clone()) != agora);
    let ocupada = "form, dialog[open], input:focus, textarea:focus";
    if mudou && matches!(document().query_selector(ocupada), Ok(None)) {
        let _ = window().location().reload();
    }
}

async fn conferir(r: Result<Response, gloo_net::Error>) -> Result<Response, Falha> {
    let r = r.map_err(|_| Falha::Mensagem("O Bunker não respondeu. Confira a conexão.".into()))?;
    conferir_versao(&r);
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

async fn ler<T: serde::de::DeserializeOwned>(
    r: Result<Response, gloo_net::Error>,
) -> Result<T, Falha> {
    conferir(r)
        .await?
        .json()
        .await
        .map_err(|_| Falha::Mensagem("Não entendi a resposta do Bunker.".into()))
}

pub async fn apps() -> Result<Vec<AppInstalado>, Falha> {
    ler(Request::get("/api/apps").send().await).await
}

pub async fn maquinas() -> Result<Maquinas, Falha> {
    ler(Request::get("/api/maquinas").send().await).await
}

pub async fn sistemas() -> Result<Vec<SistemaDisponivel>, Falha> {
    ler(Request::get("/api/sistemas").send().await).await
}

/// `baixar` ou `apagar`. Baixar volta assim que começa.
pub async fn agir_no_sistema(id: &str, acao: &str) -> Result<(), Falha> {
    let pedido = Request::post(&format!("/api/sistemas/{id}/{acao}"));
    conferir(pedido.send().await).await.map(|_| ())
}

pub async fn virtuais() -> Result<ListaDeMaquinas, Falha> {
    ler(Request::get("/api/virtuais").send().await).await
}

/// Manda `corpo` em JSON; só importa se deu certo.
async fn mandar(caminho: &str, corpo: &impl serde::Serialize) -> Result<(), Falha> {
    let pedido = Request::post(caminho)
        .json(corpo)
        .map_err(|_| Falha::Mensagem("Não consegui montar o pedido.".into()))?;
    conferir(pedido.send().await).await.map(|_| ())
}

pub async fn criar_maquina(nova: NovaMaquina) -> Result<(), Falha> {
    mandar("/api/virtuais", &nova).await
}

pub async fn agir_na_maquina(nome: &str, acao: &str) -> Result<(), Falha> {
    let pedido = Request::post(&format!("/api/virtuais/{nome}/{acao}"));
    conferir(pedido.send().await).await.map(|_| ())
}

pub async fn remover_maquina(nome: &str, apagar_disco_de: Option<String>) -> Result<(), Falha> {
    let corpo = RemocaoDeMaquina { apagar_disco_de };
    mandar(&format!("/api/virtuais/{nome}/remover"), &corpo).await
}

pub async fn trazer_de_volta(nome: &str) -> Result<(), Falha> {
    let pedido = Request::post(&format!("/api/sobras/{nome}/trazer-de-volta"));
    conferir(pedido.send().await).await.map(|_| ())
}

pub async fn apagar_sobra(nome: &str) -> Result<(), Falha> {
    let corpo = RemocaoDeMaquina {
        apagar_disco_de: Some(nome.into()),
    };
    mandar(&format!("/api/sobras/{nome}/apagar"), &corpo).await
}

pub async fn operacoes() -> Result<Vec<Operacao>, Falha> {
    ler(Request::get("/api/operacoes").send().await).await
}

pub async fn catalogo() -> Result<Vec<AppDoCatalogo>, Falha> {
    ler(Request::get("/api/catalogo").send().await).await
}

/// `instalar` ou `atualizar`. Volta assim que começa; o andamento está em
/// `operacoes`.
pub async fn comecar(id: &str, acao: &str, permitir: &[Permissao]) -> Result<(), Falha> {
    let nomes: Vec<_> = permitir.iter().map(|p| p.nome()).collect();
    agir(id, &format!("{acao}?permitir={}", nomes.join(","))).await
}

/// O fim do log do app.
pub async fn logs(id: &str) -> Result<Vec<String>, Falha> {
    let r = Request::get(&format!("/api/apps/{id}/logs")).send().await;
    ler::<Logs>(r).await.map(|l| l.linhas)
}

/// Volta assim que começa, como `comecar`.
pub async fn remover(id: &str, apagar_dados_de: Option<String>) -> Result<(), Falha> {
    let pedido = Request::post(&format!("/api/apps/{id}/remover"))
        .json(&Remocao { apagar_dados_de })
        .map_err(|_| Falha::Mensagem("Não consegui montar o pedido.".into()))?;
    conferir(pedido.send().await).await.map(|_| ())
}

pub async fn dispensar(id: &str) -> Result<(), Falha> {
    let pedido = Request::post(&format!("/api/operacoes/{id}/dispensar"));
    conferir(pedido.send().await).await.map(|_| ())
}

pub async fn recursos() -> Result<Recursos, Falha> {
    ler(Request::get("/api/recursos").send().await).await
}

pub async fn painel() -> Result<Painel, Falha> {
    ler(Request::get("/api/painel").send().await).await
}

pub async fn ajustar_painel(novo: Painel) -> Result<Painel, Falha> {
    let pedido = Request::put("/api/painel")
        .json(&novo)
        .map_err(|_| Falha::Mensagem("Não consegui montar o pedido.".into()))?;
    ler(pedido.send().await).await
}

/// `desfazer` ou `padrao`.
pub async fn voltar_painel(como: &str) -> Result<Painel, Falha> {
    ler(Request::post(&format!("/api/painel/{como}")).send().await).await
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
