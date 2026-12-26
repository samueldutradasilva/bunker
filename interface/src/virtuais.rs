//! As máquinas do dono: criar, ligar, desligar e remover.

use crate::Tela;
use crate::api::{self, Falha};
use crate::blocos::tamanho;
use crate::icones::IconeDaMaquina;
use bunker_core::api::{
    EstadoDaMaquina::*, LimitesDasMaquinas, ListaDeMaquinas, MaquinaVirtual, NovaMaquina, Preparo,
    SistemaDisponivel, SituacaoDoSistema, Sobra, Teclado,
};
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Pede uma mudança e busca a lista de novo. Uma por vez.
#[derive(Clone, Copy)]
pub struct Pedidos {
    pub lista: RwSignal<Option<ListaDeMaquinas>>,
    pub erro: RwSignal<Option<String>>,
    ocupado: RwSignal<bool>,
    tela: RwSignal<Tela>,
}

impl Pedidos {
    pub fn new(tela: RwSignal<Tela>) -> Self {
        Self {
            lista: RwSignal::new(None),
            erro: RwSignal::new(None),
            ocupado: RwSignal::new(false),
            tela,
        }
    }

    pub async fn buscar(self) {
        match api::virtuais().await {
            Ok(l) => {
                let mudou = self
                    .lista
                    .try_with_untracked(|a| a.as_ref() != Some(&l))
                    .unwrap_or(false);
                if mudou {
                    self.lista.set(Some(l));
                }
            }
            Err(Falha::SemSessao) => self.tela.set(Tela::Entrar),
            Err(Falha::Mensagem(m)) => {
                self.erro.try_set(Some(m));
            }
        }
    }

    /// `depois` roda só se deu certo.
    fn pedir(
        self,
        pedido: impl Future<Output = Result<(), Falha>> + 'static,
        depois: impl FnOnce() + 'static,
    ) {
        if self.ocupado.get_untracked() {
            return;
        }
        self.ocupado.set(true);
        self.erro.set(None);
        spawn_local(async move {
            let r = pedido.await;
            self.ocupado.try_set(false);
            match r {
                Ok(()) => depois(),
                Err(Falha::SemSessao) => self.tela.set(Tela::Entrar),
                Err(Falha::Mensagem(m)) => {
                    self.erro.try_set(Some(m));
                }
            }
            self.buscar().await;
        });
    }
}

/// A máquina com esse nome, na última lista que chegou.
pub fn achar(p: Pedidos, nome: &str) -> Option<MaquinaVirtual> {
    p.lista.with(|l| {
        let mut maquinas = l.iter().flat_map(|l| &l.maquinas);
        maquinas.find(|m| m.nome == nome).cloned()
    })
}

