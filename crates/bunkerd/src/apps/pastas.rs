//! Onde ficam os arquivos do Bunker, e como criá-los sem cair em links
//! simbólicos.
//!
//! ```text
//! <raiz>/
//!   estado.json                 apps instalados
//!   apps/<id>/<subpasta>        dados do app (o que o app grava)
//!   compose/<id>/               compose instalado e .env vazio (só o Bunker grava)
//! ```
//!
//! Os dados ficam separados do compose de propósito: o app escreve nas
//! subpastas de dados e nunca consegue tocar no arquivo que define o que
//! ele mesmo pode fazer.

use std::io;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Pastas {
    raiz: PathBuf,
}

impl Pastas {
    pub fn new(raiz: impl Into<PathBuf>) -> Self {
        Self { raiz: raiz.into() }
    }

    pub fn raiz(&self) -> &Path {
        &self.raiz
    }

    pub fn arquivo_de_estado(&self) -> PathBuf {
        self.raiz.join("estado.json")
    }

    pub fn dados(&self, id: &str) -> PathBuf {
        self.raiz.join("apps").join(id)
    }

    pub fn compose(&self, id: &str) -> PathBuf {
        self.raiz.join("compose").join(id)
    }

    /// Cria `relativo` dentro da raiz, recusando qualquer componente que
    /// já exista como link simbólico. Sem isso, um link deixado na pasta
    /// de dados (por um app ou por uma instalação antiga) faria o Docker
    /// montar uma pasta qualquer do servidor.
    pub fn criar_sem_links(&self, relativo: &Path) -> Result<PathBuf, ErroPasta> {
        let mut atual = self.raiz.clone();
        criar_se_faltar(&atual)?;
        for componente in relativo.components() {
            let Component::Normal(parte) = componente else {
                return Err(ErroPasta::CaminhoInvalido(relativo.to_path_buf()));
            };
            atual.push(parte);
            criar_se_faltar(&atual)?;
        }
        Ok(atual)
    }

    /// Apaga uma pasta que o Bunker criou, só se ela estiver dentro da raiz
    /// e não for um link.
    pub fn apagar(&self, pasta: &Path) -> Result<(), ErroPasta> {
        if !pasta.starts_with(&self.raiz) || pasta == self.raiz {
            return Err(ErroPasta::CaminhoInvalido(pasta.to_path_buf()));
        }
        match std::fs::symlink_metadata(pasta) {
            Ok(m) if m.file_type().is_symlink() => Err(ErroPasta::Link(pasta.to_path_buf())),
            Ok(_) => std::fs::remove_dir_all(pasta).map_err(ErroPasta::Io),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(ErroPasta::Io(e)),
        }
    }
}

fn criar_se_faltar(pasta: &Path) -> Result<(), ErroPasta> {
    match std::fs::symlink_metadata(pasta) {
        Ok(m) if m.file_type().is_symlink() => Err(ErroPasta::Link(pasta.to_path_buf())),
        Ok(m) if m.is_dir() => Ok(()),
        Ok(_) => Err(ErroPasta::NaoEPasta(pasta.to_path_buf())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            std::fs::create_dir(pasta).map_err(ErroPasta::Io)
        }
        Err(e) => Err(ErroPasta::Io(e)),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ErroPasta {
    #[error("{0} é um link simbólico; por segurança o Bunker não segue links")]
    Link(PathBuf),
    #[error("{0} existe e não é uma pasta")]
    NaoEPasta(PathBuf),
    #[error("caminho inválido: {0}")]
    CaminhoInvalido(PathBuf),
    #[error("erro de disco: {0}")]
    Io(#[from] io::Error),
}
