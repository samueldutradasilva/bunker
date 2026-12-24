//! O arquivo que lembra quais apps estão instalados.
//!
//! O estado real dos contêineres vem sempre do Docker (T05). Este arquivo
//! só guarda o que o Docker não sabe: que versão do manifesto foi
//! instalada. Ele tem um número de formato desde a primeira versão, e
//! campos desconhecidos são ignorados na leitura: depois de uma volta de
//! versão do sistema (decisão 0003), a versão anterior do Bunker ainda
//! consegue lê-lo.

use bunker_core::manifesto::Permissao;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const FORMATO_ATUAL: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArquivoDeEstado {
    pub formato: u32,
    #[serde(default)]
    pub apps: BTreeMap<String, AppInstalado>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInstalado {
    pub versao: String,
    /// Endereço HTTPS pelo Tailscale, quando publicado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endereco: Option<String>,
    /// Por que o app ficou sem endereço, quando ficou.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aviso: Option<String>,
    /// O dono mandou parar (`bunker apps parar`). Contêineres parados
    /// assim não contam como problema.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub parado: bool,
    /// As permissões especiais que o dono confirmou. Vazio também num app
    /// instalado antes de este campo existir: a próxima atualização pergunta.
    #[serde(default, deserialize_with = "so_as_conhecidas")]
    pub permissoes: Vec<Permissao>,
}

/// Nome de permissão de uma versão mais nova do Bunker é ignorado, em vez de
/// impedir a leitura do estado inteiro.
fn so_as_conhecidas<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Permissao>, D::Error> {
    let nomes = Vec::<String>::deserialize(d)?;
    Ok(nomes
        .iter()
        .filter_map(|n| Permissao::pelo_nome(n))
        .collect())
}

impl Default for ArquivoDeEstado {
    fn default() -> Self {
        Self {
            formato: FORMATO_ATUAL,
            apps: BTreeMap::new(),
        }
    }
}

impl ArquivoDeEstado {
    /// Lê o arquivo; se ele ainda não existe, começa vazio.
    pub fn ler(caminho: &Path) -> std::io::Result<Self> {
        match std::fs::read_to_string(caminho) {
            Ok(texto) => serde_json::from_str(&texto)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    /// Grava num arquivo temporário e troca de nome: se o servidor cair no
    /// meio, fica o arquivo antigo inteiro, nunca um pela metade.
    pub fn gravar(&self, caminho: &Path) -> std::io::Result<()> {
        let temporario = caminho.with_extension("tmp");
        let texto = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(&temporario, texto)?;
        std::fs::rename(&temporario, caminho)
    }
}