#[component]
pub fn Virtuais(p: Pedidos, sistemas: RwSignal<Vec<SistemaDisponivel>>) -> impl IntoView {
    let nomes = move || {
        p.lista.with(|l| {
            let maquinas = l.iter().flat_map(|l| &l.maquinas);
            maquinas.map(|m| m.nome.clone()).collect::<Vec<_>>()
        })
    };
    let sobras = move || {
        p.lista
            .with(|l| l.as_ref().map_or(vec![], |l| l.sobras.clone()))
    };
    let prontos = Memo::new(move |_| {
        sistemas.with(|s| {
            s.iter()
                .filter(|s| s.situacao == SituacaoDoSistema::Pronto)
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let criando = RwSignal::new(false);
    let pode_criar = move || !prontos.with(Vec::is_empty) && p.lista.with(Option::is_some);
    view! {
        // Com a ficha aberta, quem mostra o erro é ela.
        <p class="erro" role="alert">{move || (!criando.get()).then(|| p.erro.get())}</p>
        <Show when=move || p.lista.with(|l| l.as_ref().is_some_and(|l| l.maquinas.is_empty()))>
            <p class="suave">
                {move || {
                    if prontos.with(Vec::is_empty) {
                        "Nenhuma máquina ainda. Para criar uma, baixe primeiro um sistema, abaixo."
                    } else {
                        "Nenhuma máquina ainda."
                    }
                }}
            </p>
        </Show>
        <ul aria-label="Suas máquinas">
            // A chave é só o nome: o que o dono abriu no cartão fica aberto
            // quando a lista muda.
            <For each=nomes key=|n| n.clone() let:nome>
                <Maquina nome p />
            </For>
            <For each=sobras key=|s| s.nome.clone() let:s>
                <DiscoGuardado s p />
            </For>
        </ul>
        <Show when=pode_criar>
            <div class="botoes">
                <button
                    class:leve=criando
                    aria-expanded=move || criando.get().to_string()
                    on:click=move |_| criando.update(|c| *c = !*c)
                >
                    {move || if criando.get() { "Fechar" } else { "Criar máquina" }}
                </button>
            </div>
            <Show when=move || criando.get()>
                <Criar p prontos=prontos.get_untracked() aberto=criando />
            </Show>
        </Show>
    }
}

/// De que campo da ficha o servidor está falando.
fn campo_do_erro(erro: &str) -> &'static str {
    if erro.starts_with("o nome") {
        "nome"
    } else if erro.starts_with("o usuário") || erro.starts_with("esse usuário") {
        "usuario"
    } else if erro.starts_with("a senha") {
        "senha"
    } else {
        ""
    }
}

/// Deixa o que foi escrito do jeito que a máquina aceita: "Minha Casa" vira
/// "minha-casa". O hífen do fim só sai quando o dono termina de escrever.
fn arrumar_nome(ev: &leptos::ev::Event, terminou: bool) -> String {
    let limpo: String = event_target_value(ev)
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            'a'..='z' | '0'..='9' => Some(c),
            ' ' | '-' | '_' | '.' => Some('-'),
            'á' | 'à' | 'â' | 'ã' | 'ä' => Some('a'),
            'é' | 'è' | 'ê' | 'ë' => Some('e'),
            'í' | 'ì' | 'î' | 'ï' => Some('i'),
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => Some('o'),
            'ú' | 'ù' | 'û' | 'ü' => Some('u'),
            'ç' => Some('c'),
            'ñ' => Some('n'),
            _ => None,
        })
        .collect();
    let limpo = limpo.trim_start_matches(|c: char| !c.is_ascii_lowercase());
    let limpo = if terminou {
        limpo.trim_end_matches('-')
    } else {
        limpo
    };
    // O sinal pode já ter este valor, e aí não mexe no campo. Mexer à toa
    // levaria o cursor para o fim.
    let campo = event_target::<leptos::web_sys::HtmlInputElement>(ev);
    if campo.value() != limpo {
        campo.set_value(limpo);
    }
    limpo.into()
}

#[component]
fn Criar(p: Pedidos, prontos: Vec<SistemaDisponivel>, aberto: RwSignal<bool>) -> impl IntoView {
    let limites = p.lista.with_untracked(|l| {
        l.as_ref().map_or(
            LimitesDasMaquinas {
                memoria_gb: 1,
                processadores: 1,
                disco_minimo_gb: 5,
                disco_gb: 5,
            },
            |l| l.limites,
        )
    });
    let sistema = RwSignal::new(prontos[0].id.clone());
    // "ubuntu-pronto" sugere "ubuntu".
    let nome = RwSignal::new(prontos[0].id.split('-').next().unwrap_or("").to_string());
    let ja_instalados: Vec<String> = prontos
        .iter()
        .filter(|s| s.pronto)
        .map(|s| s.id.clone())
        .collect();
    let ja_instalado = Memo::new(move |_| sistema.with(|s| ja_instalados.contains(s)));
    let usuario = RwSignal::new(String::new());
    let senha = RwSignal::new(String::new());
    let mostrar = RwSignal::new(false);
    let teclado = RwSignal::new("abnt2".to_string());
    let janelas = RwSignal::new(false);
    let ate = |quero: u32, maximo: u32| RwSignal::new(quero.min(maximo).to_string());
    let memoria = ate(2, limites.memoria_gb);
    let processadores = ate(2, limites.processadores);
    let disco = ate(20, limites.disco_gb);
    // O erro do servidor aparece junto do campo de que ele fala.
    let erro = p.erro;
    let sobre = move |campo: &'static str| {
        move || {
            erro.get()
                .filter(|e| campo_do_erro(e) == campo)
                .map(|e| view! { <p class="erro" role="alert">{e}</p> })
        }
    };
    let enviar = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        // Vazio ou estranho vira 0, que o servidor recusa dizendo os limites.
        let numero = |s: RwSignal<String>| s.get_untracked().trim().parse().unwrap_or(0);
        let nova = NovaMaquina {
            nome: nome.get_untracked().trim().into(),
            sistema: sistema.get_untracked(),
            memoria_gb: numero(memoria),
            processadores: numero(processadores),
            disco_gb: numero(disco),
            preparo: ja_instalado.get_untracked().then(|| Preparo {
                usuario: usuario.get_untracked().trim().into(),
                senha: senha.get_untracked(),
                teclado: if teclado.with_untracked(|t| t == "abnt2") {
                    Teclado::Abnt2
                } else {
                    Teclado::Americano
                },
                janelas: janelas.get_untracked(),
            }),
        };
        p.pedir(async move { api::criar_maquina(nova).await }, move || {
            aberto.try_set(false);
        });
    };
    let campo = |id: &'static str, rotulo: String, valor: RwSignal<String>, min: u32, max: u32| {
        view! {
            <label for=id>{rotulo}</label>
            <input id=id type="number" inputmode="numeric" min=min max=max bind:value=valor />
        }
    };
    view! {
        <form class="cartao ficha" aria-label="Criar máquina" novalidate on:submit=enviar>
            <label for="maquina-nome">"Nome"</label>
            <input
                id="maquina-nome"
                type="text"
                maxlength="30"
                autocomplete="off"
                autocapitalize="none"
                spellcheck="false"
                prop:value=nome
                on:input=move |ev| nome.set(arrumar_nome(&ev, false))
                on:change=move |ev| nome.set(arrumar_nome(&ev, true))
            />
            {sobre("nome")}
            <label for="maquina-sistema">"Sistema"</label>
            <select id="maquina-sistema" bind:value=sistema>
                {prontos
                    .into_iter()
                    .map(|s| view! { <option value=s.id>{s.nome}</option> })
                    .collect_view()}
            </select>
            <Show
                when=move || ja_instalado.get()
                fallback=|| {
                    view! {
                        <p class="suave">
                            "Ao ligar, abra a tela da máquina: o instalador pergunta idioma, teclado, disco, usuário e senha."
                        </p>
                    }
                }
            >
                <label for="maquina-usuario">"Seu usuário na máquina"</label>
                <input
                    id="maquina-usuario"
                    type="text"
                    maxlength="30"
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                    prop:value=usuario
                    on:input=move |ev| usuario.set(arrumar_nome(&ev, false))
                    on:change=move |ev| usuario.set(arrumar_nome(&ev, true))
                />
                {sobre("usuario")}
                <label for="maquina-senha">"Senha (8 ou mais, sem acento)"</label>
                <input
                    id="maquina-senha"
                    type=move || if mostrar.get() { "text" } else { "password" }
                    maxlength="72"
                    autocomplete="new-password"
                    autocapitalize="none"
                    spellcheck="false"
                    bind:value=senha
                />
                {sobre("senha")}
                <label class="escolha">
                    <input type="checkbox" bind:checked=mostrar />
                    "Mostrar a senha"
                </label>
                <p class="suave">"Guarde bem: o Bunker não tem como mostrar essa senha depois."</p>
                <label for="maquina-teclado">"Teclado"</label>
                <select id="maquina-teclado" bind:value=teclado>
                    <option value="abnt2">"Brasileiro (tem a tecla ç)"</option>
                    <option value="americano">"Americano"</option>
                </select>
                <fieldset class="modo">
                    <legend>"Como você vai usar"</legend>
                    <label>
                        <input
                            type="radio"
                            name="maquina-modo"
                            prop:checked=move || !janelas.get()
                            on:change=move |_| janelas.set(false)
                        />
                        "Só texto"
                    </label>
                    <label>
                        <input
                            type="radio"
                            name="maquina-modo"
                            prop:checked=janelas
                            on:change=move |_| janelas.set(true)
                        />
                        "Com janelas e mouse"
                    </label>
                </fieldset>
                <p class="suave">
                    {move || {
                        if janelas.get() {
                            "Vem com área de trabalho e navegador. Na primeira vez, leva uns 10 minutos para instalar e precisa de internet."
                        } else {
                            "Só a tela de texto. Fica pronta em um ou dois minutos."
                        }
                    }}
                </p>
            </Show>
            {campo(
                "maquina-memoria",
                format!("Memória, em GB (até {})", limites.memoria_gb),
                memoria,
                1,
                limites.memoria_gb,
            )}
            {campo(
                "maquina-processadores",
                format!("Processadores (até {})", limites.processadores),
                processadores,
                1,
                limites.processadores,
            )}
            {campo(
                "maquina-disco",
                format!("Disco, em GB ({} a {})", limites.disco_minimo_gb, limites.disco_gb),
                disco,
                limites.disco_minimo_gb,
                limites.disco_gb,
            )}
            <p class="suave">
                "O disco cresce conforme o uso. A máquina navega na internet, mas não alcança os aparelhos da sua casa."
            </p>
            {sobre("")}
            <div class="botoes">
                <button type="submit" disabled=p.ocupado>
                    {move || if p.ocupado.get() { "Criando…" } else { "Criar e ligar" }}
                </button>
            </div>
        </form>
    }
}

