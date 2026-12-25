//! Instalar e remover apps.
//!
//! Cada operação segue o mesmo roteiro: conferir o catálogo, pegar a trava
//! do app, preparar as pastas, chamar o `docker compose` e só então gravar
//! o estado. Se algo falhar no meio, o que foi feito é desfeito.

use super::docker::{EstadoDoApp, FluxoDeLinhas, LeitorBollard, LeitorDocker, resumir};
use super::estado::{AppInstalado, ArquivoDeEstado};
use super::executor::{Comando, Executor};
use super::pastas::{ErroPasta, Pastas};
use super::segredos;
use super::tailscale::Tailscale;
use bunker_core::catalogo::Catalogo;
use bunker_core::manifesto::{ARQUIVO_COMPOSE, Manifesto, Permissao};
use futures_util::StreamExt;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::OwnedMutexGuard;

#[derive(Debug, thiserror::Error)]
pub enum ErroApp {
    #[error("o app \"{0}\" não está no catálogo")]
    ForaDoCatalogo(String),
    #[error("o app \"{0}\" já está em outra operação; tente de novo quando ela terminar")]
    Ocupado(String),
    #[error("o app \"{0}\" já está instalado")]
    JaInstalado(String),
    #[error("o app \"{0}\" não está instalado")]
    NaoInstalado(String),
    #[error("{0}")]
    Pasta(#[from] ErroPasta),
    #[error("o Docker falhou ao {etapa}: {detalhe}")]
    Docker {
        etapa: &'static str,
        detalhe: String,
    },
    #[error("não consegui rodar o docker: {0}")]
    SemDocker(std::io::Error),
    #[error("erro ao gravar o estado: {0}")]
    Estado(std::io::Error),
    #[error("{0}")]
    Leitura(String),
    #[error("o app \"{id}\" já está na versão {versao}, a mesma do catálogo")]
    JaAtualizado { id: String, versao: String },
    #[error("a atualização falhou e o app continua na versão {versao}: {motivo}")]
    AtualizacaoDesfeita { versao: String, motivo: String },
    #[error("{}", explicar_permissoes(id, etapa, faltam))]
    PermissaoNaoConfirmada {
        id: String,
        /// `instalar` ou `atualizar`.
        etapa: &'static str,
        faltam: Vec<Permissao>,
    },
    #[error("o app \"{id}\" foi removido, mas os dados não puderam ser apagados: {motivo}")]
    DadosNaoApagados { id: String, motivo: String },
    #[error(
        "a atualização falhou ({motivo}) e voltar à versão {versao} também falhou ({volta}); o app pode estar parado: veja com bunker apps e tente bunker apps iniciar"
    )]
    VoltaFalhou {
        versao: String,
        motivo: String,
        volta: String,
    },
    #[error("já há {0} acompanhamentos de log abertos; feche um antes de abrir outro")]
    MuitosAcompanhamentos(usize),
}

/// Limite de linhas de log por pedido.
pub const MAXIMO_DE_LINHAS: usize = 1000;
/// Quantos acompanhamentos de log ao vivo podem estar abertos ao mesmo
/// tempo, somando todos os apps. Cada um segura uma conexão com o Docker.
pub const MAXIMO_DE_ACOMPANHAMENTOS: usize = 4;

/// Quantas linhas de log mostrar quando um app está com problema.
const LINHAS_DE_LOG_NO_PROBLEMA: usize = 3;

/// Estado de um app para a API: `rodando`, `parado`, `com-problema`,
/// `em-operacao` ou `desconhecido` (Docker não respondeu).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Situacao {
    pub estado: &'static str,
    pub motivo: Option<String>,
}

pub struct Gerenciador {
    catalogo: Arc<Catalogo>,
    pastas: Pastas,
    executor: Arc<dyn Executor>,
    tailscale: Tailscale,
    leitor: Arc<dyn LeitorDocker>,
    acompanhamentos: Arc<tokio::sync::Semaphore>,
    /// Uma trava por app: duas operações no mesmo app não se atropelam.
    travas: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// Uma trava para o arquivo de estado, que é compartilhado.
    trava_do_estado: tokio::sync::Mutex<()>,
}

