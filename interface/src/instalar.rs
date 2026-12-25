//! Instalar do catálogo, atualizar e remover, com a confirmação do que o app pede.

use crate::api::{self, Falha};
use crate::blocos::tamanho;
use bunker_core::api::{AppDoCatalogo, AppInstalado, Operacao, TipoDeOperacao};
use bunker_core::manifesto::Permissao;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Abaixo disto, avisa antes de baixar imagens. Só avisa: o Bunker não sabe
/// o tamanho delas de antemão.
const POUCO_DISCO: u64 = 5 << 30;

/// Pede a operação e conta à página, que passa a mostrar o andamento.
fn comecar(
    id: String,
    acao: &'static str,
    permitir: Vec<Permissao>,
    mudou: Callback<()>,
    aviso: RwSignal<Option<String>>,
) {
    spawn_local(async move {
        let r = api::comecar(&id, acao, &permitir).await;
        mudou.run(());
        if let Err(Falha::Mensagem(m)) = r {
            aviso.set(Some(m));
        }
    });
}

/// O que o dono lê antes de dizer sim. As permissões vêm do Bunker, com o
/// texto dele; o app não escreve nada aqui.
#[component]
pub fn Confirmar(
    id: String,
    /// `instalar` ou `atualizar`.
    acao: &'static str,
    permissoes: Vec<Permissao>,
    aberto: RwSignal<bool>,
    mudou: Callback<()>,
    aviso: RwSignal<Option<String>>,
) -> impl IntoView {
    let livre = RwSignal::new(None::<u64>);
    spawn_local(async move {
        if let Ok(r) = api::recursos().await {
            livre.try_set(Some(r.disco_total.saturating_sub(r.disco_usado)));
        }
    });
    let (rotulo, pergunta) = if acao == "instalar" {
        ("Instalar", format!("Instalar {id}?"))
    } else {
        ("Atualizar", format!("Atualizar {id}?"))
    };
    let especial = !permissoes.is_empty();
    let rotulo = if especial {
        format!("Permitir e {acao}")
    } else {
        rotulo.into()
    };
    let explicacoes = permissoes
        .iter()
        .map(|p| view! { <li>{p.explicacao()}</li> })
        .collect_view();
    let sim = move |_| {
        aberto.set(false);
        comecar(id.clone(), acao, permissoes.clone(), mudou, aviso);
    };
    view! {
        <div class="confirmar" role="group" aria-label=pergunta.clone()>
            <p><strong>{pergunta.clone()}</strong></p>
            {especial
                .then(|| {
                    view! {
                        <div class="problema">
                            <p>"Este app pede uma permissão especial:"</p>
                            <ul class="simples">{explicacoes}</ul>
                        </div>
                    }
                })}
            {move || {
                livre
                    .get()
                    .filter(|l| *l < POUCO_DISCO)
                    .map(|l| {
                        view! {
                            <p class="erro">
                                {format!("Só há {} livres no disco. Pode não caber.", tamanho(l))}
                            </p>
                        }
                    })
            }}
            <p class="suave">
                "Pode levar alguns minutos. Dá para fechar a página: o servidor continua sozinho."
            </p>
            <div class="botoes">
                <button on:click=sim>{rotulo}</button>
                <button class="leve" on:click=move |_| aberto.set(false)>
                    "Cancelar"
                </button>
            </div>
        </div>
    }
}

/// Remover mantém os dados. Para apagá-los, o dono escreve o nome do app.
#[component]
pub fn Remover(
    id: String,
    aberto: RwSignal<bool>,
    ao_pedir: Callback<()>,
    mudou: Callback<()>,
    aviso: RwSignal<Option<String>>,
) -> impl IntoView {
    let apagar = RwSignal::new(false);
    let digitado = RwSignal::new(String::new());
    let campo = format!("nome-{id}");
    let pergunta = format!("Remover {id}?");
    let app = StoredValue::new(id.clone());
    let falta_o_nome = move || apagar.get() && digitado.with(|d| app.with_value(|a| d.trim() != a));
    let sim = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if falta_o_nome() {
            return;
        }
        // Copiado antes de fechar: fechada a caixa, `app` deixa de existir.
        let id = app.get_value();
        let apagar_dados_de = apagar.get_untracked().then(|| id.clone());
        ao_pedir.run(());
        aberto.set(false);
        spawn_local(async move {
            let r = api::remover(&id, apagar_dados_de).await;
            mudou.run(());
            if let Err(Falha::Mensagem(m)) = r {
                aviso.set(Some(m));
            }
        });
    };
    view! {
        <form class="confirmar" aria-label=pergunta.clone() on:submit=sim>
            <p>
                <strong>{pergunta.clone()}</strong>
            </p>
            <p class="suave">
                "O app para e sai do ar. Os dados ficam no servidor: se instalar de novo, ele volta com eles."
            </p>
            <label class="escolha">
                <input type="checkbox" bind:checked=apagar />
                "Apagar também os dados"
            </label>
            <Show when=move || apagar.get()>
                <p class="erro">"Tudo o que o app guardou some para sempre. Não tem volta."</p>
                <label for=campo.clone()>{format!("Para confirmar, escreva {id}")}</label>
                <input
                    id=campo.clone()
                    type="text"
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                    bind:value=digitado
                />
            </Show>
            <div class="botoes">
                <button type="submit" class:perigo=apagar disabled=falta_o_nome>
                    {move || if apagar.get() { "Remover e apagar os dados" } else { "Remover" }}
                </button>
                <button type="button" class="leve" on:click=move |_| aberto.set(false)>
                    "Cancelar"
                </button>
            </div>
        </form>
    }
}

