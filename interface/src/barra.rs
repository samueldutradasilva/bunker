//! O movimento da barra de baixo: com o mouse, o botão sob ele cresce e os
//! vizinhos crescem um pouco menos. Aqui só se mede a distância; o tamanho e a
//! suavidade estão no CSS, que lê `--perto`, de 0 a 1.

use leptos::ev::PointerEvent;
use leptos::html::Nav;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos::web_sys::HtmlElement;

/// A que distância do mouse um botão para de crescer, em larguras de botão.
const ALCANCE: f64 = 1.8;

/// Onde fica o meio de cada botão com a barra parada, e a largura da janela em
/// que isso foi medido. Medir com ela em movimento faria os botões tremerem.
pub type Medidas = StoredValue<Option<(f64, Vec<f64>)>>;

fn botoes(barra: NodeRef<Nav>) -> Vec<HtmlElement> {
    let Some(barra) = barra.get_untracked() else {
        return Vec::new();
    };
    let filhos = barra.children();
    (0..filhos.length())
        .filter_map(|i| filhos.item(i)?.dyn_into().ok())
        .collect()
}

pub fn mover(ev: &PointerEvent, barra: NodeRef<Nav>, medidas: Medidas) {
    // No toque não há aproximação: o dedo já chega apertando.
    if ev.pointer_type() != "mouse" {
        return;
    }
    let botoes = botoes(barra);
    let largura = document().body().map_or(0, |b| b.client_width()).into();
    if medidas.with_value(|m| m.as_ref().is_none_or(|(l, _)| *l != largura)) {
        parar(barra);
        let meios = botoes
            .iter()
            .map(|b| f64::from(b.offset_left()) + f64::from(b.offset_width()) / 2.0)
            .collect();
        medidas.set_value(Some((largura, meios)));
    }
    let Some(barra) = barra.get_untracked() else {
        return;
    };
    medidas.with_value(|m| {
        let Some((_, meios)) = m else { return };
        let (Some(primeiro), Some(ultimo)) = (meios.first(), meios.last()) else {
            return;
        };
        // A barra cresce para os dois lados, então o centro dela não sai do lugar.
        let r = barra.get_bounding_client_rect();
        let mouse = f64::from(ev.client_x()) - (r.left() + r.width() / 2.0);
        let centro = f64::midpoint(*primeiro, *ultimo);
        let passo = (ultimo - primeiro) / (meios.len().max(2) - 1) as f64;
        for (botao, meio) in botoes.iter().zip(meios) {
            let longe = ((mouse - (meio - centro)) / (passo * ALCANCE))
                .abs()
                .min(1.0);
            // Meia onda: sobe e desce sem quina.
            let perto = f64::midpoint((longe * std::f64::consts::PI).cos(), 1.0);
            let _ = botao
                .style()
                .set_property("--perto", &format!("{perto:.3}"));
        }
    });
}

pub fn parar(barra: NodeRef<Nav>) {
    for botao in botoes(barra) {
        let _ = botao.style().remove_property("--perto");
    }
}