impl Gerenciador {
    pub fn new(
        catalogo: Arc<Catalogo>,
        raiz: impl Into<PathBuf>,
        executor: Arc<dyn Executor>,
    ) -> Self {
        Self {
            catalogo,
            pastas: Pastas::new(raiz),
            tailscale: Tailscale::new(executor.clone()),
            executor,
            leitor: Arc::new(LeitorBollard::conectar()),
            acompanhamentos: Arc::new(tokio::sync::Semaphore::new(MAXIMO_DE_ACOMPANHAMENTOS)),
            travas: Mutex::default(),
            trava_do_estado: tokio::sync::Mutex::new(()),
        }
    }

    /// Troca quem lê o estado dos contêineres (nos testes, um leitor falso).
    pub fn com_leitor(mut self, leitor: Arc<dyn LeitorDocker>) -> Self {
        self.leitor = leitor;
        self
    }

    /// Para testes: não espera entre as conferências de aprovação do
    /// Service no Tailscale.
    pub fn sem_espera_do_tailscale(mut self) -> Self {
        self.tailscale = Tailscale::new(self.executor.clone()).sem_espera();
        self
    }

    pub fn catalogo(&self) -> &Catalogo {
        &self.catalogo
    }

    /// Apps instalados, segundo o arquivo de estado.
    /// Apaga o aviso "aguardando o Tailscale" dos apps cuja aprovação já
    /// chegou. Sem isso, o aviso gravado na instalação ficava para sempre.
    /// Só consulta o Tailscale se algum app com endereço tem aviso.
    pub async fn revisar_avisos(&self) -> Result<(), ErroApp> {
        let pendentes: Vec<String> = self
            .instalados()
            .await?
            .apps
            .into_iter()
            .filter(|(_, a)| a.endereco.is_some() && a.aviso.is_some())
            .map(|(id, _)| id)
            .collect();
        if pendentes.is_empty() {
            return Ok(());
        }
        let Ok(situacao) = self.tailscale.situacao().await else {
            return Ok(());
        };
        let aprovados: Vec<String> = pendentes
            .into_iter()
            .filter(|id| situacao.services_aprovados.contains(&format!("svc:{id}")))
            .collect();
        if aprovados.is_empty() {
            return Ok(());
        }
        self.alterar_estado(|e| {
            for id in &aprovados {
                if let Some(app) = e.apps.get_mut(id) {
                    app.aviso = None;
                }
            }
        })
        .await
    }

    pub async fn instalados(&self) -> Result<ArquivoDeEstado, ErroApp> {
        let _t = self.trava_do_estado.lock().await;
        ArquivoDeEstado::ler(&self.pastas.arquivo_de_estado()).map_err(ErroApp::Estado)
    }

    /// Instala sem confirmar nenhuma permissão especial: um app que pede
    /// alguma é recusado.
    pub async fn instalar(&self, id: &str) -> Result<AppInstalado, ErroApp> {
        self.instalar_permitindo(id, &[]).await
    }

    /// Instala com as permissões especiais que o dono confirmou. Toda
    /// permissão que o manifesto pede precisa estar em `permitidas`, ou a
    /// instalação é recusada antes de qualquer comando.
    pub async fn instalar_permitindo(
        &self,
        id: &str,
        permitidas: &[Permissao],
    ) -> Result<AppInstalado, ErroApp> {
        let manifesto = self.do_catalogo(id)?;
        conferir_permissoes(manifesto, "instalar", permitidas)?;
        let _trava = self.travar(id)?;
        self.conferir_instalacao(id, permitidas).await?;

        let dados = self.pastas.dados(id);
        let dados_ja_existiam = std::fs::symlink_metadata(&dados).is_ok();
        let resultado = self.preparar_e_subir(id, manifesto).await;
        if let Err(erro) = resultado {
            self.desfazer(id, dados_ja_existiam).await;
            return Err(erro);
        }

        let (endereco, aviso) = self.endereco_https(id, manifesto.metadados.porta_web).await;
        let instalado = AppInstalado {
            versao: manifesto.metadados.versao.clone(),
            endereco,
            aviso,
            parado: false,
            permissoes: manifesto.metadados.permissoes.clone(),
        };
        self.alterar_estado(|e| {
            e.apps.insert(id.into(), instalado.clone());
        })
        .await?;
        Ok(instalado)
    }

