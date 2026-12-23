//! Guarda o painel do dono, com o anterior para o "desfazer".

use bunker_core::painel::Painel;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Default, Serialize, Deserialize)]
struct Guardado {
    formato: u32,
    atual: Painel,
    anterior: Painel,
}

pub struct Paineis {
    arquivo: PathBuf,
    /// Uma mudança por vez: ler, mudar e gravar sem outra no meio.
    trava: Mutex<()>,
}

impl Paineis {
    pub fn new(dados: &Path) -> Self {
        Self {
            arquivo: dados.join("painel.json"),
            trava: Mutex::new(()),
        }
    }

    /// Arquivo ausente, estragado ou com um bloco que esta versão não
    /// conhece vira o painel padrão: é só aparência, não vale um erro.
    fn ler(&self) -> Guardado {
        std::fs::read_to_string(&self.arquivo)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn atual(&self) -> Painel {
        self.ler().atual
    }

    fn trocar(&self, escolher: impl FnOnce(&Guardado) -> Painel) -> io::Result<Painel> {
        let _trava = self.trava.lock().unwrap();
        let guardado = self.ler();
        let novo = escolher(&guardado);
        // Repetir o mesmo pedido não gasta o "desfazer".
        if novo == guardado.atual {
            return Ok(novo);
        }
        let texto = serde_json::to_string(&Guardado {
            formato: 1,
            atual: novo.clone(),
            anterior: guardado.atual,
        })?;
        let temporario = self.arquivo.with_extension("tmp");
        std::fs::write(&temporario, texto)?;
        std::fs::rename(&temporario, &self.arquivo)?;
        Ok(novo)
    }

    pub fn ajustar(&self, novo: Painel) -> io::Result<Painel> {
        self.trocar(|_| novo)
    }

    pub fn desfazer(&self) -> io::Result<Painel> {
        self.trocar(|g| g.anterior.clone())
    }

    pub fn voltar_ao_padrao(&self) -> io::Result<Painel> {
        self.trocar(|_| Painel::default())
    }
}
