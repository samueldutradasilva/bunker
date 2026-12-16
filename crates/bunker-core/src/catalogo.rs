//! O catálogo: a lista de apps que o Bunker sabe instalar.
//!
//! É uma pasta com uma subpasta por app. Cada manifesto é lido e validado
//! ao carregar; o que falhar fica de fora, com o motivo guardado para o
//! log. Um manifesto ruim nunca derruba o daemon.

use crate::manifesto::{ARQUIVO_COMPOSE, ARQUIVO_METADADOS, Manifesto};
use crate::validacao::validar;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Apps aceitos, por id (ordenados, para a listagem ser estável).
#[derive(Debug, Default, Clone)]
pub struct Catalogo {
    apps: BTreeMap<String, Manifesto>,
}

/// Uma pasta do catálogo que ficou de fora, e por quê.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recusado {
    pub pasta: PathBuf,
    pub motivos: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
#[error("não consegui abrir o catálogo em {pasta}: {causa}")]
pub struct ErroCatalogo {
    pub pasta: PathBuf,
    pub causa: std::io::Error,
}

impl Catalogo {
    /// Lê todas as subpastas de `raiz`. Devolve o catálogo com os apps
    /// válidos e a lista dos recusados.
    pub fn carregar(raiz: &Path) -> Result<(Self, Vec<Recusado>), ErroCatalogo> {
        let erro = |causa| ErroCatalogo {
            pasta: raiz.to_path_buf(),
            causa,
        };
        let mut pastas: Vec<PathBuf> = std::fs::read_dir(raiz)
            .map_err(erro)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir())
            .collect();
        pastas.sort();

        let mut catalogo = Self::default();
        let mut recusados = Vec::new();
        for pasta in pastas {
            match Self::avaliar(&pasta) {
                Ok(m) => {
                    if catalogo.apps.contains_key(&m.metadados.id) {
                        recusados.push(Recusado {
                            pasta,
                            motivos: vec![format!("id \"{}\" repetido", m.metadados.id)],
                        });
                    } else {
                        catalogo.apps.insert(m.metadados.id.clone(), m);
                    }
                }
                Err(motivos) => recusados.push(Recusado { pasta, motivos }),
            }
        }
        Ok((catalogo, recusados))
    }

    fn avaliar(pasta: &Path) -> Result<Manifesto, Vec<String>> {
        // Um link simbólico faria o Bunker ler um arquivo fora do catálogo.
        for caminho in [
            pasta.to_path_buf(),
            pasta.join(ARQUIVO_METADADOS),
            pasta.join(ARQUIVO_COMPOSE),
        ] {
            let e_link = std::fs::symlink_metadata(&caminho)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);
            if e_link {
                return Err(vec![format!(
                    "{} é um link simbólico; o catálogo só aceita arquivos e pastas de verdade",
                    caminho.display()
                )]);
            }
        }
        let m = Manifesto::ler_pasta(pasta).map_err(|e| vec![e.to_string()])?;
        let mut motivos: Vec<String> = validar(&m).iter().map(ToString::to_string).collect();
        let nome_da_pasta = pasta.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if nome_da_pasta != m.metadados.id {
            motivos.push(format!(
                "a pasta \"{nome_da_pasta}\" precisa ter o mesmo nome do id \"{}\"",
                m.metadados.id
            ));
        }
        if motivos.is_empty() {
            Ok(m)
        } else {
            Err(motivos)
        }
    }

    pub fn apps(&self) -> impl Iterator<Item = &Manifesto> {
        self.apps.values()
    }

    pub fn obter(&self, id: &str) -> Option<&Manifesto> {
        self.apps.get(id)
    }
}
