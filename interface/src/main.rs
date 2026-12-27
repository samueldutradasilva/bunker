//! Interface web do Bunker, em Leptos (decisão 0002).
//!
//! Duas ideias bastam para ler este arquivo:
//! - um **sinal** (`RwSignal`) guarda um valor; quando ele muda, só os
//!   pedaços da tela que o leram são redesenhados;
//! - um **componente** é uma função que devolve um pedaço de tela, escrito
//!   com `view!`, que lembra HTML.

mod api;
mod barra;
mod blocos;
mod fundo;
mod icones;
mod inicio;
mod instalar;
mod log;
mod maquinas;
mod tema;
mod virtuais;

use api::Falha;
use blocos::Arrumar;
use bunker_core::api::{AppInstalado, Operacao, Recursos};
use bunker_core::painel::{Fundo, Painel, TipoDeBloco};
use fundo::Desenho;
use icones::{IconeDoApp, Traco};
use inicio::Inicio;
use instalar::{Andamento, Catalogo, Confirmar, Remover};
use leptos::prelude::*;
use leptos::task::spawn_local;
use log::{Log, TextoDoLog};
use maquinas::{EstadoDasMaquinas, Maquinas};
use tema::EscolherTema;

#[derive(Clone, Copy, PartialEq)]
enum Tela {
    Abrindo,
    Entrar,
    Painel,
}

fn main() {
    leptos::mount::mount_to_body(Interface);
}

#[component]
fn Interface() -> impl IntoView {
    tema::preparar();
    let tela = RwSignal::new(Tela::Abrindo);
    let apps = RwSignal::new(Vec::<AppInstalado>::new());
    let operacoes = RwSignal::new(Vec::<Operacao>::new());
    let recursos = RwSignal::new(None::<Recursos>);
    let painel = RwSignal::new(Painel::default());
    let aviso = RwSignal::new(None::<String>);

    // Busca os apps. É também como a página descobre se há sessão.
    let atualizar = move || async move {
        // As operações antes dos apps: uma instalação que acaba entre os dois
        // pedidos aparece duas vezes por um instante, em vez de sumir.
        if let Ok(o) = api::operacoes().await
            && operacoes.with_untracked(|a| *a != o)
        {
            operacoes.set(o);
        }
        match api::apps().await {
            Ok(lista) => {
                // Só avisa a tela quando algo mudou de verdade.
                if apps.with_untracked(|a| *a != lista) {
                    apps.set(lista);
                }
                aviso.set(None);
                // O painel vem antes de aparecer, para os blocos não pularem.
                if tela.get_untracked() != Tela::Painel
                    && let Ok(p) = api::painel().await
                {
                    painel.set(p);
                }
                tela.set(Tela::Painel);
                let sem_medidas = painel.with_untracked(|p| {
                    p.blocos()
                        .iter()
                        .all(|b| matches!(b.tipo, TipoDeBloco::Apps | TipoDeBloco::Maquinas))
                });
                if !sem_medidas {
                    recursos.set(api::recursos().await.ok());
                }
            }
            Err(Falha::SemSessao) => {
                apps.set(vec![]);
                tela.set(Tela::Entrar);
            }
            Err(Falha::Mensagem(m)) => {
                aviso.set(Some(m));
                if tela.get_untracked() == Tela::Abrindo {
                    tela.set(Tela::Painel);
                }
            }
        }
    };
    spawn_local(async move {
        loop {
            // No login não há o que buscar, e aba escondida não gasta rede.
            let parada = tela.get_untracked() == Tela::Entrar || document().hidden();
            if !parada {
                atualizar().await;
            }
            gloo_timers::future::TimeoutFuture::new(5_000).await;
        }
    });

    let ao_entrar = Callback::new(move |()| spawn_local(atualizar()));
    // O sinal avisa até quando recebe o mesmo valor; o `Memo` só quando muda.
    // Sem ele, a página seria refeita a cada busca e fecharia o que está aberto.
    let mostrada = Memo::new(move |_| tela.get());
    move || match mostrada.get() {
        Tela::Abrindo => view! { <p class="abrindo">"Abrindo o Bunker…"</p> }.into_any(),
        Tela::Entrar => view! { <Entrar ao_entrar /> }.into_any(),
        Tela::Painel => {
            view! { <PainelDoServidor apps operacoes recursos painel aviso tela mudou=ao_entrar /> }
                .into_any()
        }
    }
}

