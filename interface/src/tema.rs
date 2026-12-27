//! O modo claro ou escuro. A escolha é do aparelho, e não do painel: o celular
//! pode ficar escuro e o computador, claro. `tema.js` a aplica ao abrir a página.

use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Tema {
    Automatico,
    Claro,
    Escuro,
}

impl Tema {
    const TODOS: [Self; 3] = [Self::Automatico, Self::Claro, Self::Escuro];

    fn nome(self) -> Option<&'static str> {
        match self {
            Self::Automatico => None,
            Self::Claro => Some("claro"),
            Self::Escuro => Some("escuro"),
        }
    }

    fn rotulo(self) -> &'static str {
        match self {
            Self::Automatico => "Automático",
            Self::Claro => "Claro",
            Self::Escuro => "Escuro",
        }
    }

    /// Quando a foto da noite aparece.
    pub fn quando_escuro(self) -> &'static str {
        match self {
            Self::Automatico => "(prefers-color-scheme: dark)",
            Self::Claro => "not all",
            Self::Escuro => "all",
        }
    }

    /// O que `tema.js` já aplicou.
    fn da_pagina() -> Self {
        let atual = document()
            .document_element()
            .and_then(|e| e.get_attribute("data-tema"));
        Self::TODOS
            .into_iter()
            .find(|t| t.nome() == atual.as_deref())
            .unwrap_or(Self::Automatico)
    }

    fn aplicar(self) {
        if let Some(raiz) = document().document_element() {
            let _ = match self.nome() {
                Some(nome) => raiz.set_attribute("data-tema", nome),
                None => raiz.remove_attribute("data-tema"),
            };
        }
        // Sem onde guardar, vale até fechar a página.
        if let Ok(Some(guardado)) = window().local_storage() {
            let _ = match self.nome() {
                Some(nome) => guardado.set_item("tema", nome),
                None => guardado.remove_item("tema"),
            };
        }
    }
}

pub fn preparar() {
    provide_context(RwSignal::new(Tema::da_pagina()));
}

pub fn atual() -> RwSignal<Tema> {
    expect_context()
}

#[component]
pub fn EscolherTema() -> impl IntoView {
    let tema = atual();
    view! {
        <fieldset class="modo aparencia">
            <legend>"Aparência"</legend>
            {Tema::TODOS
                .map(|t| {
                    view! {
                        <label>
                            <input
                                type="radio"
                                name="tema"
                                prop:checked=move || tema.get() == t
                                on:change=move |_| {
                                    t.aplicar();
                                    tema.set(t);
                                }
                            />
                            {t.rotulo()}
                        </label>
                    }
                })
                .collect_view()}
            <p class="suave">"Automático segue o aparelho. A escolha vale só neste aparelho."</p>
        </fieldset>
    }
}
