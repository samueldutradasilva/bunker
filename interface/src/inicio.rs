//! A tela inicial: relógio, uso do servidor, busca e os atalhos. Tocar num
//! atalho abre o app; os três pontos abrem a folha com tudo o que dá para
//! fazer com ele.

use crate::blocos::Medida;
use crate::icones::{self, IconeDaMaquina, IconeDoApp, Traco};
use crate::instalar::Andamento;
use crate::log::Log;
use crate::maquinas::EstadoDasMaquinas;
use crate::virtuais::{self, Maquina};
use crate::{Cartao, nome_do_estado};
use bunker_core::api::{AppInstalado, EstadoDaMaquina, Operacao, Recursos, TipoDeOperacao};
use bunker_core::painel::{Painel, TipoDeBloco};
use leptos::prelude::*;

/// De quem é a folha aberta.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Alvo {
    App(String),
    Maquina(String),
}

impl Alvo {
    fn nome(&self) -> &str {
        match self {
            Self::App(n) | Self::Maquina(n) => n,
        }
    }
}

/// O fundo: um céu, um sol e quatro morros. As cores estão no CSS e seguem o
/// modo claro ou escuro do aparelho.
#[component]
pub fn Fundo() -> impl IntoView {
    view! {
        <div class="fundo" aria-hidden="true">
            <span class="sol"></span>
            <svg viewBox="0 0 1280 400" preserveAspectRatio="none">
                <path d="M0 100C256 140 410 60 666 100S1088 140 1280 84V400H0Z" />
                <path d="M0 175C256 135 410 215 666 175S1088 135 1280 191V400H0Z" />
                <path d="M0 250C256 290 410 210 666 250S1088 290 1280 234V400H0Z" />
                <path d="M0 325C256 285 410 365 666 325S1088 285 1280 341V400H0Z" />
            </svg>
        </div>
    }
}

#[component]
fn Relogio() -> impl IntoView {
    const DIAS: [&str; 7] = [
        "domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado",
    ];
    const MESES: [&str; 12] = [
        "janeiro",
        "fevereiro",
        "março",
        "abril",
        "maio",
        "junho",
        "julho",
        "agosto",
        "setembro",
        "outubro",
        "novembro",
        "dezembro",
    ];
    let ler = || {
        let d = js_sys::Date::new_0();
        (
            format!("{:02}:{:02}", d.get_hours(), d.get_minutes()),
            format!(
                "{}, {} de {}",
                DIAS[d.get_day() as usize % 7],
                d.get_date(),
                MESES[d.get_month() as usize % 12]
            ),
        )
    };
    let agora = RwSignal::new(ler());
    leptos::task::spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(5_000).await;
            // `None`: a tela inicial foi embora.
            match agora.try_with_untracked(|a| *a != ler()) {
                None => return,
                Some(true) => agora.set(ler()),
                Some(false) => {}
            }
        }
    });
    view! {
        <div class="vidro relogio">
            <p class="hora">{move || agora.get().0}</p>
            <p class="suave">{move || agora.get().1}</p>
        </div>
    }
}

fn estado_da_maquina(e: EstadoDaMaquina) -> (&'static str, &'static str) {
    match e {
        EstadoDaMaquina::Ligada => ("Ligada", "rodando"),
        EstadoDaMaquina::Desligando => ("Desligando", ""),
        EstadoDaMaquina::Desligada => ("Desligada", ""),
        EstadoDaMaquina::Pausada => ("Pausada", "com-problema"),
        EstadoDaMaquina::Desconhecido => ("Estado desconhecido", ""),
    }
}