#[component]
fn Entrar(ao_entrar: Callback<()>) -> impl IntoView {
    let senha = RwSignal::new(String::new());
    let erro = RwSignal::new(None::<String>);
    let ocupado = RwSignal::new(false);
    let enviar = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default(); // sem isto, o navegador recarregaria a página
        if ocupado.get_untracked() {
            return;
        }
        ocupado.set(true);
        spawn_local(async move {
            let r = api::entrar(senha.get_untracked()).await;
            ocupado.set(false);
            senha.set(String::new());
            match r {
                Ok(()) => ao_entrar.run(()),
                Err(Falha::Mensagem(m)) => erro.set(Some(m)),
                Err(Falha::SemSessao) => erro.set(Some("Não consegui entrar.".into())),
            }
        });
    };
    view! {
        <Desenho fundo=Fundo::default() />
        <main class="vidro entrar">
            <h1>"Bunker"</h1>
            <form on:submit=enviar>
                <label for="senha">"Senha"</label>
                <input id="senha" type="password" autocomplete="current-password" required bind:value=senha />
                <button type="submit" disabled=ocupado>
                    {move || if ocupado.get() { "Entrando…" } else { "Entrar" }}
                </button>
            </form>
            <p class="erro" role="alert">{erro}</p>
        </main>
    }
}

#[component]
fn PainelDoServidor(
    apps: RwSignal<Vec<AppInstalado>>,
    operacoes: RwSignal<Vec<Operacao>>,
    recursos: RwSignal<Option<Recursos>>,
    painel: RwSignal<Painel>,
    aviso: RwSignal<Option<String>>,
    tela: RwSignal<Tela>,
    mudou: Callback<()>,
) -> impl IntoView {
    let sair = move |_| {
        spawn_local(async move {
            match api::sair().await {
                Err(Falha::Mensagem(m)) => aviso.set(Some(m)),
                _ => tela.set(Tela::Entrar),
            }
        })
    };
    // Fica no topo e nenhum ajuste de tela esconde (decisão 0012).
    let com_problema = move || {
        let nomes: Vec<String> = apps.with(|a| {
            a.iter()
                .filter(|a| a.estado == "com-problema")
                .map(|a| a.nome.clone())
                .collect()
        });
        (!nomes.is_empty()).then(|| view! { <p class="problema" role="alert">{format!("Com problema: {}", nomes.join(", "))}</p> })
    };
    let secao = RwSignal::new(Secao::do_endereco());
    let ouvinte = window_event_listener(leptos::ev::hashchange, move |_| {
        aviso.set(None);
        secao.set(Secao::do_endereco());
        window().scroll_to_with_x_and_y(0.0, 0.0);
    });
    on_cleanup(move || ouvinte.remove());
    let fundo = Memo::new(move |_| painel.with(Painel::fundo));
    let maquinas = EstadoDasMaquinas::new(tela);
    let log = Log::new(mudou);
    let conteudo = move || match secao.get() {
        Secao::Inicio => {
            view! { <Inicio apps operacoes recursos painel aviso maquinas log mudou /> }.into_any()
        }
        Secao::Instalar => view! {
            <section class="vidro pagina">
                <h1>"Instalar um app"</h1>
                <Catalogo apps operacoes mudou aviso />
            </section>
        }
        .into_any(),
        Secao::Maquinas => view! {
            <section class="vidro pagina">
                <h1>"Máquinas virtuais"</h1>
                <Maquinas estado=maquinas />
            </section>
        }
        .into_any(),
        Secao::Ajustes => view! {
            <section class="vidro pagina">
                <h1>"Ajustes"</h1>
                <EscolherTema />
                <Arrumar painel aviso tela />
                <h2>"Sessão"</h2>
                <div class="botoes">
                    <button class="leve" on:click=sair>
                        "Sair"
                    </button>
                </div>
            </section>
        }
        .into_any(),
    };
    let barra = NodeRef::new();
    let medidas = StoredValue::new(None);
    view! {
        {move || view! { <Desenho fundo=fundo.get() /> }}
        <main class="casca">
            {com_problema}
            <p class="erro geral" role="alert">{aviso}</p>
            {conteudo}
        </main>
        <nav
            class="barra"
            aria-label="Principal"
            node_ref=barra
            on:pointermove=move |ev| barra::mover(&ev, barra, medidas)
            on:pointerleave=move |_| barra::parar(barra)
        >
            {Secao::TODAS
                .map(|s| {
                    let (nome, traco) = s.nome_e_traco();
                    view! {
                        <a
                            href=format!("#{}", s.endereco())
                            aria-current=move || (secao.get() == s).then_some("page")
                        >
                            <Traco d=traco />
                            {nome}
                        </a>
                    }
                })
                .collect_view()}
        </nav>
    }
}