    /// Diz se dá para instalar, sem mexer em nada. A interface usa para
    /// recusar na hora, antes de deixar a instalação rodando.
    pub async fn conferir_instalacao(
        &self,
        id: &str,
        permitidas: &[Permissao],
    ) -> Result<(), ErroApp> {
        conferir_permissoes(self.do_catalogo(id)?, "instalar", permitidas)?;
        if self.instalados().await?.apps.contains_key(id) {
            return Err(ErroApp::JaInstalado(id.into()));
        }
        Ok(())
    }

    /// Diz se dá para atualizar, sem mexer em nada, e devolve o app como
    /// está agora. O que o dono já permitiu a este app não se pergunta de novo.
    pub async fn conferir_atualizacao(
        &self,
        id: &str,
        permitidas: &[Permissao],
    ) -> Result<AppInstalado, ErroApp> {
        let manifesto = self.do_catalogo(id)?;
        let Some(atual) = self.instalados().await?.apps.remove(id) else {
            return Err(ErroApp::NaoInstalado(id.into()));
        };
        if atual.versao == manifesto.metadados.versao {
            return Err(ErroApp::JaAtualizado {
                id: id.into(),
                versao: atual.versao,
            });
        }
        let todas = [permitidas, &atual.permissoes].concat();
        conferir_permissoes(manifesto, "atualizar", &todas)?;
        Ok(atual)
    }

    /// Diz se dá para remover, sem mexer em nada.
    pub async fn conferir_remocao(&self, id: &str) -> Result<(), ErroApp> {
        self.do_catalogo(id)?;
        if !self.instalados().await?.apps.contains_key(id) {
            return Err(ErroApp::NaoInstalado(id.into()));
        }
        Ok(())
    }

    /// O que a versão do catálogo pede e o dono ainda não permitiu.
    pub fn permissoes_novas(&self, id: &str, app: &AppInstalado) -> Vec<Permissao> {
        match self.catalogo.obter(id) {
            Some(m) if m.metadados.versao != app.versao => que_faltam(m, &app.permissoes),
            _ => vec![],
        }
    }

    fn do_catalogo(&self, id: &str) -> Result<&Manifesto, ErroApp> {
        self.catalogo
            .obter(id)
            .ok_or_else(|| ErroApp::ForaDoCatalogo(id.into()))
    }

    /// Publica o endereço HTTPS do app. Nunca derruba a operação: sem
    /// endereço, o app funciona dentro do servidor e o aviso diz o que falta.
    async fn endereco_https(&self, id: &str, porta: u16) -> (Option<String>, Option<String>) {
        match self.tailscale.publicar(id, porta).await {
            Ok((endereco, aviso)) => {
                if let Some(a) = &aviso {
                    tracing::warn!("{id}: {a}");
                }
                (Some(endereco), aviso)
            }
            Err(motivo) => {
                tracing::warn!("{id} sem endereço HTTPS: {motivo}");
                (None, Some(motivo))
            }
        }
    }

