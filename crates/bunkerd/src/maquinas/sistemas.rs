//! Baixar, conferir e apagar os sistemas das máquinas (decisão 0022).
//!
//! Quem baixa é o `curl`. O arquivo só ganha o nome definitivo depois de
//! bater com o SHA-256 da lista: o que não se chama `.parcial` foi conferido.

use crate::apps::executor::{Comando, Executor};
use bunker_core::api::{SistemaDisponivel, SituacaoDoSistema};
use bunker_core::sistemas::Sistema;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

/// Espaço que sobra para os apps depois do download.
const RESERVA: u64 = 2 << 30;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ErroSistema {
    #[error("esse sistema não está na lista")]
    ForaDaLista,
    #[error("esse sistema já foi baixado")]
    JaBaixado,
    #[error("já há um sistema sendo baixado; espere ele terminar")]
    Ocupado,
    #[error("não cabe no disco: faltam {} GB livres, contando 2 GB de folga para os apps", .faltam.div_ceil(1 << 30))]
    SemEspaco { faltam: u64 },
    #[error("não consegui mexer na pasta dos sistemas: {0}")]
    Pasta(String),
}

/// Um download que anda ou que já acabou. O resultado fica aqui até o dono
/// tentar de novo ou apagar.
struct Download {
    tarefa: JoinHandle<()>,
    conferindo: Arc<AtomicBool>,
    erro: Arc<OnceLock<String>>,
}

pub struct Sistemas {
    lista: Vec<Sistema>,
    pasta: PathBuf,
    executor: Arc<dyn Executor>,
    livre: fn(&Path) -> std::io::Result<u64>,
    /// A trava vale para baixar e apagar: um nunca começa no meio do outro.
    downloads: Mutex<BTreeMap<String, Download>>,
}

impl Sistemas {
    pub fn new(lista: Vec<Sistema>, dados: &Path, executor: Arc<dyn Executor>) -> Self {
        Self {
            lista,
            pasta: dados.join("sistemas"),
            executor,
            livre: crate::recursos::disco_livre,
            downloads: Mutex::default(),
        }
    }

    /// Para testes: outra medida do disco.
    pub fn com_disco_livre(mut self, livre: fn(&Path) -> std::io::Result<u64>) -> Self {
        self.livre = livre;
        self
    }

    fn achar(&self, id: &str) -> Result<&Sistema, ErroSistema> {
        self.lista
            .iter()
            .find(|s| s.id == id)
            .ok_or(ErroSistema::ForaDaLista)
    }

    fn pronto(&self, s: &Sistema) -> PathBuf {
        let fim = if s.pronto { "qcow2" } else { "iso" };
        self.pasta.join(&s.id).join(format!("{}.{fim}", s.versao))
    }

    fn parcial(&self, s: &Sistema) -> PathBuf {
        self.pasta.join(&s.id).join(format!("{}.parcial", s.versao))
    }

    /// Um sistema já baixado e conferido, com o arquivo dele.
    pub fn para_instalar(&self, id: &str) -> Option<(&Sistema, PathBuf)> {
        let s = self.achar(id).ok()?;
        let arquivo = self.pronto(s);
        if !arquivo.is_file() {
            return None;
        }
        for pasta in [&self.pasta, &self.pasta.join(&s.id)] {
            abrir_passagem(pasta).ok()?;
        }
        Some((s, arquivo))
    }

    pub async fn listar(&self) -> Vec<SistemaDisponivel> {
        let downloads = self.downloads.lock().await;
        self.lista
            .iter()
            .map(|s| SistemaDisponivel {
                id: s.id.clone(),
                nome: s.rotulo(),
                pronto: s.pronto,
                tamanho: s.tamanho,
                ocupado: ocupado(&self.pasta.join(&s.id)),
                situacao: self.situacao(s, downloads.get(&s.id)),
            })
            .collect()
    }

    fn situacao(&self, s: &Sistema, download: Option<&Download>) -> SituacaoDoSistema {
        match download {
            Some(d) if !d.tarefa.is_finished() => {
                if d.conferindo.load(Ordering::Relaxed) {
                    SituacaoDoSistema::Conferindo
                } else {
                    let bytes = tamanho(&self.parcial(s));
                    SituacaoDoSistema::Baixando { bytes }
                }
            }
            _ if self.pronto(s).is_file() => SituacaoDoSistema::Pronto,
            Some(d) => SituacaoDoSistema::Falhou {
                motivo: d
                    .erro
                    .get()
                    .cloned()
                    .unwrap_or_else(|| "o download parou por um defeito do Bunker".into()),
            },
            None => SituacaoDoSistema::PorBaixar,
        }
    }

