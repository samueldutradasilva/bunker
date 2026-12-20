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

impl Permissao {
    pub const TODAS: [Permissao; 1] = [Permissao::RedeDoHost];

    /// Nome usado no manifesto, na API e na linha de comando.
    pub fn nome(self) -> &'static str {
        match self {
            Permissao::RedeDoHost => "rede-do-host",
        }
    }

    /// O que a permissão deixa o app fazer, em palavras do dono.
    pub fn explicacao(self) -> &'static str {
        match self {
            Permissao::RedeDoHost => {
                "o app usa a rede do servidor diretamente: enxerga os aparelhos da casa e pode abrir portas em todas as interfaces, sem o isolamento do Docker"
            }
        }
    }

    /// Lê o nome; `None` para um nome que não existe.
    pub fn pelo_nome(nome: &str) -> Option<Permissao> {
        Self::TODAS.into_iter().find(|p| p.nome() == nome)
    }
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
    /// Número do usuário (uid) com que o contêiner grava nas pastas de
    /// dados. O Bunker cria essas pastas já com esse dono. Sem o campo, as
    /// pastas ficam com o dono do `bunkerd`.
    #[serde(default)]
    pub dono_dos_dados: Option<u32>,
    /// Variáveis de ambiente secretas (senhas, chaves) que o Bunker gera na
    /// instalação e entrega a todos os serviços do app. Nunca ficam no
    /// catálogo.
    #[serde(default)]
    pub segredos: Vec<String>,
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

impl Manifesto {
    /// As subpastas `./x` que o compose monta. Só faz sentido depois de
    /// validado: aqui não se checa nada, só se coleta.
    pub fn subpastas_de_dados(&self) -> Vec<String> {
        use yaml_serde::Value;
        let mut pastas = Vec::new();
        let servicos = self
            .compose
            .get("services")
            .and_then(Value::as_mapping)
            .into_iter()
            .flat_map(|m| m.values());
        for servico in servicos {
            let volumes = servico.get("volumes").and_then(Value::as_sequence);
            for volume in volumes.into_iter().flatten() {
                let origem = match volume {
                    Value::String(s) => s.split_once(':').map(|(o, _)| o.to_string()),
                    Value::Mapping(m) => m.get("source").and_then(Value::as_str).map(String::from),
                    _ => None,
                };
                if let Some(resto) = origem.as_deref().and_then(|o| o.strip_prefix("./")) {
                    let limpo = resto.trim_end_matches('/').to_string();
                    if !pastas.contains(&limpo) {
                        pastas.push(limpo);
                    }
                }
            }
        }
        pastas
    }
}