    /// Atualiza o app para a versão do catálogo. Se baixar ou subir a
    /// versão nova falhar, volta o compose anterior e sobe de novo: o app
    /// continua na versão de antes, rodando.
    ///
    /// Se a versão nova pedir uma permissão que o dono nunca deu a este app,
    /// ela precisa estar em `permitidas`, ou nada roda.
    pub async fn atualizar(
        &self,
        id: &str,
        permitidas: &[Permissao],
    ) -> Result<AppInstalado, ErroApp> {
        let manifesto = self.do_catalogo(id)?;
        let _trava = self.travar(id)?;
        let atual = self.conferir_atualizacao(id, permitidas).await?;
        // O manifesto novo já passou pelo validador quando o catálogo foi
        // carregado: um manifesto recusado nem chega aqui.
        let arquivo = self.pastas.compose(id).join(ARQUIVO_COMPOSE);
        let anterior = std::fs::read_to_string(&arquivo).map_err(ErroPasta::Io)?;
        if let Err(erro) = self.preparar_e_subir(id, manifesto).await {
            tracing::warn!(
                "{id}: atualização falhou, voltando para {}: {erro}",
                atual.versao
            );
            std::fs::write(&arquivo, anterior).map_err(ErroPasta::Io)?;
            if let Err(e) = self
                .compose(
                    id,
                    "voltar à versão anterior",
                    &["up", "-d", "--remove-orphans"],
                )
                .await
            {
                tracing::error!("{id}: não consegui voltar à versão anterior: {e}");
                return Err(ErroApp::VoltaFalhou {
                    versao: atual.versao,
                    motivo: erro.to_string(),
                    volta: e.to_string(),
                });
            }
            return Err(ErroApp::AtualizacaoDesfeita {
                versao: atual.versao,
                motivo: erro.to_string(),
            });
        }

        let (endereco, aviso) = self.endereco_https(id, manifesto.metadados.porta_web).await;
        let novo = AppInstalado {
            versao: manifesto.metadados.versao.clone(),
            endereco,
            aviso,
            parado: false,
            permissoes: manifesto.metadados.permissoes.clone(),
        };
        self.alterar_estado(|e| {
            e.apps.insert(id.into(), novo.clone());
        })
        .await?;
        Ok(novo)
    }

    /// Versão do catálogo, se for diferente da instalada.
    pub fn versao_disponivel(&self, id: &str, instalada: &str) -> Option<String> {
        self.catalogo
            .obter(id)
            .map(|m| m.metadados.versao.clone())
            .filter(|v| v != instalada)
    }

    /// Segredos gerados para um app instalado, para o dono configurar o
    /// que conversa com ele (por exemplo, a chave da API do Escuta).
    pub async fn segredos(&self, id: &str) -> Result<segredos::Segredos, ErroApp> {
        if self.catalogo.obter(id).is_none() {
            return Err(ErroApp::ForaDoCatalogo(id.into()));
        }
        if !self.instalados().await?.apps.contains_key(id) {
            return Err(ErroApp::NaoInstalado(id.into()));
        }
        Ok(segredos::ler(&self.pastas, id)?)
    }

    /// Situação de um app instalado, como o dono vê: o estado e, quando há
    /// problema, as últimas linhas de log de quem falhou.
    pub async fn situacao(&self, id: &str, app: &AppInstalado) -> Situacao {
        if self.ocupado(id) {
            return Situacao {
                estado: "em-operacao",
                motivo: None,
            };
        }
        let conteineres = match self.leitor.conteineres(&format!("bunker-{id}")).await {
            Ok(c) => c,
            Err(motivo) => {
                return Situacao {
                    estado: "desconhecido",
                    motivo: Some(motivo),
                };
            }
        };
        match resumir(&conteineres, app.parado) {
            EstadoDoApp::Rodando => Situacao {
                estado: "rodando",
                motivo: None,
            },
            EstadoDoApp::Parado => Situacao {
                estado: "parado",
                motivo: None,
            },
            EstadoDoApp::ComProblema { conteiner } => {
                let log = self
                    .leitor
                    .ultimas_linhas(&conteiner, LINHAS_DE_LOG_NO_PROBLEMA)
                    .await
                    .unwrap_or_default()
                    .join("\n");
                let motivo = if log.trim().is_empty() {
                    format!("o contêiner {conteiner} caiu e não deixou log")
                } else {
                    format!("{conteiner}: {log}")
                };
                Situacao {
                    estado: "com-problema",
                    motivo: Some(motivo),
                }
            }
        }
    }

