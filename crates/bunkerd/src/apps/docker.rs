//! Ler o Docker: estado dos contêineres e últimas linhas de log.
//!
//! As ações (subir, parar) passam pelo `docker compose`; a leitura passa
//! pela API do Docker (decisão 0004), filtrando pelo rótulo que o Compose
//! põe em todo contêiner do projeto. Nunca se lê o texto do
//! `docker compose ps`, cujo formato muda entre versões (compose #11784).

use super::executor::Futuro;
use bollard::Docker;
use bollard::query_parameters::{ListContainersOptionsBuilder, LogsOptionsBuilder};
use futures_util::{Stream, StreamExt};
use std::pin::Pin;

/// Linhas de log chegando ao vivo. Termina quando o contêiner para ou
/// quando quem lê larga o fluxo (o cliente desconectou).
pub type FluxoDeLinhas = Pin<Box<dyn Stream<Item = String> + Send>>;
use std::collections::HashMap;

/// Situação de um contêiner, já interpretada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SituacaoDoConteiner {
    Rodando,
    /// Rodando, mas o healthcheck do próprio app diz que não está bem.
    Doente,
    /// O Docker está reiniciando o contêiner depois de uma queda.
    Reiniciando,
    /// Parou; `codigo` é o código de saída do processo principal.
    Parado {
        codigo: i64,
    },
    /// Criado, pausado, removendo, morto ou outro estado incomum.
    Outro(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoConteiner {
    pub nome: String,
    pub situacao: SituacaoDoConteiner,
}

pub trait LeitorDocker: Send + Sync {
    /// Contêineres do projeto Compose `projeto` (inclusive os parados).
    fn conteineres<'a>(
        &'a self,
        projeto: &'a str,
    ) -> Futuro<'a, Result<Vec<InfoConteiner>, String>>;
    /// As últimas `n` linhas e, depois, cada linha nova, até o fluxo ser
    /// largado.
    fn acompanhar(&self, conteiner: &str, n: usize) -> FluxoDeLinhas;
    /// Últimas `n` linhas de log (saída e erro) de um contêiner.
    fn ultimas_linhas<'a>(
        &'a self,
        conteiner: &'a str,
        n: usize,
    ) -> Futuro<'a, Result<Vec<String>, String>>;
}

/// Lê o Docker de verdade, pelo socket local.
pub struct LeitorBollard {
    docker: Option<Docker>,
}

impl LeitorBollard {
    /// Não falha: sem Docker, cada leitura devolve o motivo.
    pub fn conectar() -> Self {
        Self {
            docker: Docker::connect_with_local_defaults().ok(),
        }
    }

    fn docker(&self) -> Result<&Docker, String> {
        self.docker
            .as_ref()
            .ok_or_else(|| "não consegui conectar ao Docker".to_string())
    }
}

