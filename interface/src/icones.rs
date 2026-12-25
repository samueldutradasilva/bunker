//! Os desenhos da interface, todos feitos para o Bunker. Nenhum é o logotipo
//! do projeto que o app traz.

use leptos::prelude::*;

/// Cor de fundo (classe do CSS) e traço, numa caixa de 56 por 56.
fn desenho(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "escuta" => ("laranja", "M8 24v8M18 16v24M28 8v40M38 16v24M48 24v8"),
        "home-assistant" => (
            "azul",
            "M8 27 28 9l20 18M14 23v24h28V23M28 47V35M25 31a3 3 0 1 0 6 0a3 3 0 1 0-6 0",
        ),
        "vaultwarden" => (
            "lilas",
            "M16 25h24a6 6 0 0 1 6 6v12a6 6 0 0 1-6 6H16a6 6 0 0 1-6-6V31a6 6 0 0 1 6-6M18 25v-7a10 10 0 0 1 20 0v7M28 34v6",
        ),
        _ => return None,
    })
}

const MAQUINA: &str = "M11 10h34a5 5 0 0 1 5 5v19a5 5 0 0 1-5 5H11a5 5 0 0 1-5-5V15a5 5 0 0 1 5-5M20 48h16M16 20l6 5-6 5M27 30h9";

fn caixa(cor: &'static str, traco: &'static str) -> impl IntoView {
    view! {
        <span class=format!("icone {cor}") aria-hidden="true">
            <svg viewBox="0 0 56 56"><path d=traco /></svg>
        </span>
    }
}

/// App sem desenho próprio aparece com a primeira letra.
#[component]
pub fn IconeDoApp(id: String) -> impl IntoView {
    match desenho(&id) {
        Some((cor, traco)) => caixa(cor, traco).into_any(),
        None => {
            let letra = id.chars().next().unwrap_or('?').to_uppercase().to_string();
            view! { <span class="icone claro" aria-hidden="true">{letra}</span> }.into_any()
        }
    }
}

#[component]
pub fn IconeDaMaquina() -> impl IntoView {
    caixa("claro", MAQUINA)
}

/// Os traços pequenos da barra, da busca e dos botões, em 28 por 28.
#[component]
pub fn Traco(d: &'static str) -> impl IntoView {
    view! { <svg class="traco" viewBox="0 0 28 28" aria-hidden="true"><path d=d /></svg> }
}

pub const INICIO: &str = "M5 13 14 5l9 8M7 11v12h14V11";
pub const INSTALAR: &str = "M14 4v13M8 12l6 6 6-6M5 23h18";
pub const MAQUINAS: &str =
    "M6 5h16a3 3 0 0 1 3 3v8a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V8a3 3 0 0 1 3-3M9 24h10";
pub const AJUSTES: &str = "M4 8h10M20 8h4M4 20h4M14 20h10M14 8a3 3 0 1 0 6 0a3 3 0 1 0-6 0M8 20a3 3 0 1 0 6 0a3 3 0 1 0-6 0";
pub const BUSCA: &str = "M5 12a7 7 0 1 0 14 0a7 7 0 1 0-14 0M18 18l6 6";
pub const OPCOES: &str = "M6 14h.1M14 14h.1M22 14h.1";
pub const FECHAR: &str = "M7 7l14 14M21 7 7 21";