    /// Últimas `n` linhas de log do app (de todos os contêineres dele).
    pub async fn logs(&self, id: &str, n: usize) -> Result<Vec<String>, ErroApp> {
        let conteineres = self.conteineres_do_app(id).await?;
        let n = n.clamp(1, MAXIMO_DE_LINHAS);
        let prefixar = conteineres.len() > 1;
        let mut linhas = Vec::new();
        for nome in &conteineres {
            let deste = self
                .leitor
                .ultimas_linhas(nome, n)
                .await
                .map_err(ErroApp::Leitura)?;
            linhas.extend(deste.into_iter().map(|l| rotular(prefixar, nome, l)));
        }
        let inicio = linhas.len().saturating_sub(n);
        Ok(linhas.split_off(inicio))
    }

    /// As últimas `n` linhas e depois as novas, ao vivo. O fluxo segura uma
    /// das vagas de acompanhamento até ser largado.
    pub async fn acompanhar_logs(&self, id: &str, n: usize) -> Result<FluxoDeLinhas, ErroApp> {
        let vaga = self
            .acompanhamentos
            .clone()
            .try_acquire_owned()
            .map_err(|_| ErroApp::MuitosAcompanhamentos(MAXIMO_DE_ACOMPANHAMENTOS))?;
        let conteineres = self.conteineres_do_app(id).await?;
        let n = n.clamp(1, MAXIMO_DE_LINHAS);
        let prefixar = conteineres.len() > 1;
        let fluxos = conteineres.into_iter().map(|nome| {
            let fluxo = self.leitor.acompanhar(&nome, n);
            fluxo.map(move |l| rotular(prefixar, &nome, l)).boxed()
        });
        let juntos = futures_util::stream::select_all(fluxos).map(move |linha| {
            // A vaga vive enquanto o fluxo viver.
            let _ = &vaga;
            linha
        });
        Ok(Box::pin(juntos))
    }

    async fn conteineres_do_app(&self, id: &str) -> Result<Vec<String>, ErroApp> {
        if self.catalogo.obter(id).is_none() {
            return Err(ErroApp::ForaDoCatalogo(id.into()));
        }
        if !self.instalados().await?.apps.contains_key(id) {
            return Err(ErroApp::NaoInstalado(id.into()));
        }
        let conteineres = self
            .leitor
            .conteineres(&format!("bunker-{id}"))
            .await
            .map_err(ErroApp::Leitura)?;
        Ok(conteineres.into_iter().map(|c| c.nome).collect())
    }

    pub async fn iniciar(&self, id: &str) -> Result<(), ErroApp> {
        self.acao(id, "iniciar", &["up", "-d", "--remove-orphans"], false)
            .await
    }

    pub async fn parar(&self, id: &str) -> Result<(), ErroApp> {
        self.acao(id, "parar", &["stop"], true).await
    }

    pub async fn reiniciar(&self, id: &str) -> Result<(), ErroApp> {
        self.acao(id, "reiniciar", &["restart"], false).await
    }

    /// Ação simples num app instalado: trava, roda o compose e anota se o
    /// dono quer o app parado.
    async fn acao(
        &self,
        id: &str,
        etapa: &'static str,
        sub: &[&str],
        parado: bool,
    ) -> Result<(), ErroApp> {
        if self.catalogo.obter(id).is_none() {
            return Err(ErroApp::ForaDoCatalogo(id.into()));
        }
        let _trava = self.travar(id)?;
        if !self.instalados().await?.apps.contains_key(id) {
            return Err(ErroApp::NaoInstalado(id.into()));
        }
        self.compose(id, etapa, sub).await?;
        self.alterar_estado(|e| {
            if let Some(app) = e.apps.get_mut(id) {
                app.parado = parado;
            }
        })
        .await
    }

