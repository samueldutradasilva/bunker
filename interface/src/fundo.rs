//! Os fundos da tela: fotos ou desenhos. Cada desenho é um céu, um sol e quatro camadas; as cores
//! estão no CSS (`.fundo-mar`…) e seguem o modo claro ou escuro.

use bunker_core::painel::Fundo;
use leptos::prelude::*;

/// As quatro camadas, de trás para a frente, numa caixa de 1280 por 400.
fn camadas(fundo: Fundo) -> &'static [&'static str] {
    match fundo {
        Fundo::Morros => &[
            "M0 100C256 140 410 60 666 100S1088 140 1280 84V400H0Z",
            "M0 175C256 135 410 215 666 175S1088 135 1280 191V400H0Z",
            "M0 250C256 290 410 210 666 250S1088 290 1280 234V400H0Z",
            "M0 325C256 285 410 365 666 325S1088 285 1280 341V400H0Z",
        ],
        // Horizonte reto e ondas cada vez mais largas.
        Fundo::Mar => &[
            "M0 110H1280V400H0Z",
            "M0 180Q80 160 160 180T320 180T480 180T640 180T800 180T960 180T1120 180T1280 180V400H0Z",
            "M0 250Q107 222 213 250T427 250T640 250T853 250T1067 250T1280 250V400H0Z",
            "M0 325Q160 288 320 325T640 325T960 325T1280 325V400H0Z",
        ],
        Fundo::Montanhas => &[
            "M0 150L150 60L270 130L440 10L610 140L760 50L930 150L1080 40L1280 140V400H0Z",
            "M0 230L200 130L360 220L560 110L740 230L960 130L1130 220L1280 160V400H0Z",
            "M0 260L170 300L400 200L620 300L860 210L1060 300L1280 230V400H0Z",
            "M0 350L260 300L520 360L800 300L1040 355L1280 310V400H0Z",
        ],
        // Cristas compridas, com um lado íngreme.
        Fundo::Dunas => &[
            "M0 150C300 150 480 40 700 60C860 75 900 150 1280 130V400H0Z",
            "M0 160C160 130 300 130 420 210C640 240 900 120 1280 210V400H0Z",
            "M0 270C300 300 560 180 780 210C940 230 980 290 1280 270V400H0Z",
            "M0 300C200 280 360 290 480 350C760 370 1000 300 1280 340V400H0Z",
        ],
        Fundo::Liso
        | Fundo::MorrosFoto
        | Fundo::MarFoto
        | Fundo::MontanhasFoto
        | Fundo::DunasFoto => &[],
    }
}

/// A foto ou o desenho. Preenche o elemento em que está: a tela toda ou a miniatura.
#[component]
pub fn Desenho(fundo: Fundo) -> impl IntoView {
    if let Some(foto) = fundo.foto() {
        let tema = crate::tema::atual();
        return view! {
            <picture class=format!("desenho foto fundo-{}", fundo.nome()) aria-hidden="true">
                <source
                    media=move || tema.get().quando_escuro()
                    srcset=format!("/fundo-{foto}-noite.webp")
                />
                <img src=format!("/fundo-{foto}.webp") alt="" />
            </picture>
        }
        .into_any();
    }
    let camadas = camadas(fundo);
    view! {
        <div class=format!("desenho fundo-{}", fundo.nome()) aria-hidden="true">
            {(!camadas.is_empty())
                .then(|| {
                    view! {
                        <span class="sol"></span>
                        <svg viewBox="0 0 1280 400" preserveAspectRatio="none">
                            {camadas.iter().map(|d| view! { <path d=*d /> }).collect_view()}
                        </svg>
                    }
                })}
        </div>
    }
    .into_any()
}