#[component]
pub fn Maquina(nome: String, p: Pedidos) -> impl IntoView {
    let maquina = Memo::new({
        let nome = nome.clone();
        move |_| achar(p, &nome)
    });
    let removendo = RwSignal::new(false);
    let guardado = StoredValue::new(nome.clone());
    view! {
        <li class="cartao" data-maquina=nome.clone()>
            {move || maquina.get().map(|m| view! { <Dados m p removendo /> })}
            <Show when=move || {
                removendo.get()
                    && maquina.with(|m| m.as_ref().is_some_and(|m| m.estado == Desligada))
            }>
                <Remover nome=guardado.get_value() p aberto=removendo />
            </Show>
        </li>
    }
}

#[component]
fn Dados(m: MaquinaVirtual, p: Pedidos, removendo: RwSignal<bool>) -> impl IntoView {
    let nome = m.nome.clone();
    let agir = move |acao: &'static str| {
        let nome = nome.clone();
        p.pedir(
            async move { api::agir_na_maquina(&nome, acao).await },
            || (),
        );
    };
    let botao = |acao: &'static str, rotulo: &'static str, leve: bool| {
        let agir = agir.clone();
        view! {
            <button
                class:leve=leve
                aria-label=format!("{rotulo} {}", m.nome)
                disabled=p.ocupado
                on:click=move |_| agir(acao)
            >
                {rotulo}
            </button>
        }
    };
    let forcar = || botao("forcar", "Forçar desligamento", true);
    let (estado, classe, botoes) = match m.estado {
        Ligada => (
            "Ligada",
            "rodando",
            view! {
                <a
                    class="botao"
                    href=format!("/tela.html#{}", m.nome)
                    target="_blank"
                    rel="noopener"
                    aria-label=format!("Abrir a tela de {}", m.nome)
                >
                    "Abrir tela"
                </a>
                {m.teclado
                    .is_some()
                    .then(|| {
                        view! {
                            <a
                                class="botao leve"
                                href=format!("/terminal.html#{}", m.nome)
                                target="_blank"
                                rel="noopener"
                                aria-label=format!("Abrir o terminal de {}", m.nome)
                            >
                                "Terminal"
                            </a>
                        }
                    })}
                {botao("desligar", "Desligar", true)} {botao("reiniciar", "Reiniciar", true)} {forcar()} }
                .into_any(),
        ),
        Desligando => ("Desligando…", "", forcar().into_any()),
        Pausada => (
            "Pausada",
            "com-problema",
            view! { {botao("continuar", "Continuar", false)} {forcar()} }.into_any(),
        ),
        Desconhecido => ("Estado desconhecido", "", forcar().into_any()),
        Desligada => (
            "Desligada",
            "",
            view! {
                {botao("ligar", "Ligar", false)}
                <button
                    class="leve"
                    aria-label=format!("Remover {}", m.nome)
                    aria-expanded=move || removendo.get().to_string()
                    on:click=move |_| removendo.update(|r| *r = !*r)
                >
                    "Remover"
                </button>
            }
            .into_any(),
        ),
    };
    let com_servidor = m.liga_com_servidor;
    let ao_marcar = move |ev: leptos::ev::MouseEvent| {
        ev.prevent_default(); // a caixa só muda quando o servidor aceitar
        agir(if com_servidor {
            "nao-ligar-com-servidor"
        } else {
            "ligar-com-servidor"
        });
    };
    view! {
        <div class="topo">
            <IconeDaMaquina />
            <strong>{m.nome.clone()}</strong>
            <span class=format!("estado {classe}")>{estado}</span>
        </div>
        <p class="suave">{m.sistema.clone()}</p>
        <p class="suave">
            {format!(
                "{} GB de memória, {} processadores, disco com {} de até {} GB",
                m.memoria_gb,
                m.processadores,
                tamanho(m.disco_ocupado),
                m.disco_gb,
            )}
        </p>
        {(m.estado == Pausada)
            .then(|| {
                view! {
                    <p class="erro">
                        "A máquina foi pausada. A causa mais comum é o disco do servidor cheio: libere espaço e toque em Continuar."
                    </p>
                }
            })}
        {m.aviso.clone().map(|a| view! { <p class="andamento" role="status">{a}</p> })}
        <label class="escolha">
            <input
                type="checkbox"
                prop:checked=com_servidor
                disabled=p.ocupado
                on:click=ao_marcar
            />
            "Ligar junto com o servidor"
        </label>
        <div class="botoes">{botoes}</div>
    }
}