    /// Há uma operação em andamento neste app?
    fn ocupado(&self, id: &str) -> bool {
        self.travas
            .lock()
            .unwrap()
            .get(id)
            .is_some_and(|t| t.try_lock().is_err())
    }

    /// Para os contêineres e esquece o app. Os dados ficam na pasta do app
    /// (apagar os dados é uma escolha explícita, na T08).
    /// Remove o app e mantém os dados em `<raiz>/apps/<id>`.
    pub async fn remover(&self, id: &str) -> Result<(), ErroApp> {
        self.remover_com(id, false).await
    }

    /// Remove o app e apaga os dados dele. Também serve para apagar os
    /// dados de um app que já foi removido antes.
    pub async fn remover_e_apagar_dados(&self, id: &str) -> Result<(), ErroApp> {
        self.remover_com(id, true).await
    }

    async fn remover_com(&self, id: &str, apagar_dados: bool) -> Result<(), ErroApp> {
        if self.catalogo.obter(id).is_none() {
            return Err(ErroApp::ForaDoCatalogo(id.into()));
        }
        let _trava = self.travar(id)?;
        let estado = self.instalados().await?;
        let Some(app) = estado.apps.get(id) else {
            let dados = Path::new("apps").join(id);
            if apagar_dados && std::fs::symlink_metadata(self.pastas.raiz().join(&dados)).is_ok() {
                return self.apagar_dados(id).await;
            }
            return Err(ErroApp::NaoInstalado(id.into()));
        };
        // Tira o endereço antes de derrubar: ninguém de fora chega a um
        // app que está parando.
        if app.endereco.is_some() {
            if let Err(motivo) = self.tailscale.retirar(id).await {
                tracing::warn!("ao retirar o endereço de {id}: {motivo}");
            }
        }
        self.compose(id, "remover", &["down", "--remove-orphans"])
            .await?;
        self.pastas.apagar(&Path::new("compose").join(id))?;
        self.alterar_estado(|e| {
            e.apps.remove(id);
        })
        .await?;
        if apagar_dados {
            self.apagar_dados(id).await?;
        }
        Ok(())
    }

    async fn apagar_dados(&self, id: &str) -> Result<(), ErroApp> {
        self.pastas
            .apagar(&Path::new("apps").join(id))
            .map_err(|e| ErroApp::DadosNaoApagados {
                id: id.into(),
                motivo: e.to_string(),
            })?;
        segredos::apagar(&self.pastas, id).map_err(|e| ErroApp::DadosNaoApagados {
            id: id.into(),
            motivo: e.to_string(),
        })?;
        tracing::info!("dados de {id} apagados a pedido do dono");
        Ok(())
    }

    async fn preparar_e_subir(&self, id: &str, manifesto: &Manifesto) -> Result<(), ErroApp> {
        // Pasta do compose (só o Bunker escreve aqui).
        let pasta_compose = self
            .pastas
            .criar_sem_links(&Path::new("compose").join(id))?;
        // Os segredos entram só no compose instalado, que fica com modo 600.
        let guardados = segredos::garantir(&self.pastas, id, &manifesto.metadados.segredos)?;
        let compose = segredos::injetar(&manifesto.compose, &guardados);
        let texto = yaml_serde::to_string(&compose).map_err(|e| ErroApp::Docker {
            etapa: "preparar o compose",
            detalhe: e.to_string(),
        })?;
        segredos::escrever_privado(&pasta_compose.join(ARQUIVO_COMPOSE), texto.as_bytes())?;
        std::fs::write(pasta_compose.join("vazio.env"), "").map_err(ErroPasta::Io)?;

        // Pasta de dados e cada subpasta montada, sem seguir links.
        let base = Path::new("apps").join(id);
        self.pastas.criar_sem_links(&base)?;
        for sub in manifesto.subpastas_de_dados() {
            let pasta = self.pastas.criar_sem_links(&base.join(sub))?;
            if let Some(uid) = manifesto.metadados.dono_dos_dados {
                self.pastas.dar_dono(&pasta, uid)?;
            }
        }

        self.compose(id, "baixar as imagens", &["pull"]).await?;
        self.compose(id, "iniciar", &["up", "-d", "--remove-orphans"])
            .await
    }