#[component]
pub fn Inicio(
    apps: RwSignal<Vec<AppInstalado>>,
    operacoes: RwSignal<Vec<Operacao>>,
    recursos: RwSignal<Option<Recursos>>,
    painel: RwSignal<Painel>,
    aviso: RwSignal<Option<String>>,
    maquinas: EstadoDasMaquinas,
    log: Log,
    mudou: Callback<()>,
) -> impl IntoView {
    let busca = RwSignal::new(String::new());
    let folha = RwSignal::new(None::<Alvo>);
    let medidas = move || {
        painel.with(|p| {
            let tipos = p.blocos().iter().map(|b| b.tipo);
            tipos
                .filter(|t| !matches!(t, TipoDeBloco::Apps | TipoDeBloco::Maquinas))
                .collect::<Vec<_>>()
        })
    };
    // Apps e máquinas, na ordem que o dono escolheu no painel.
    let todos = Memo::new(move |_| {
        let mut alvos = Vec::new();
        for tipo in painel.with(|p| p.blocos().iter().map(|b| b.tipo).collect::<Vec<_>>()) {
            match tipo {
                TipoDeBloco::Apps => {
                    apps.with(|a| alvos.extend(a.iter().map(|a| Alvo::App(a.id.clone()))));
                }
                TipoDeBloco::Maquinas => maquinas.pedidos.lista.with(|l| {
                    let m = l.iter().flat_map(|l| &l.maquinas);
                    alvos.extend(m.map(|m| Alvo::Maquina(m.nome.clone())));
                }),
                _ => {}
            }
        }
        alvos
    });
    let achados = move || {
        let procura = busca.with(|b| b.trim().to_lowercase());
        let mut a = todos.get();
        a.retain(|a| nome_de(a, apps).to_lowercase().contains(&procura));
        a
    };
    // Operação de app que não está na lista de instalados: um que chega, ou
    // um que saiu e deixou um erro (os dados não puderam ser apagados).
    let chegando = move || {
        let mut o = operacoes.get();
        o.retain(|o| {
            let saiu_bem = o.tipo == TipoDeOperacao::Remover && o.erro.is_none();
            !saiu_bem && apps.with(|a| a.iter().all(|a| a.id != o.app))
        });
        o
    };
    view! {
        <div class="inicio">
            <Show when=move || !medidas().is_empty()>
                <aside>
                    <Relogio />
                    <div class="vidro medidas">
                        <For each=medidas key=|t| *t let:tipo>
                            <section class="medida" aria-label=tipo.nome()>
                                <h2>{tipo.nome()}</h2>
                                <Medida tipo recursos />
                            </section>
                        </For>
                    </div>
                </aside>
            </Show>
            <div class="centro">
                <label class="vidro busca">
                    <Traco d=icones::BUSCA />
                    <input
                        type="search"
                        aria-label="Buscar"
                        placeholder="Buscar apps e máquinas"
                        autocomplete="off"
                        spellcheck="false"
                        bind:value=busca
                    />
                </label>
                <h1>"Seus apps e máquinas"</h1>
                <Show when=move || todos.with(Vec::is_empty) && chegando().is_empty() && aviso.with(Option::is_none)>
                    <p>
                        "Nada por aqui ainda. " <a href="#instalar">"Instale um app"</a> " ou "
                        <a href="#maquinas">"crie uma máquina"</a> "."
                    </p>
                </Show>
                <Show when=move || !todos.with(Vec::is_empty) && achados().is_empty()>
                    <p>"Nada com esse nome."</p>
                </Show>
                <ul class="atalhos" aria-label="Atalhos">
                    <For each=chegando key=|o| format!("{o:?}") let:o>
                        {
                            let id = o.app.clone();
                            view! {
                                <li class="cartao chegando" data-app=id.clone()>
                                    <IconeDoApp id=id.clone() />
                                    <strong>{id.clone()}</strong>
                                    <Andamento operacao=o mudou />
                                </li>
                            }
                        }
                    </For>
                    <For each=achados key=Clone::clone let:alvo>
                        <Atalho alvo apps operacoes maquinas folha />
                    </For>
                </ul>
            </div>
        </div>
        <Show when=move || folha.with(Option::is_some)>
            <Folha folha apps operacoes maquinas log mudou aviso />
        </Show>
    }
}

/// O nome para mostrar: o do catálogo, num app; o que o dono deu, na máquina.
fn nome_de(alvo: &Alvo, apps: RwSignal<Vec<AppInstalado>>) -> String {
    apps.with(|a| {
        let app = a.iter().find(|a| *alvo == Alvo::App(a.id.clone()));
        app.map_or(alvo.nome(), |a| &a.nome).to_string()
    })
}