/// As partes da interface. Cada uma tem um endereço (`#instalar`), para o
/// botão de voltar do celular funcionar.
#[derive(Clone, Copy, PartialEq)]
enum Secao {
    Inicio,
    Instalar,
    Maquinas,
    Ajustes,
}

impl Secao {
    const TODAS: [Self; 4] = [Self::Inicio, Self::Instalar, Self::Maquinas, Self::Ajustes];

    fn endereco(self) -> &'static str {
        match self {
            Self::Inicio => "inicio",
            Self::Instalar => "instalar",
            Self::Maquinas => "maquinas",
            Self::Ajustes => "ajustes",
        }
    }

    fn nome_e_traco(self) -> (&'static str, &'static str) {
        match self {
            Self::Inicio => ("Início", icones::INICIO),
            Self::Instalar => ("Instalar", icones::INSTALAR),
            Self::Maquinas => ("Máquinas", icones::MAQUINAS),
            Self::Ajustes => ("Ajustes", icones::AJUSTES),
        }
    }

    /// Endereço desconhecido é o início.
    fn do_endereco() -> Self {
        let hash = location().hash().unwrap_or_default();
        Self::TODAS
            .into_iter()
            .find(|s| hash.strip_prefix('#') == Some(s.endereco()))
            .unwrap_or(Self::Inicio)
    }
}

pub fn nome_do_estado(estado: &str) -> &'static str {
    match estado {
        "rodando" => "Rodando",
        "parado" => "Parado",
        "com-problema" => "Com problema",
        "em-operacao" => "Em operação",
        _ => "Estado desconhecido",
    }
}