impl LeitorDocker for LeitorBollard {
    fn conteineres<'a>(
        &'a self,
        projeto: &'a str,
    ) -> Futuro<'a, Result<Vec<InfoConteiner>, String>> {
        Box::pin(async move {
            let docker = self.docker()?;
            let mut filtros = HashMap::new();
            filtros.insert(
                "label".to_string(),
                vec![format!("com.docker.compose.project={projeto}")],
            );
            let opcoes = ListContainersOptionsBuilder::default()
                .all(true)
                .filters(&filtros)
                .build();
            let lista = docker
                .list_containers(Some(opcoes))
                .await
                .map_err(|e| format!("o Docker não respondeu: {e}"))?;
            let mut infos = Vec::new();
            for resumo in lista {
                let Some(id) = resumo.id else { continue };
                let nome = resumo
                    .names
                    .and_then(|n| n.into_iter().next())
                    .unwrap_or_else(|| id.clone())
                    .trim_start_matches('/')
                    .to_string();
                let detalhe = docker
                    .inspect_container(&id, None)
                    .await
                    .map_err(|e| format!("o Docker não respondeu sobre {nome}: {e}"))?;
                let estado = detalhe.state.unwrap_or_default();
                let saude = estado
                    .health
                    .and_then(|h| h.status)
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                let situacao = if estado.restarting == Some(true) {
                    SituacaoDoConteiner::Reiniciando
                } else if estado.running == Some(true) {
                    if saude == "unhealthy" {
                        SituacaoDoConteiner::Doente
                    } else {
                        SituacaoDoConteiner::Rodando
                    }
                } else {
                    match estado.status.map(|s| s.to_string()).as_deref() {
                        Some("exited") => SituacaoDoConteiner::Parado {
                            codigo: estado.exit_code.unwrap_or_default(),
                        },
                        outro => SituacaoDoConteiner::Outro(outro.unwrap_or("?").to_string()),
                    }
                };
                infos.push(InfoConteiner { nome, situacao });
            }
            infos.sort_by(|a, b| a.nome.cmp(&b.nome));
            Ok(infos)
        })
    }

    fn acompanhar(&self, conteiner: &str, n: usize) -> FluxoDeLinhas {
        let Ok(docker) = self.docker().cloned() else {
            return Box::pin(futures_util::stream::once(async {
                "não consegui conectar ao Docker".to_string()
            }));
        };
        let opcoes = LogsOptionsBuilder::default()
            .stdout(true)
            .stderr(true)
            .follow(true)
            .tail(&n.to_string())
            .build();
        let conteiner = conteiner.to_string();
        let fluxo = docker
            .logs(&conteiner, Some(opcoes))
            // Um erro do Docker encerra o fluxo; não há o que repetir.
            .take_while(|r| futures_util::future::ready(r.is_ok()))
            .filter_map(|r| async move { r.ok() })
            .flat_map(|pedaco| {
                let linhas: Vec<String> = String::from_utf8_lossy(&pedaco.into_bytes())
                    .lines()
                    .map(|l| l.trim_end().to_string())
                    .collect();
                futures_util::stream::iter(linhas)
            });
        Box::pin(fluxo)
    }

    fn ultimas_linhas<'a>(
        &'a self,
        conteiner: &'a str,
        n: usize,
    ) -> Futuro<'a, Result<Vec<String>, String>> {
        Box::pin(async move {
            let docker = self.docker()?;
            let opcoes = LogsOptionsBuilder::default()
                .stdout(true)
                .stderr(true)
                .tail(&n.to_string())
                .build();
            let mut fluxo = docker.logs(conteiner, Some(opcoes));
            let mut linhas = Vec::new();
            while let Some(pedaco) = fluxo.next().await {
                let pedaco =
                    pedaco.map_err(|e| format!("não consegui ler o log de {conteiner}: {e}"))?;
                linhas.extend(
                    String::from_utf8_lossy(&pedaco.into_bytes())
                        .lines()
                        .map(|l| l.trim_end().to_string()),
                );
            }
            let inicio = linhas.len().saturating_sub(n);
            Ok(linhas.split_off(inicio))
        })
    }
}

/// O estado de um app, do ponto de vista do dono.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoDoApp {
    Rodando,
    Parado,
    ComProblema { conteiner: String },
}

/// Resume os contêineres de um app num só estado.
///
/// `parado_pelo_dono` vem do arquivo de estado: depois de `bunker apps
/// parar`, os contêineres saem com códigos como 137 (SIGKILL) ou 143
/// (SIGTERM), que não são problema.
pub fn resumir(conteineres: &[InfoConteiner], parado_pelo_dono: bool) -> EstadoDoApp {
    use SituacaoDoConteiner::*;
    let problema = conteineres.iter().find(|c| match &c.situacao {
        Reiniciando | Doente => true,
        Outro(_) => !parado_pelo_dono,
        Parado { codigo } => !parado_pelo_dono && *codigo != 0,
        Rodando => false,
    });
    if let Some(c) = problema {
        return EstadoDoApp::ComProblema {
            conteiner: c.nome.clone(),
        };
    }
    if !conteineres.is_empty() && conteineres.iter().all(|c| c.situacao == Rodando) {
        EstadoDoApp::Rodando
    } else {
        EstadoDoApp::Parado
    }
}

#[cfg(test)]
mod testes {
    use super::SituacaoDoConteiner::*;
    use super::*;

    fn c(nome: &str, situacao: SituacaoDoConteiner) -> InfoConteiner {
        InfoConteiner {
            nome: nome.into(),
            situacao,
        }
    }

    #[test]
    fn todos_rodando_e_rodando() {
        assert_eq!(
            resumir(&[c("a", Rodando), c("b", Rodando)], false),
            EstadoDoApp::Rodando
        );
    }

    #[test]
    fn um_reiniciando_em_laco_e_problema_mesmo_com_outros_bem() {
        assert_eq!(
            resumir(&[c("db", Rodando), c("web", Reiniciando)], false),
            EstadoDoApp::ComProblema {
                conteiner: "web".into()
            }
        );
    }

    #[test]
    fn healthcheck_ruim_e_problema() {
        assert_eq!(
            resumir(&[c("web", Doente)], false),
            EstadoDoApp::ComProblema {
                conteiner: "web".into()
            }
        );
    }

    #[test]
    fn saiu_com_erro_sem_o_dono_parar_e_problema() {
        assert_eq!(
            resumir(&[c("web", Parado { codigo: 1 })], false),
            EstadoDoApp::ComProblema {
                conteiner: "web".into()
            }
        );
    }

