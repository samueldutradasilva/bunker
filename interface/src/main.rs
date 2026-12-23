//! Interface web do Bunker, em Leptos (decisão 0002).
//!
//! Duas ideias bastam para ler este arquivo:
//! - um **sinal** (`RwSignal`) guarda um valor; quando ele muda, só os
//!   pedaços da tela que o leram são redesenhados;
//! - um **componente** é uma função que devolve um pedaço de tela, escrito
//!   com `view!`, que lembra HTML.

mod api;

use api::Falha;
use bunker_core::api::AppInstalado;
use leptos::prelude::*;
use leptos::task::spawn_local;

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
    let aviso = RwSignal::new(None::<String>);

    // Busca os apps. É também como a página descobre se há sessão.
    let atualizar = move || async move {
        match api::apps().await {
            Ok(lista) => {
                // Só avisa a tela quando algo mudou de verdade.
                if apps.with_untracked(|a| *a != lista) {
                    apps.set(lista);
                }
                aviso.set(None);
                tela.set(Tela::Painel);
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
    move || match tela.get() {
        Tela::Abrindo => view! { <p class="abrindo">"Abrindo o Bunker…"</p> }.into_any(),
        Tela::Entrar => view! { <Entrar ao_entrar /> }.into_any(),
        Tela::Painel => view! { <Painel apps aviso tela mudou=ao_entrar /> }.into_any(),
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
fn Painel(
    apps: RwSignal<Vec<AppInstalado>>,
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
    view! {
        <header>
            <h1>"Bunker"</h1>
            <button class="leve" on:click=sair>"Sair"</button>
        </header>
        <main>
            <p class="erro" role="alert">{aviso}</p>
            {com_problema}
            <h2>"Apps instalados"</h2>
            <Show when=move || apps.with(Vec::is_empty) && aviso.get().is_none()>
                <p class="suave">"Nenhum app ainda. Por enquanto, instale no servidor com " <code>"bunker apps instalar"</code> "."</p>
            </Show>
            <ul>
                // A chave é o app inteiro: mudou qualquer coisa nele, o cartão é refeito.
                <For each=move || apps.get() key=|a| format!("{a:?}") let:app>
                    <Cartao app mudou aviso />
                </For>
            </ul>
        </main>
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
    mudou: Callback<()>,
    aviso: RwSignal<Option<String>>,
) -> impl IntoView {
    let fazendo = RwSignal::new(None::<&'static str>);
    let ocupado = app.estado == "em-operacao";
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
            <button class="leve" aria-label=nome disabled=move || ocupado || fazendo.get().is_some() on:click=clicar>
                {rotulo}
            </button>
        }
    };
    let botoes = if app.estado == "parado" {
        view! { {botao("iniciar", "Iniciar")} }.into_any()
    } else {
        view! { {botao("reiniciar", "Reiniciar")} {botao("parar", "Parar")} }.into_any()
    };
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
                {app.versao_disponivel.clone().map(|v| format!(" · versão {v} disponível"))}
            </p>
            {endereco.map(|e| view! { <a href=e.clone() target="_blank" rel="noopener noreferrer">{e.clone()}</a> })}
            {app.aviso.clone().map(|a| view! { <p class="suave">{a}</p> })}
            {app.motivo.clone().map(|m| view! { <pre>{m}</pre> })}
            <div class="botoes">{botoes}</div>
            <p class="suave" role="status">{move || fazendo.get().map(|f| format!("{f}…"))}</p>
        </li>
    }
}
