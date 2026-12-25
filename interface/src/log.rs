//! O log de um app, buscado de novo a cada 2 segundos enquanto está aberto.

use crate::api::{self, Falha};
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Qual log está aberto e o que ele diz. Mora fora do cartão, que é refeito
/// quando o app muda de estado: reiniciar com o log aberto não o fecha.
#[derive(Clone, Copy)]
pub struct Log {
    app: RwSignal<Option<String>>,
    /// `None` até a primeira resposta.
    texto: RwSignal<Option<Result<String, String>>>,
    mudou: Callback<()>,
}

impl Log {
    pub fn new(mudou: Callback<()>) -> Self {
        let log = Self {
            app: RwSignal::new(None),
            texto: RwSignal::new(None),
            mudou,
        };
        spawn_local(async move {
            loop {
                gloo_timers::future::TimeoutFuture::new(2_000).await;
                // `None` por fora: a tela que o abriu não existe mais.
                let Some(app) = log.app.try_get_untracked() else {
                    return;
                };
                if app.is_some() && !document().hidden() {
                    log.buscar().await;
                }
            }
        });
        log
    }

    pub fn aberto(self, id: &str) -> bool {
        self.app.with(|a| a.as_deref() == Some(id))
    }

    pub fn aberto_agora(self, id: &str) -> bool {
        self.app.with_untracked(|a| a.as_deref() == Some(id))
    }

    pub fn alternar(self, id: &str) {
        let abrir = self.app.with_untracked(|a| a.as_deref() != Some(id));
        self.texto.set(None);
        self.app.set(abrir.then(|| id.to_string()));
        if abrir {
            spawn_local(self.buscar());
        }
    }

    async fn buscar(self) {
        let Some(Some(id)) = self.app.try_get_untracked() else {
            return;
        };
        let novo = match api::logs(&id).await {
            Ok(linhas) => Ok(linhas.join("\n")),
            Err(Falha::Mensagem(m)) => Err(m),
            Err(Falha::SemSessao) => return self.mudou.run(()),
        };
        // Enquanto a resposta vinha, o dono pode ter aberto outro.
        let ainda = self.app.try_get_untracked().flatten() == Some(id);
        if ainda && self.texto.with_untracked(|t| t.as_ref() != Some(&novo)) {
            self.texto.set(Some(novo));
        }
    }
}

#[component]
pub fn TextoDoLog(log: Log, id: String) -> impl IntoView {
    let caixa = NodeRef::<leptos::html::Pre>::new();
    // Acompanha o fim, a menos que o dono tenha subido para ler.
    let no_fim = RwSignal::new(true);
    let rolou = move |_| {
        if let Some(c) = caixa.get_untracked() {
            no_fim.set(c.scroll_height() - c.scroll_top() - c.client_height() < 24);
        }
    };
    Effect::new(move |_| {
        log.texto.track();
        if no_fim.get_untracked() {
            request_animation_frame(move || {
                if let Some(c) = caixa.try_get_untracked().flatten() {
                    c.set_scroll_top(c.scroll_height());
                }
            });
        }
    });
    let texto = move || match log.texto.get() {
        None => "Buscando…".into(),
        Some(Ok(t)) if t.trim().is_empty() => "O app ainda não escreveu nada.".into(),
        Some(Ok(t) | Err(t)) => t,
    };
    view! {
        <pre class="log" node_ref=caixa on:scroll=rolou tabindex="0" role="region" aria-label=format!("Log de {id}")>
            {texto}
        </pre>
        <p class="suave">"Últimas 200 linhas, a cada 2 segundos."</p>
    }
}