    #[test]
    fn parado_pelo_dono_com_codigo_de_sinal_nao_e_problema() {
        assert_eq!(
            resumir(&[c("web", Parado { codigo: 137 })], true),
            EstadoDoApp::Parado
        );
        assert_eq!(
            resumir(&[c("web", Parado { codigo: 143 })], true),
            EstadoDoApp::Parado
        );
    }

    #[test]
    fn parado_pelo_dono_mas_reiniciando_ainda_e_problema() {
        assert_eq!(
            resumir(&[c("web", Reiniciando)], true),
            EstadoDoApp::ComProblema {
                conteiner: "web".into()
            }
        );
    }

    #[test]
    fn sem_conteineres_e_parado() {
        assert_eq!(resumir(&[], false), EstadoDoApp::Parado);
    }

    #[test]
    fn saida_limpa_e_parado() {
        assert_eq!(
            resumir(&[c("web", Parado { codigo: 0 })], false),
            EstadoDoApp::Parado
        );
    }
}

/// Para testes: devolve contêineres e logs combinados, por projeto.
#[derive(Default)]
pub struct LeitorFalso {
    conteineres: std::sync::Mutex<HashMap<String, Vec<InfoConteiner>>>,
    logs: std::sync::Mutex<HashMap<String, Vec<String>>>,
    fora_do_ar: std::sync::atomic::AtomicBool,
    /// Canais por onde o teste empurra linhas "ao vivo".
    ao_vivo: std::sync::Mutex<HashMap<String, Vec<tokio::sync::mpsc::UnboundedSender<String>>>>,
    /// Quantos fluxos ao vivo estão abertos agora.
    pub fluxos_abertos: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

/// Diminui o contador quando o fluxo é largado.
struct Contagem(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl Drop for Contagem {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

impl LeitorFalso {
    pub fn definir(&self, projeto: &str, conteineres: Vec<InfoConteiner>) {
        self.conteineres
            .lock()
            .unwrap()
            .insert(projeto.into(), conteineres);
    }

    pub fn definir_log(&self, conteiner: &str, linhas: &[&str]) {
        self.logs.lock().unwrap().insert(
            conteiner.into(),
            linhas.iter().map(|l| l.to_string()).collect(),
        );
    }

    /// Manda uma linha nova para quem estiver acompanhando `conteiner`.
    pub fn escrever(&self, conteiner: &str, linha: &str) {
        if let Some(canais) = self.ao_vivo.lock().unwrap().get_mut(conteiner) {
            canais.retain(|c| c.send(linha.to_string()).is_ok());
        }
    }

    /// Simula o Docker fora do ar.
    pub fn desligar(&self) {
        self.fora_do_ar
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

impl LeitorDocker for LeitorFalso {
    fn acompanhar(&self, conteiner: &str, n: usize) -> FluxoDeLinhas {
        let mut anteriores = self
            .logs
            .lock()
            .unwrap()
            .get(conteiner)
            .cloned()
            .unwrap_or_default();
        let anteriores = anteriores.split_off(anteriores.len().saturating_sub(n));
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.ao_vivo
            .lock()
            .unwrap()
            .entry(conteiner.to_string())
            .or_default()
            .push(tx);
        self.fluxos_abertos
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let contagem = Contagem(self.fluxos_abertos.clone());
        let novas = futures_util::stream::unfold((rx, contagem), |(mut rx, c)| async move {
            rx.recv().await.map(|linha| (linha, (rx, c)))
        });
        Box::pin(futures_util::stream::iter(anteriores).chain(novas))
    }

    fn conteineres<'a>(
        &'a self,
        projeto: &'a str,
    ) -> Futuro<'a, Result<Vec<InfoConteiner>, String>> {
        let resposta = if self.fora_do_ar.load(std::sync::atomic::Ordering::SeqCst) {
            Err("não consegui conectar ao Docker".to_string())
        } else {
            Ok(self
                .conteineres
                .lock()
                .unwrap()
                .get(projeto)
                .cloned()
                .unwrap_or_default())
        };
        Box::pin(async move { resposta })
    }

    fn ultimas_linhas<'a>(
        &'a self,
        conteiner: &'a str,
        n: usize,
    ) -> Futuro<'a, Result<Vec<String>, String>> {
        let mut linhas = self
            .logs
            .lock()
            .unwrap()
            .get(conteiner)
            .cloned()
            .unwrap_or_default();
        let inicio = linhas.len().saturating_sub(n);
        let linhas = linhas.split_off(inicio);
        Box::pin(async move { Ok(linhas) })
    }
}
