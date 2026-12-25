//! Interface web do Bunker, em Leptos (decisão 0002).
//!
//! Duas ideias bastam para ler este arquivo:
//! - um **sinal** (`RwSignal`) guarda um valor; quando ele muda, só os
//!   pedaços da tela que o leram são redesenhados;
//! - um **componente** é uma função que devolve um pedaço de tela, escrito
//!   com `view!`, que lembra HTML.

mod api;
mod blocos;
mod instalar;
mod log;
mod maquinas;
mod virtuais;

use api::Falha;
use blocos::{Arrumar, Medida};
use bunker_core::api::TipoDeOperacao;
use bunker_core::api::{AppInstalado, Operacao, Recursos};
use bunker_core::painel::{Painel, TipoDeBloco};
use instalar::{Andamento, Catalogo, Confirmar, Remover};
use leptos::prelude::*;
use leptos::task::spawn_local;
use log::{Log, TextoDoLog};
use maquinas::Maquinas;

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
        <main class="entrar">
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
                .map(|a| a.id.clone())
                .collect()
        });
        (!nomes.is_empty()).then(|| view! { <p class="problema" role="alert">{format!("Com problema: {}", nomes.join(", "))}</p> })
    };
    let arrumando = RwSignal::new(false);
    let bloco = move |tipo| match tipo {
        TipoDeBloco::Apps => view! { <Apps apps operacoes mudou aviso /> }.into_any(),
        TipoDeBloco::Maquinas => view! { <Maquinas tela /> }.into_any(),
        medida => view! { <Medida tipo=medida recursos /> }.into_any(),
    };
    view! {
        <header>
            <h1>"Bunker"</h1>
            <div class="botoes">
                <button
                    class="leve"
                    aria-expanded=move || arrumando.get().to_string()
                    on:click=move |_| arrumando.update(|a| *a = !*a)
                >
                    "Arrumar painel"
                </button>
                <button class="leve" on:click=sair>
                    "Sair"
                </button>
            </div>
        </header>
        <main>
            <p class="erro" role="alert">{aviso}</p>
            {com_problema}
            <Show when=move || arrumando.get()>
                <Arrumar painel aviso tela />
            </Show>
            <Show when=move || painel.with(|p| p.blocos().is_empty())>
                <p class="suave">"O painel está vazio. Escolha o que mostrar em “Arrumar painel”."</p>
            </Show>
            <div class="painel">
                <For
                    each=move || painel.with(|p| p.blocos().to_vec())
                    key=|b| (b.tipo, b.largo)
                    let:b
                >
                    <section class="bloco" class:largo=b.largo aria-label=b.tipo.nome()>
                        <h2>{b.tipo.nome()}</h2>
                        {bloco(b.tipo)}
                    </section>
                </For>
            </div>
        </main>
    }
}

#[component]
fn Apps(
    apps: RwSignal<Vec<AppInstalado>>,
    operacoes: RwSignal<Vec<Operacao>>,
    mudou: Callback<()>,
    aviso: RwSignal<Option<String>>,
) -> impl IntoView {
    let log = Log::new(mudou);
    let vazio =
        move || apps.with(Vec::is_empty) && operacoes.with(Vec::is_empty) && aviso.get().is_none();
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
        <Show when=vazio>
            <p class="suave">"Nenhum app ainda."</p>
        </Show>
        <ul>
            <For each=chegando key=|o| format!("{o:?}") let:o>
                {
                    let id = o.app.clone();
                    view! {
                        <li class="cartao" data-app=id.clone()>
                            <strong>{id.clone()}</strong>
                            <Andamento operacao=o mudou />
                        </li>
                    }
                }
            </For>
            // A chave é o app inteiro: mudou qualquer coisa nele, o cartão é refeito.
            <For each=move || apps.get() key=|a| format!("{a:?}") let:app>
                <Cartao app operacoes log mudou aviso />
            </For>
        </ul>
        <Catalogo apps operacoes mudou aviso />
    }
}

fn nome_do_estado(estado: &str) -> &'static str {
    match estado {
        "rodando" => "Rodando",
        "parado" => "Parado",
        "com-problema" => "Com problema",
        "em-operacao" => "Em operação",
        _ => "Estado desconhecido",
    }
}

#[component]
fn Cartao(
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
                <strong>{app.id.clone()}</strong>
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
