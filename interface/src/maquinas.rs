//! O bloco das máquinas virtuais. Por enquanto, só diz se o servidor está
//! pronto e, se não, o que falta.

use crate::Tela;
use crate::api::{self, Falha};
use leptos::prelude::*;
use leptos::task::spawn_local;

#[component]
pub fn Maquinas(tela: RwSignal<Tela>) -> impl IntoView {
    let resposta = RwSignal::new(None::<Result<bunker_core::api::Maquinas, String>>);
    let conferindo = RwSignal::new(false);
    // Só ao abrir e quando o dono pede: isto muda raramente.
    let conferir = move || {
        conferindo.set(true);
        spawn_local(async move {
            let r = api::maquinas().await;
            // O dono pode ter escondido o bloco enquanto a resposta vinha.
            conferindo.try_set(false);
            match r {
                Ok(m) => {
                    resposta.try_set(Some(Ok(m)));
                }
                Err(Falha::SemSessao) => tela.set(Tela::Entrar),
                Err(Falha::Mensagem(m)) => {
                    resposta.try_set(Some(Err(m)));
                }
            }
        });
    };
    conferir();
    let texto = move || {
        match resposta.get() {
        None => view! { <p class="suave">"Conferindo o servidor…"</p> }.into_any(),
        Some(Err(m)) => view! { <p class="erro" role="alert">{m}</p> }.into_any(),
        Some(Ok(m)) if m.faltas.is_empty() => {
            view! { <p class="suave">"O servidor está pronto. Criar máquinas chega nas próximas versões."</p> }
                .into_any()
        }
        Some(Ok(m)) => {
            let faltas = m.faltas.into_iter().map(|f| view! { <li>{f.texto()}</li> });
            view! {
                <p>"Este servidor ainda não pode ter máquinas virtuais:"</p>
                <ul class="simples">{faltas.collect_view()}</ul>
            }
                .into_any()
        }
    }
    };
    let falta_algo = move || {
        resposta.with(|r| match r {
            Some(Ok(m)) => !m.faltas.is_empty(),
            Some(Err(_)) => true,
            None => false,
        })
    };
    view! {
        <div class="maquinas">
        {texto}
        <Show when=falta_algo>
            <div class="botoes">
                <button class="leve" disabled=conferindo on:click=move |_| conferir()>
                    "Conferir de novo"
                </button>
            </div>
        </Show>
        </div>
    }
}