    /// Desfaz uma instalação que falhou. Erros aqui só vão para o log:
    /// o erro que interessa ao usuário é o original.
    async fn desfazer(&self, id: &str, dados_ja_existiam: bool) {
        if let Err(e) = self
            .compose(id, "desfazer", &["down", "--remove-orphans"])
            .await
        {
            tracing::warn!("ao desfazer {id}: {e}");
        }
        if let Err(e) = self.pastas.apagar(&Path::new("compose").join(id)) {
            tracing::warn!("ao desfazer {id}: {e}");
        }
        if !dados_ja_existiam {
            if let Err(e) = self.pastas.apagar(&Path::new("apps").join(id)) {
                tracing::warn!("ao desfazer {id}: {e}");
            }
        }
    }

    /// Roda `docker compose` sempre com o mesmo projeto, o compose
    /// instalado, a pasta de dados e um `.env` vazio. O `-p` sobrepõe
    /// qualquer `name` do compose.
    async fn compose(&self, id: &str, etapa: &'static str, sub: &[&str]) -> Result<(), ErroApp> {
        let pasta_compose = self.pastas.compose(id);
        let mut args: Vec<String> = vec![
            "compose".into(),
            "--project-name".into(),
            format!("bunker-{id}"),
            "--file".into(),
            pasta_compose.join(ARQUIVO_COMPOSE).display().to_string(),
            "--project-directory".into(),
            self.pastas.dados(id).display().to_string(),
            "--env-file".into(),
            pasta_compose.join("vazio.env").display().to_string(),
        ];
        args.extend(sub.iter().map(|s| s.to_string()));
        let saida = self
            .executor
            .executar(Comando {
                programa: "docker".into(),
                args,
            })
            .await
            .map_err(ErroApp::SemDocker)?;
        if saida.sucesso {
            Ok(())
        } else {
            Err(ErroApp::Docker {
                etapa,
                detalhe: explicar_erro_do_docker(&saida.stderr),
            })
        }
    }

    fn travar(&self, id: &str) -> Result<OwnedMutexGuard<()>, ErroApp> {
        let trava = self
            .travas
            .lock()
            .unwrap()
            .entry(id.to_string())
            .or_default()
            .clone();
        trava
            .try_lock_owned()
            .map_err(|_| ErroApp::Ocupado(id.into()))
    }

    async fn alterar_estado(
        &self,
        mudar: impl FnOnce(&mut ArquivoDeEstado),
    ) -> Result<(), ErroApp> {
        let _t = self.trava_do_estado.lock().await;
        let caminho = self.pastas.arquivo_de_estado();
        let mut estado = ArquivoDeEstado::ler(&caminho).map_err(ErroApp::Estado)?;
        mudar(&mut estado);
        estado.gravar(&caminho).map_err(ErroApp::Estado)
    }
}

/// Com mais de um contêiner, cada linha diz de qual veio.
fn rotular(prefixar: bool, conteiner: &str, linha: String) -> String {
    if prefixar {
        format!("{conteiner} | {linha}")
    } else {
        linha
    }
}