#[component]
pub fn Cartao(
    app: AppInstalado,
    operacoes: RwSignal<Vec<Operacao>>,
    log: Log,
    mudou: Callback<()>,
    aviso: RwSignal<Option<String>>,
) -> impl IntoView {
    let fazendo = RwSignal::new(None::<&'static str>);
    let id = app.id.clone();
    let operacao = Memo::new(move |_| operacoes.with(|o| o.iter().find(|o| o.app == id).cloned()));
    let andando = move || operacao.with(|o| o.as_ref().is_some_and(|o| o.erro.is_none()));
    let em_operacao = app.estado == "em-operacao";
    let ocupado = move || em_operacao || andando();
    let botao = |acao: &'static str, rotulo: &'static str| {
        let id = app.id.clone();
        let clicar = move |_| {
            let id = id.clone();
            fazendo.set(Some(rotulo));
            spawn_local(async move {
                let r = api::agir(&id, acao).await;
                // O cartão pode ter sido refeito enquanto a ação rodava.
                fazendo.try_set(None);
                mudou.run(());
                if let Err(Falha::Mensagem(m)) = r {
                    aviso.set(Some(m));
                }
            });
        };
        let nome = format!("{rotulo} {}", app.id);
        view! {
            <button class="leve" aria-label=nome disabled=move || ocupado() || fazendo.get().is_some() on:click=clicar>
                {rotulo}
            </button>
        }
    };
    let botoes = if app.estado == "parado" {
        view! { {botao("iniciar", "Iniciar")} }.into_any()
    } else {
        view! { {botao("reiniciar", "Reiniciar")} {botao("parar", "Parar")} }.into_any()
    };
    let perguntando = RwSignal::new(false);
    let atualizar = app.versao_disponivel.clone().map(|versao| {
        let (id, permissoes) = (app.id.clone(), app.permissoes_novas.clone());
        let nome = format!("Atualizar {id}");
        view! {
            <Show
                when=move || perguntando.get()
                fallback=move || {
                    view! {
                        <div class="botoes">
                            <button
                                aria-label=nome.clone()
                                disabled=ocupado
                                on:click=move |_| perguntando.set(true)
                            >
                                {format!("Atualizar para {versao}")}
                            </button>
                        </div>
                    }
                }
            >
                <Confirmar
                    id=id.clone()
                    acao="atualizar"
                    permissoes=permissoes.clone()
                    aberto=perguntando
                    mudou
                    aviso
                />
            </Show>
        }
    });
    let removendo = RwSignal::new(false);
    let id_do_log = StoredValue::new(app.id.clone());
    let log_aberto = move || id_do_log.with_value(|id| log.aberto(id));
    // App removido não tem log para buscar.
    let fechar_log = Callback::new(move |()| {
        if untrack(log_aberto) {
            id_do_log.with_value(|id| log.alternar(id));
        }
    });
    // Só vira link o que é mesmo um endereço HTTPS.
    let endereco = app.endereco.clone().filter(|e| e.starts_with("https://"));
    view! {
        <li class="cartao" data-app=app.id.clone()>
            <div class="topo">
                <IconeDoApp id=app.id.clone() />
                <strong>{app.nome.clone()}</strong>
                <span class=format!("estado {}", app.estado)>{nome_do_estado(&app.estado)}</span>
            </div>
            <p class="suave">
                "Versão " {app.versao.clone()}
            </p>
            {endereco.map(|e| view! { <a href=e.clone() target="_blank" rel="noopener noreferrer">{e.clone()}</a> })}
            {app.aviso.clone().map(|a| view! { <p class="suave">{a}</p> })}
            {app.motivo.clone().map(|m| view! { <pre>{m}</pre> })}
            {move || operacao.get().map(|o| view! { <Andamento operacao=o mudou /> })}
            {atualizar}
            <div class="botoes">
                {botoes}
                <button
                    class="leve"
                    aria-label=format!("Log de {}", app.id)
                    aria-expanded=move || log_aberto().to_string()
                    on:click=move |_| id_do_log.with_value(|id| log.alternar(id))
                >
                    {move || if log_aberto() { "Fechar log" } else { "Log" }}
                </button>
                <button
                    class="leve"
                    aria-label=format!("Remover {}", app.id)
                    aria-expanded=move || removendo.get().to_string()
                    disabled=ocupado
                    on:click=move |_| removendo.update(|r| *r = !*r)
                >
                    "Remover"
                </button>
            </div>
            <Show when=move || removendo.get()>
                <Remover id=id_do_log.get_value() aberto=removendo ao_pedir=fechar_log mudou aviso />
            </Show>
            <Show when=log_aberto>
                <TextoDoLog log id=id_do_log.get_value() />
            </Show>
            <p class="suave" role="status">{move || fazendo.get().map(|f| format!("{f}…"))}</p>
        </li>
    }
}