    /// Confere e põe para andar; volta logo (decisão 0016).
    pub async fn baixar(&self, id: &str) -> Result<(), ErroSistema> {
        let s = self.achar(id)?;
        let mut downloads = self.downloads.lock().await;
        if downloads.values().any(|d| !d.tarefa.is_finished()) {
            return Err(ErroSistema::Ocupado);
        }
        if self.pronto(s).is_file() {
            return Err(ErroSistema::JaBaixado);
        }
        let pasta = |e: std::io::Error| ErroSistema::Pasta(e.to_string());
        std::fs::create_dir_all(self.pasta.join(&s.id)).map_err(pasta)?;
        let preciso = s.tamanho.saturating_sub(tamanho(&self.parcial(s))) + RESERVA;
        let livre = (self.livre)(&self.pasta).map_err(pasta)?;
        if livre < preciso {
            return Err(ErroSistema::SemEspaco {
                faltam: preciso - livre,
            });
        }
        let conferindo = Arc::new(AtomicBool::new(false));
        let erro = Arc::new(OnceLock::new());
        let tarefa = tokio::spawn({
            let (conferindo, erro) = (conferindo.clone(), erro.clone());
            let (executor, s) = (self.executor.clone(), s.clone());
            let (parcial, pronto) = (self.parcial(&s), self.pronto(&s));
            async move {
                match trazer(executor, &s, &parcial, &pronto, &conferindo).await {
                    Ok(()) => tracing::info!("sistema {} {} baixado e conferido", s.id, s.versao),
                    Err(e) => {
                        tracing::error!("sistema {}: {e}", s.id);
                        let _ = erro.set(e);
                    }
                }
            }
        });
        downloads.insert(
            id.to_string(),
            Download {
                tarefa,
                conferindo,
                erro,
            },
        );
        Ok(())
    }

    /// Apaga o que houver do sistema. Se ele está sendo baixado, para antes.
    pub async fn apagar(&self, id: &str) -> Result<(), ErroSistema> {
        let s = self.achar(id)?;
        let mut downloads = self.downloads.lock().await;
        if let Some(d) = downloads.remove(id) {
            d.tarefa.abort();
            // Espera o fim: a tarefa não pode gravar depois de a pasta sumir.
            let _ = d.tarefa.await;
        }
        match std::fs::remove_dir_all(self.pasta.join(&s.id)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(ErroSistema::Pasta(e.to_string()))
            }
            _ => Ok(()),
        }
    }
}

/// Deixa o QEMU, que é outro usuário, atravessar a pasta sem poder listá-la.
/// Quem não é o QEMU para antes, em `/var/lib/bunker` (preparar-maquinas.sh).
pub(super) fn abrir_passagem(pasta: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(pasta, std::fs::Permissions::from_mode(0o711))
}

fn tamanho(arquivo: &Path) -> u64 {
    std::fs::metadata(arquivo).map_or(0, |m| m.len())
}

/// Tudo o que há na pasta do sistema, também um pedaço ou uma versão antiga.
fn ocupado(pasta: &Path) -> u64 {
    std::fs::read_dir(pasta)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| tamanho(&e.path()))
        .sum()
}

async fn trazer(
    executor: Arc<dyn Executor>,
    s: &Sistema,
    parcial: &Path,
    pronto: &Path,
    conferindo: &AtomicBool,
) -> Result<(), String> {
    // Uma conexão que caiu continua de onde parou. Só desiste quando nenhum
    // endereço trouxe nem um byte a mais.
    while tamanho(parcial) < s.tamanho {
        let antes = tamanho(parcial);
        let mut recusas = Vec::new();
        for endereco in &s.enderecos {
            let saida = executor
                .executar(curl(endereco, s.tamanho, parcial))
                .await
                .map_err(|e| format!("não consegui rodar o curl: {e}"))?;
            if saida.sucesso {
                break;
            }
            recusas.push(saida.stderr.trim().to_string());
        }
        if tamanho(parcial) <= antes {
            return Err(format!(
                "não consegui baixar. Ao tentar de novo, continua de onde parou.\n{}",
                recusas.join("\n")
            ));
        }
    }
    conferindo.store(true, Ordering::Relaxed);
    let arquivo = parcial.to_path_buf();
    let soma = tokio::task::spawn_blocking(move || sha256(&arquivo))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("não consegui ler o arquivo baixado: {e}"))?;
    if soma != s.sha256 {
        let _ = std::fs::remove_file(parcial);
        return Err(
            "o arquivo que chegou não é igual ao oficial e foi apagado. Tente de novo; \
             se repetir, desconfie da conexão."
                .into(),
        );
    }
    std::fs::rename(parcial, pronto).map_err(|e| format!("não consegui guardar o arquivo: {e}"))?;
    // Versões antigas e pedaços delas: a lista só oferece a atual.
    for outro in std::fs::read_dir(pronto.parent().expect("dentro da pasta do sistema"))
        .into_iter()
        .flatten()
        .flatten()
    {
        if outro.path() != pronto {
            let _ = std::fs::remove_file(outro.path());
        }
    }
    Ok(())
}

fn curl(endereco: &str, tamanho: u64, destino: &Path) -> Comando {
    let limite = tamanho.to_string();
    let destino = destino.to_string_lossy();
    let args = [
        "--disable", // sem ~/.curlrc
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        // Os sites oficiais mandam para espelhos: só HTTPS, no caminho todo.
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--connect-timeout",
        "20",
        // Um minuto quase parado conta como queda.
        "--speed-limit",
        "1000",
        "--speed-time",
        "60",
        "--max-filesize",
        &limite,
        "--continue-at",
        "-",
        "--output",
        &destino,
        "--url",
        endereco,
    ];
    Comando {
        programa: "curl".into(),
        args: args.map(String::from).to_vec(),
    }
}

fn sha256(arquivo: &Path) -> std::io::Result<String> {
    let mut arquivo = std::fs::File::open(arquivo)?;
    let mut soma = Sha256::new();
    let mut pedaco = vec![0; 1 << 20];
    loop {
        match arquivo.read(&mut pedaco)? {
            0 => break,
            n => soma.update(&pedaco[..n]),
        }
    }
    Ok(soma.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