/// Traduz os erros do Docker que têm causa conhecida; nos outros, mostra
/// só as linhas de erro (sem o progresso "Creating... Started...").
pub fn explicar_erro_do_docker(stderr: &str) -> String {
    // "Bind for 127.0.0.1:18999 failed: port is already allocated"
    if stderr.contains("port is already allocated") || stderr.contains("address already in use") {
        let porta = stderr
            .split("Bind for ")
            .nth(1)
            .and_then(|r| r.split_whitespace().next())
            .and_then(|end| end.rsplit(':').next())
            .filter(|p| p.chars().all(|c| c.is_ascii_digit()));
        return match porta {
            Some(p) => {
                format!("a porta {p} já está em uso por outro programa ou contêiner neste servidor")
            }
            None => "uma porta que o app precisa já está em uso neste servidor".into(),
        };
    }
    if stderr.contains("pull access denied")
        || stderr.contains("manifest unknown")
        || stderr.contains("not found: manifest")
    {
        return "a imagem do app não foi encontrada no registro (nome ou versão errados, ou imagem privada)".into();
    }
    if stderr.contains("no space left on device") {
        return "o disco do servidor está cheio".into();
    }
    let erros: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter(|l| {
            l.to_lowercase().contains("error") || l.contains("denied") || l.contains("failed")
        })
        .collect();
    if erros.is_empty() {
        ultimas_linhas(stderr, 5)
    } else {
        ultimas_linhas(&erros.join("\n"), 3)
    }
}

fn ultimas_linhas(texto: &str, n: usize) -> String {
    let linhas: Vec<&str> = texto.trim().lines().collect();
    linhas[linhas.len().saturating_sub(n)..].join("\n")
}

fn que_faltam(manifesto: &Manifesto, permitidas: &[Permissao]) -> Vec<Permissao> {
    let pedidas = manifesto.metadados.permissoes.iter().copied();
    pedidas.filter(|p| !permitidas.contains(p)).collect()
}

fn conferir_permissoes(
    manifesto: &Manifesto,
    etapa: &'static str,
    permitidas: &[Permissao],
) -> Result<(), ErroApp> {
    let faltam = que_faltam(manifesto, permitidas);
    if faltam.is_empty() {
        return Ok(());
    }
    Err(ErroApp::PermissaoNaoConfirmada {
        id: manifesto.metadados.id.clone(),
        etapa,
        faltam,
    })
}

fn explicar_permissoes(id: &str, etapa: &str, faltam: &[Permissao]) -> String {
    let lista: Vec<String> = faltam
        .iter()
        .map(|p| format!("{} ({})", p.nome(), p.explicacao()))
        .collect();
    let nomes: Vec<&str> = faltam.iter().map(|p| p.nome()).collect();
    format!(
        "o app \"{id}\" pede permissões especiais: {}. Para {etapa} mesmo assim: bunker apps {etapa} {id} --permitir {}",
        lista.join("; "),
        nomes.join(",")
    )
}

#[cfg(test)]
mod testes {
    use super::explicar_erro_do_docker;

    #[test]
    fn porta_ocupada_vira_mensagem_em_portugues_com_a_porta() {
        // Saída real do docker compose na VM de testes (2026-12-20).
        let stderr = " Container bunker-whoami-web-1 Creating \n Container bunker-whoami-web-1 Created \n Container bunker-whoami-web-1 Starting \n Container bunker-whoami-web-1 Error response from daemon: failed to set up container networking: driver failed programming external connectivity on endpoint bunker-whoami-web-1 (958a): Bind for 127.0.0.1:18999 failed: port is already allocated \nError response from daemon: failed to set up container networking: driver failed programming external connectivity on endpoint bunker-whoami-web-1 (958a): Bind for 127.0.0.1:18999 failed: port is already allocated";
        assert_eq!(
            explicar_erro_do_docker(stderr),
            "a porta 18999 já está em uso por outro programa ou contêiner neste servidor"
        );
    }

    #[test]
    fn imagem_inexistente_vira_mensagem_em_portugues() {
        let stderr = "Error response from daemon: pull access denied for bunker-teste/x, repository does not exist or may require 'docker login'";
        assert!(explicar_erro_do_docker(stderr).starts_with("a imagem do app não foi encontrada"));
    }

    #[test]
    fn erro_desconhecido_mostra_so_as_linhas_de_erro() {
        let stderr =
            " Container a Creating\n Container a Created\nError response from daemon: algo novo\n";
        assert_eq!(
            explicar_erro_do_docker(stderr),
            "Error response from daemon: algo novo"
        );
    }
}