/// Remover guarda o disco. Para apagá-lo, o dono escreve o nome da máquina.
#[component]
fn Remover(nome: String, p: Pedidos, aberto: RwSignal<bool>) -> impl IntoView {
    let apagar = RwSignal::new(false);
    let digitado = RwSignal::new(String::new());
    let (certo, campo) = (nome.clone(), format!("maquina-apagar-{nome}"));
    let falta_o_nome =
        Memo::new(move |_| apagar.get() && digitado.with(|d| d.trim() != certo.as_str()));
    let pergunta = format!("Remover {nome}?");
    let rotulo = StoredValue::new((campo, format!("Para confirmar, escreva {nome}")));
    let sim = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if falta_o_nome.get_untracked() {
            return;
        }
        let nome = nome.clone();
        let apagar_disco_de = apagar.get_untracked().then(|| nome.clone());
        p.pedir(
            async move { api::remover_maquina(&nome, apagar_disco_de).await },
            || (),
        );
    };
    view! {
        <form class="confirmar" aria-label=pergunta.clone() on:submit=sim>
            <p>
                <strong>{pergunta.clone()}</strong>
            </p>
            <p class="suave">"O disco fica guardado, e dá para trazer a máquina de volta."</p>
            <label class="escolha">
                <input type="checkbox" bind:checked=apagar />
                "Apagar também o disco"
            </label>
            <Show when=move || apagar.get()>
                <p class="erro">"Tudo o que está na máquina some para sempre. Não tem volta."</p>
                <label for=rotulo.get_value().0>{rotulo.get_value().1}</label>
                <input
                    id=rotulo.get_value().0
                    type="text"
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                    bind:value=digitado
                />
            </Show>
            <div class="botoes">
                <button
                    type="submit"
                    class:perigo=apagar
                    disabled=move || falta_o_nome.get() || p.ocupado.get()
                >
                    {move || if apagar.get() { "Remover e apagar o disco" } else { "Remover" }}
                </button>
                <button type="button" class="leve" on:click=move |_| aberto.set(false)>
                    "Cancelar"
                </button>
            </div>
        </form>
    }
}