/// O andamento de uma operação, ou por que ela falhou.
#[component]
pub fn Andamento(operacao: Operacao, mudou: Callback<()>) -> impl IntoView {
    let (fazendo, falhou) = match operacao.tipo {
        TipoDeOperacao::Instalar => ("Instalando…", "A instalação falhou."),
        TipoDeOperacao::Atualizar => ("Atualizando…", "A atualização falhou."),
        TipoDeOperacao::Remover => ("Removendo…", "A remoção falhou."),
    };
    let Some(erro) = operacao.erro else {
        return view! { <p class="suave" role="status">{fazendo}</p> }.into_any();
    };
    let id = operacao.app;
    let dispensar = move |_| {
        let id = id.clone();
        spawn_local(async move {
            let _ = api::dispensar(&id).await;
            mudou.run(());
        });
    };
    view! {
        <p class="erro" role="alert">{falhou}</p>
        <pre>{erro}</pre>
        <div class="botoes">
            <button class="leve" on:click=dispensar>"Dispensar aviso"</button>
        </div>
    }
    .into_any()
}

/// Os apps do catálogo que ainda não estão instalados.
#[component]
pub fn Catalogo(
    apps: RwSignal<Vec<AppInstalado>>,
    operacoes: RwSignal<Vec<Operacao>>,
    mudou: Callback<()>,
    aviso: RwSignal<Option<String>>,
) -> impl IntoView {
    let aberto = RwSignal::new(false);
    let catalogo = RwSignal::new(None::<Vec<AppDoCatalogo>>);
    let abrir = move |_| {
        aberto.update(|a| *a = !*a);
        if aberto.get_untracked() {
            spawn_local(async move {
                match api::catalogo().await {
                    Ok(c) => catalogo.set(Some(c)),
                    Err(Falha::Mensagem(m)) => aviso.set(Some(m)),
                    Err(Falha::SemSessao) => mudou.run(()),
                }
            });
        }
    };
    let faltam = Memo::new(move |_| {
        let mut lista = catalogo.get()?;
        lista.retain(|c| {
            apps.with(|a| a.iter().all(|a| a.id != c.id))
                && operacoes.with(|o| o.iter().all(|o| o.app != c.id || o.erro.is_some()))
        });
        Some(lista)
    });
    view! {
        <div class="botoes catalogo">
            <button class="leve" aria-expanded=move || aberto.get().to_string() on:click=abrir>
                "Instalar um app"
            </button>
        </div>
        <Show when=move || aberto.get()>
            <Show when=move || faltam.with(|f| f.as_ref().is_some_and(Vec::is_empty))>
                <p class="suave">"Todos os apps do catálogo já estão aqui."</p>
            </Show>
            <ul aria-label="Catálogo">
                <For
                    each=move || faltam.get().unwrap_or_default()
                    key=|c| c.id.clone()
                    let:c
                >
                    <Oferta c mudou aviso />
                </For>
            </ul>
        </Show>
    }
}

#[component]
fn Oferta(c: AppDoCatalogo, mudou: Callback<()>, aviso: RwSignal<Option<String>>) -> impl IntoView {
    let perguntando = RwSignal::new(false);
    let nome = format!("Instalar {}", c.nome);
    let (id, permissoes) = (c.id.clone(), c.permissoes);
    view! {
        <li class="cartao" data-oferta=c.id>
            <strong>{c.nome}</strong>
            <p>{c.descricao}</p>
            <p class="suave">"Versão " {c.versao}</p>
            <Show
                when=move || perguntando.get()
                fallback=move || {
                    view! {
                        <div class="botoes">
                            <button
                                class="leve"
                                aria-label=nome.clone()
                                on:click=move |_| perguntando.set(true)
                            >
                                "Instalar"
                            </button>
                        </div>
                    }
                }
            >
                <Confirmar
                    id=id.clone()
                    acao="instalar"
                    permissoes=permissoes.clone()
                    aberto=perguntando
                    mudou
                    aviso
                />
            </Show>
        </li>
    }
}
