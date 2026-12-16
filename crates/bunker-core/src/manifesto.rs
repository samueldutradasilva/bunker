//! O manifesto: como um app se descreve para o Bunker.
//!
//! Cada app do catálogo é uma pasta com dois arquivos:
//!
//! - `bunker.toml`: os metadados (nome, versão, porta web, permissões);
//! - `docker-compose.yml`: como o Docker sobe os contêineres do app.
//!
//! Este módulo só **lê** os arquivos. Decidir se o manifesto é seguro é
//! trabalho do módulo `validacao`, que nunca toca no disco.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Nome do arquivo de metadados dentro da pasta do app.
pub const ARQUIVO_METADADOS: &str = "bunker.toml";
/// Nome do arquivo Compose dentro da pasta do app.
pub const ARQUIVO_COMPOSE: &str = "docker-compose.yml";

/// Poderes especiais que um app pode pedir. Cada um aparece como aviso
/// para o dono antes da instalação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permissao {
    /// O app usa a rede do servidor diretamente (`network_mode: host`),
    /// por exemplo para encontrar aparelhos da casa.
    RedeDoHost,
}

/// Conteúdo de `bunker.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadados {
    /// Identificador curto: letras minúsculas, números e hífen.
    pub id: String,
    pub nome: String,
    pub descricao: String,
    pub versao: String,
    /// Porta do servidor (em 127.0.0.1) onde a interface web do app atende.
    pub porta_web: u16,
    #[serde(default)]
    pub permissoes: Vec<Permissao>,
}

/// Um manifesto lido do disco, ainda não validado.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifesto {
    pub metadados: Metadados,
    /// O Compose como árvore YAML genérica. Não convertemos para structs
    /// porque o validador precisa enxergar **qualquer** chave, inclusive
    /// as que não conhecemos.
    pub compose: yaml_serde::Value,
}

#[derive(Debug, thiserror::Error)]
pub enum ErroLeitura {
    #[error("não consegui ler {arquivo}: {causa}")]
    Arquivo {
        arquivo: String,
        causa: std::io::Error,
    },
    #[error("{ARQUIVO_METADADOS} inválido: {0}")]
    Metadados(#[from] toml::de::Error),
    #[error("{ARQUIVO_COMPOSE} inválido: {0}")]
    Compose(#[from] yaml_serde::Error),
}

impl Manifesto {
    /// Lê os dois arquivos a partir de textos já carregados.
    pub fn de_textos(metadados: &str, compose: &str) -> Result<Self, ErroLeitura> {
        Ok(Self {
            metadados: toml::from_str(metadados)?,
            compose: yaml_serde::from_str(compose)?,
        })
    }

    /// Lê a pasta de um app.
    pub fn ler_pasta(pasta: &Path) -> Result<Self, ErroLeitura> {
        let ler = |nome: &str| {
            let caminho = pasta.join(nome);
            std::fs::read_to_string(&caminho).map_err(|causa| ErroLeitura::Arquivo {
                arquivo: caminho.display().to_string(),
                causa,
            })
        };
        Self::de_textos(&ler(ARQUIVO_METADADOS)?, &ler(ARQUIVO_COMPOSE)?)
    }
}