#[component]
fn Atalho(
    alvo: Alvo,
    apps: RwSignal<Vec<AppInstalado>>,
    operacoes: RwSignal<Vec<Operacao>>,
    maquinas: EstadoDasMaquinas,
    folha: RwSignal<Option<Alvo>>,
) -> impl IntoView {
    let nome = untrack(|| nome_de(&alvo, apps));
    let id = alvo.nome().to_string();
    // Para onde o toque leva (`None`: abre a folha), o estado e a cor dele.
    let dados = Memo::new({
        let alvo = alvo.clone();
        move |_| match &alvo {
            Alvo::App(id) => {
                let andando =
                    operacoes.with(|o| o.iter().any(|o| o.app == *id && o.erro.is_none()));
                apps.with(|a| {
                    let a = a.iter().find(|a| a.id == *id)?;
                    // Só vira link o que é mesmo um endereço HTTPS.
                    let destino = a.endereco.clone().filter(|e| e.starts_with("https://"));
                    let (texto, cor) = if andando {
                        ("Em operação", "")
                    } else {
                        (nome_do_estado(&a.estado), a.estado.as_str())
                    };
                    let nova = a.versao_disponivel.is_some();
                    Some((destino, texto, cor.to_string(), nova))
                })
            }
            Alvo::Maquina(nome) => virtuais::achar(maquinas.pedidos, nome).map(|m| {
                let (texto, cor) = estado_da_maquina(m.estado);
                let ligada = m.estado == EstadoDaMaquina::Ligada;
                let destino = ligada.then(|| format!("/tela.html#{}", m.nome));
                (destino, texto, cor.to_string(), false)
            }),
        }
    });
    let abrir_folha = {
        let alvo = alvo.clone();
        move |_| folha.set(Some(alvo.clone()))
    };
    let miolo = {
        let (alvo, nome) = (alvo.clone(), nome.clone());
        move |texto: &'static str, cor: String, nova: bool| {
            let icone = match &alvo {
                Alvo::App(id) => view! { <IconeDoApp id=id.clone() /> }.into_any(),
                Alvo::Maquina(_) => view! { <IconeDaMaquina /> }.into_any(),
            };
            view! {
                {icone}
                <strong>{nome.clone()}</strong>
                <span class=format!("ponto {cor}")>{texto}</span>
                {nova.then(|| view! { <span class="nova">"Há versão nova"</span> })}
            }
        }
    };
    let toque = {
        let abrir_folha = abrir_folha.clone();
        move || {
            dados
                .get()
                .map(|(destino, texto, cor, nova)| match destino {
                    Some(d) => view! {
                        <a class="toque" href=d target="_blank" rel="noopener noreferrer">
                            {miolo(texto, cor, nova)}
                        </a>
                    }
                    .into_any(),
                    None => view! {
                        <button class="toque" on:click=abrir_folha.clone()>
                            {miolo(texto, cor, nova)}
                        </button>
                    }
                    .into_any(),
                })
        }
    };
    view! {
        <li class="vidro atalho" data-atalho=id>
            {toque}
            <button class="mais" aria-label=format!("Opções de {nome}") on:click=abrir_folha>
                <Traco d=icones::OPCOES />
            </button>
        </li>
    }
}

/// Tudo sobre um app ou uma máquina, por cima da tela inicial.
#[component]
fn Folha(
    folha: RwSignal<Option<Alvo>>,
    apps: RwSignal<Vec<AppInstalado>>,
    operacoes: RwSignal<Vec<Operacao>>,
    maquinas: EstadoDasMaquinas,
    log: Log,
    mudou: Callback<()>,
    aviso: RwSignal<Option<String>>,
) -> impl IntoView {
    let caixa = NodeRef::<leptos::html::Dialog>::new();
    let alvo = folha
        .get_untracked()
        .expect("a folha só existe com um alvo");
    let nome = alvo.nome().to_string();
    let titulo = untrack(|| nome_de(&alvo, apps));
    // `showModal` prende o teclado na folha e fecha com Esc.
    caixa.on_load(|c| {
        request_animation_frame(move || {
            let _ = c.show_modal();
        });
    });
    let fechar = Callback::new({
        let nome = nome.clone();
        move |()| {
            if log.aberto_agora(&nome) {
                log.alternar(&nome);
            }
            aviso.set(None);
            maquinas.pedidos.erro.set(None);
            folha.set(None);
        }
    });
    // O fundo escuro faz parte do `dialog`; o conteúdo está num elemento dentro.
    let fora = move |ev: leptos::ev::MouseEvent| {
        let no_fundo = caixa
            .get_untracked()
            .is_some_and(|c| ev.target().as_ref() == Some(c.as_ref()));
        if no_fundo {
            fechar.run(());
        }
    };
    // Removido: não há mais nada para mostrar aqui.
    let existe = {
        let alvo = alvo.clone();
        Memo::new(move |_| match &alvo {
            Alvo::App(id) => apps.with(|a| a.iter().any(|a| a.id == *id)),
            Alvo::Maquina(n) => virtuais::achar(maquinas.pedidos, n).is_some(),
        })
    };
    Effect::new(move |_| {
        if !existe.get() {
            fechar.run(());
        }
    });
    let conteudo = match alvo {
        Alvo::App(id) => {
            let app = Memo::new(move |_| apps.with(|a| a.iter().find(|a| a.id == id).cloned()));
            view! {
                {move || app.get().map(|app| view! { <Cartao app operacoes log mudou aviso /> })}
            }
            .into_any()
        }
        Alvo::Maquina(nome) => view! { <Maquina nome p=maquinas.pedidos /> }.into_any(),
    };
    let titulo = format!("Opções de {titulo}");
    view! {
        <dialog class="folha" node_ref=caixa aria-label=titulo on:click=fora on:close=move |_| fechar.run(())>
            <div class="miolo">
                <button class="fechar" aria-label="Fechar" on:click=move |_| fechar.run(())>
                    <Traco d=icones::FECHAR />
                </button>
                <p class="erro" role="alert">{aviso}</p>
                <p class="erro" role="alert">{maquinas.pedidos.erro}</p>
                <ul>{conteudo}</ul>
            </div>
        </dialog>
    }
}
