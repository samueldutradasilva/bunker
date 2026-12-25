//! Os blocos de medida do servidor e a lista em que o dono arruma o painel.

use crate::Tela;
use crate::api::{self, Falha};
use crate::fundo::Desenho;
use bunker_core::api::Recursos;
use bunker_core::painel::{Fundo, Painel, TipoDeBloco};
use leptos::prelude::*;
use leptos::task::spawn_local;

/// "12,3 GB". Conta de 1024 em 1024, como o Linux.
pub fn tamanho(bytes: u64) -> String {
    let gb = bytes as f64 / f64::from(1 << 30);
    if gb >= 1000.0 {
        format!("{:.1} TB", gb / 1024.0)
    } else {
        format!("{gb:.1} GB")
    }
    .replace('.', ",")
}

fn parte(usado: u64, total: u64) -> u8 {
    (usado * 100).checked_div(total).unwrap_or(0).min(100) as u8
}

/// O número grande e a explicação de cada medida.
fn medida(tipo: TipoDeBloco, r: &Recursos) -> (u8, String) {
    match tipo {
        TipoDeBloco::Memoria => (
            parte(r.memoria_usada, r.memoria_total),
            format!(
                "{} de {} em uso",
                tamanho(r.memoria_usada),
                tamanho(r.memoria_total)
            ),
        ),
        TipoDeBloco::Disco => (
            parte(r.disco_usado, r.disco_total),
            format!(
                "{} livres de {}",
                tamanho(r.disco_total.saturating_sub(r.disco_usado)),
                tamanho(r.disco_total)
            ),
        ),
        _ => (r.processador, "em uso agora".into()),
    }
}

#[component]
pub fn Medida(tipo: TipoDeBloco, recursos: RwSignal<Option<Recursos>>) -> impl IntoView {
    move || {
        match recursos.with(|r| r.as_ref().map(|r| medida(tipo, r))) {
        Some((parte, texto)) => view! {
            <p class="numero">{parte} "%"</p>
            <meter min="0" max="100" low="75" high="90" optimum="0" value=parte aria-label=tipo.nome()></meter>
            <p class="suave">{texto}</p>
        }
        .into_any(),
        None => view! { <p class="suave">"Sem medida agora."</p> }.into_any(),
    }
    }
}

#[component]
pub fn Arrumar(
    painel: RwSignal<Painel>,
    aviso: RwSignal<Option<String>>,
    tela: RwSignal<Tela>,
) -> impl IntoView {
    let ocupado = RwSignal::new(false);
    // A tela só muda depois que o servidor guardou.
    let receber = move |r: Result<Painel, Falha>| {
        ocupado.try_set(false);
        match r {
            Ok(p) => painel.set(p),
            Err(Falha::SemSessao) => tela.set(Tela::Entrar),
            Err(Falha::Mensagem(m)) => aviso.set(Some(m)),
        }
    };
    let mandar = move |novo: Painel| {
        ocupado.set(true);
        spawn_local(async move { receber(api::ajustar_painel(novo).await) });
    };
    let ajustar = move |mudar: fn(&Painel, TipoDeBloco) -> Painel, tipo| {
        mandar(painel.with_untracked(|p| mudar(p, tipo)));
    };
    let voltar = move |como: &'static str| {
        ocupado.set(true);
        spawn_local(async move { receber(api::voltar_painel(como).await) });
    };
    // Primeiro os que aparecem, na ordem deles; depois os escondidos.
    let linhas = move || {
        painel.with(|p| {
            let visiveis: Vec<_> = p.blocos().iter().map(|b| (b.tipo, true)).collect();
            let escondidos = TipoDeBloco::TODOS
                .into_iter()
                .filter(|t| visiveis.iter().all(|(v, _)| v != t))
                .map(|t| (t, false));
            visiveis
                .iter()
                .copied()
                .chain(escondidos)
                .collect::<Vec<_>>()
        })
    };
    view! {
        <section class="arrumar" aria-label="Arrumar painel">
            <fieldset class="fundos" disabled=ocupado>
                <legend>"Fundo"</legend>
                {Fundo::TODOS
                    .map(|fundo| {
                        view! {
                            <label>
                                <input
                                    type="radio"
                                    name="fundo"
                                    prop:checked=move || painel.with(Painel::fundo) == fundo
                                    on:change=move |_| {
                                        mandar(painel.with_untracked(|p| p.com_fundo(fundo)));
                                    }
                                />
                                <span class="miniatura">
                                    <Desenho fundo />
                                </span>
                                {fundo.rotulo()}
                            </label>
                        }
                    })
                    .collect_view()}
            </fieldset>
            <h2>"O que aparece no início"</h2>
            <ul>
                <For each=linhas key=|l| *l let((tipo, visivel))>
                    <li>
                        <label>
                            <input
                                type="checkbox"
                                prop:checked=visivel
                                disabled=ocupado
                                on:click=move |ev| {
                                    ev.prevent_default();
                                    ajustar(Painel::alternar, tipo)
                                }
                            />
                            {tipo.nome()}
                        </label>
                        {visivel
                            .then(|| {
                                view! {
                                    <button
                                        class="leve"
                                        aria-label=format!("Subir {}", tipo.nome())
                                        disabled=ocupado
                                        on:click=move |_| ajustar(Painel::subir, tipo)
                                    >
                                        "Subir"
                                    </button>
                                }
                            })}
                    </li>
                </For>
            </ul>
            <div class="botoes">
                <button class="leve" disabled=ocupado on:click=move |_| voltar("desfazer")>
                    "Desfazer"
                </button>
                <button class="leve" disabled=ocupado on:click=move |_| voltar("padrao")>
                    "Voltar ao padrão"
                </button>
            </div>
            <p class="suave">"O aviso de app com problema aparece sempre."</p>
        </section>
    }
}
