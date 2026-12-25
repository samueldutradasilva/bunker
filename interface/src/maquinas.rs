//! O bloco das máquinas virtuais: se o servidor está pronto, o que falta e
//! os sistemas para instalar nelas. As máquinas em si estão em `virtuais`.

use crate::Tela;
use crate::api::{self, Falha};
use crate::blocos::tamanho;
use crate::virtuais::Virtuais;
use bunker_core::api::{SistemaDisponivel, SituacaoDoSistema};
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
    let texto = move || match resposta.get() {
        None => view! { <p class="suave">"Conferindo o servidor…"</p> }.into_any(),
        Some(Err(m)) => view! { <p class="erro" role="alert">{m}</p> }.into_any(),
        Some(Ok(m)) if m.faltas.is_empty() => {
            let sistemas = RwSignal::new(Vec::new());
            view! { <Virtuais tela sistemas /> <Sistemas tela lista=sistemas /> }.into_any()
        }
        Some(Ok(m)) => {
            let faltas = m.faltas.into_iter().map(|f| view! { <li>{f.texto()}</li> });
            view! {
                <p>"Este servidor ainda não pode ter máquinas virtuais:"</p>
                <ul class="simples">{faltas.collect_view()}</ul>
            }
            .into_any()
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

#[component]
fn Sistemas(tela: RwSignal<Tela>, lista: RwSignal<Vec<SistemaDisponivel>>) -> impl IntoView {
    let erro = RwSignal::new(None::<String>);
    let buscar = move || async move {
        match api::sistemas().await {
            Ok(l) => {
                if lista.try_with_untracked(|a| *a != l) == Some(true) {
                    lista.set(l);
                }
            }
            Err(Falha::SemSessao) => tela.set(Tela::Entrar),
            Err(Falha::Mensagem(m)) => {
                erro.try_set(Some(m));
            }
        }
    };
    spawn_local(async move {
        // Acaba quando o bloco sai da tela e a lista deixa de existir.
        while let Some(andando) = lista.try_with_untracked(|l| {
            l.iter().any(|s| {
                matches!(
                    s.situacao,
                    SituacaoDoSistema::Baixando { .. } | SituacaoDoSistema::Conferindo
                )
            })
        }) {
            if !document().hidden() {
                buscar().await;
            }
            let espera = if andando { 1_000 } else { 5_000 };
            gloo_timers::future::TimeoutFuture::new(espera).await;
        }
    });
    let agir = Callback::new(move |(id, acao): (String, &'static str)| {
        erro.set(None);
        spawn_local(async move {
            let r = api::agir_no_sistema(&id, acao).await;
            if let Err(Falha::Mensagem(m)) = r {
                erro.try_set(Some(m));
            }
            buscar().await;
        });
    });
    view! {
        <h3>"Sistemas"</h3>
        <p class="suave">"O que dá para instalar numa máquina nova."</p>
        <p class="erro" role="alert">{erro}</p>
        <ul aria-label="Sistemas">
            <For each=move || lista.get() key=|s| format!("{s:?}") let:s>
                <Sistema s agir />
            </For>
        </ul>
    }
}

#[component]
fn Sistema(s: SistemaDisponivel, agir: Callback<(String, &'static str)>) -> impl IntoView {
    use SituacaoDoSistema::*;
    let botao = |acao: &'static str, rotulo: &'static str, leve: bool| {
        let id = s.id.clone();
        view! {
            <button
                class:leve=leve
                aria-label=format!("{rotulo} {}", s.nome)
                on:click=move |_| agir.run((id.clone(), acao))
            >
                {rotulo}
            </button>
        }
    };
    let baixar = |rotulo| botao("baixar", rotulo, false).into_any();
    let (texto, primeiro) = match &s.situacao {
        PorBaixar => (
            view! { <p class="suave">{format!("Download de {}", tamanho(s.tamanho))}</p> }
                .into_any(),
            Some(baixar("Baixar")),
        ),
        Baixando { bytes } => (
            view! {
                <progress max="100" value=bytes * 100 / s.tamanho aria-label=format!("Baixando {}", s.nome)></progress>
                <p class="suave">
                    {format!("Baixando: {} de {}. Dá para fechar a página.", tamanho(*bytes), tamanho(s.tamanho))}
                </p>
            }
            .into_any(),
            None,
        ),
        Conferindo => (
            view! { <p class="suave">"Conferindo se é igual ao oficial…"</p> }.into_any(),
            None,
        ),
        Pronto => (
            view! { <p class="rodando">"Pronto para usar"</p> }.into_any(),
            None,
        ),
        Falhou { motivo } => (
            view! {
                <p class="erro">"O download falhou."</p>
                <pre>{motivo.clone()}</pre>
            }
            .into_any(),
            Some(baixar("Tentar de novo")),
        ),
    };
    let segundo = match &s.situacao {
        Baixando { .. } | Conferindo => Some(botao("apagar", "Cancelar", true)),
        _ if s.ocupado > 0 => Some(botao("apagar", "Apagar", true)),
        _ => None,
    };
    view! {
        <li class="cartao" data-sistema=s.id.clone()>
            <strong>{s.nome.clone()} " " {s.versao.clone()}</strong>
            {texto}
            <div class="botoes">{primeiro} {segundo}</div>
        </li>
    }
}
