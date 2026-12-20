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

    /// Apaga `relativo` (por exemplo `apps/<id>`) dentro da raiz. Recusa
    /// `..`, `.` e caminhos absolutos, e recusa se qualquer pasta do caminho
    /// for um link simbólico: sem isso, um link em `<raiz>/apps` faria o
    /// Bunker apagar uma pasta qualquer do servidor. Links *dentro* da pasta
    /// apagada são removidos, nunca seguidos (`remove_dir_all` não segue).
    pub fn apagar(&self, relativo: &Path) -> Result<(), ErroPasta> {
        let componentes: Vec<_> = relativo.components().collect();
        if componentes.is_empty()
            || componentes
                .iter()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(ErroPasta::CaminhoInvalido(relativo.to_path_buf()));
        }
        let mut atual = self.raiz.clone();
        for componente in componentes {
            atual.push(componente);
            match std::fs::symlink_metadata(&atual) {
                Ok(m) if m.file_type().is_symlink() => return Err(ErroPasta::Link(atual)),
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(ErroPasta::Io(e)),
            }
        }
        if !std::fs::symlink_metadata(&atual)
            .map_err(ErroPasta::Io)?
            .is_dir()
        {
            return Err(ErroPasta::NaoEPasta(atual));
        }
        std::fs::remove_dir_all(&atual).map_err(ErroPasta::Io)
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

#[cfg(test)]
mod testes {
    use super::*;
    use std::os::unix::fs::symlink;

    fn raiz_com_vitima() -> (tempfile::TempDir, tempfile::TempDir, Pastas) {
        let raiz = tempfile::tempdir().unwrap();
        let fora = tempfile::tempdir().unwrap();
        std::fs::write(fora.path().join("importante.txt"), "não apague").unwrap();
        let pastas = Pastas::new(raiz.path());
        (raiz, fora, pastas)
    }

    #[test]
    fn apaga_a_pasta_de_dados_do_app() {
        let (raiz, _fora, p) = raiz_com_vitima();
        p.criar_sem_links(Path::new("apps/x/dados")).unwrap();
        std::fs::write(raiz.path().join("apps/x/dados/a.txt"), "1").unwrap();
        p.apagar(Path::new("apps/x")).unwrap();
        assert!(!raiz.path().join("apps/x").exists());
        assert!(raiz.path().join("apps").is_dir(), "só a pasta do app sai");
    }

    #[test]
    fn pasta_que_nao_existe_nao_e_erro() {
        let (_raiz, _fora, p) = raiz_com_vitima();
        p.apagar(Path::new("apps/nunca-existiu")).unwrap();
    }

    #[test]
    fn recusa_ponto_ponto_ponto_e_caminho_absoluto() {
        let (_raiz, fora, p) = raiz_com_vitima();
        // `apps/./x` não entra: o Rust já lê como `apps/x`, que é legítimo.
        for ruim in [
            "apps/../..",
            "apps/x/..",
            "..",
            ".",
            "",
            fora.path().to_str().unwrap(),
        ] {
            let r = p.apagar(Path::new(ruim));
            assert!(
                matches!(r, Err(ErroPasta::CaminhoInvalido(_))),
                "{ruim}: {r:?}"
            );
        }
        assert!(fora.path().join("importante.txt").is_file());
    }

    #[test]
    fn recusa_link_no_meio_do_caminho() {
        let (raiz, fora, p) = raiz_com_vitima();
        std::fs::create_dir(fora.path().join("x")).unwrap();
        std::fs::write(fora.path().join("x/importante.txt"), "não apague").unwrap();
        symlink(fora.path(), raiz.path().join("apps")).unwrap();
        let r = p.apagar(Path::new("apps/x"));
        assert!(matches!(r, Err(ErroPasta::Link(_))), "{r:?}");
        assert!(fora.path().join("x/importante.txt").is_file());
    }

    #[test]
    fn recusa_link_no_fim_do_caminho() {
        let (raiz, fora, p) = raiz_com_vitima();
        std::fs::create_dir(raiz.path().join("apps")).unwrap();
        symlink(fora.path(), raiz.path().join("apps/x")).unwrap();
        let r = p.apagar(Path::new("apps/x"));
        assert!(matches!(r, Err(ErroPasta::Link(_))), "{r:?}");
        assert!(fora.path().join("importante.txt").is_file());
    }

    #[test]
    fn link_dentro_da_pasta_e_removido_sem_seguir() {
        let (raiz, fora, p) = raiz_com_vitima();
        p.criar_sem_links(Path::new("apps/x")).unwrap();
        symlink(fora.path(), raiz.path().join("apps/x/atalho")).unwrap();
        p.apagar(Path::new("apps/x")).unwrap();
        assert!(!raiz.path().join("apps/x").exists());
        assert!(fora.path().join("importante.txt").is_file());
    }
}