#[component]
fn DiscoGuardado(s: Sobra, p: Pedidos) -> impl IntoView {
    let apagando = RwSignal::new(false);
    let digitado = RwSignal::new(String::new());
    let nome = StoredValue::new(s.nome.clone());
    let falta_o_nome = move || digitado.with(|d| nome.with_value(|n| d.trim() != n));
    let voltar = move |_| {
        let nome = nome.get_value();
        p.pedir(async move { api::trazer_de_volta(&nome).await }, || ());
    };
    let apagar = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if untrack(falta_o_nome) {
            return;
        }
        let nome = nome.get_value();
        p.pedir(async move { api::apagar_sobra(&nome).await }, || ());
    };
    let campo = format!("sobra-{}", s.nome);
    view! {
        <li class="cartao" data-sobra=s.nome.clone()>
            <strong>{s.nome.clone()}</strong>
            <p class="suave">
                {format!("Máquina removida. O disco guardado ocupa {}.", tamanho(s.ocupado))}
            </p>
            <div class="botoes">
                <button aria-label=format!("Trazer {} de volta", s.nome) disabled=p.ocupado on:click=voltar>
                    "Trazer de volta"
                </button>
                <button
                    class="leve"
                    aria-label=format!("Apagar o disco de {}", s.nome)
                    aria-expanded=move || apagando.get().to_string()
                    on:click=move |_| apagando.update(|a| *a = !*a)
                >
                    "Apagar o disco"
                </button>
            </div>
            <Show when=move || apagando.get()>
                <form class="confirmar" aria-label="Apagar o disco?" on:submit=apagar>
                    <p class="erro">"Não tem volta."</p>
                    <label for=campo.clone()>
                        {format!("Para confirmar, escreva {}", nome.get_value())}
                    </label>
                    <input
                        id=campo.clone()
                        type="text"
                        autocomplete="off"
                        autocapitalize="none"
                        spellcheck="false"
                        bind:value=digitado
                    />
                    <div class="botoes">
                        <button type="submit" class="perigo" disabled=falta_o_nome>
                            "Apagar para sempre"
                        </button>
                    </div>
                </form>
            </Show>
        </li>
    }
}
