//! Cliente da API local do `bunkerd`, usado pela CLI.

use bunker_core::api::{AppDoCatalogo, Versao};
use bunker_core::endereco::EnderecoLocal;
use serde::de::DeserializeOwned;

/// Versão da CLI.
pub const VERSAO: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, thiserror::Error)]
pub enum ErroCliente {
    #[error("não consegui falar com o bunkerd em {endereco}. Ele está rodando? ({causa})")]
    SemConexao {
        endereco: EnderecoLocal,
        causa: reqwest::Error,
    },
    #[error("o bunkerd respondeu algo inesperado: {0}")]
    RespostaInesperada(reqwest::Error),
}

pub struct Cliente {
    endereco: EnderecoLocal,
    http: reqwest::Client,
}

impl Cliente {
    pub fn new(endereco: EnderecoLocal) -> Self {
        Self {
            endereco,
            http: reqwest::Client::new(),
        }
    }

    pub async fn versao(&self) -> Result<Versao, ErroCliente> {
        self.get("/versao").await
    }

    pub async fn catalogo(&self) -> Result<Vec<AppDoCatalogo>, ErroCliente> {
        self.get("/catalogo").await
    }

    async fn get<T: DeserializeOwned>(&self, caminho: &str) -> Result<T, ErroCliente> {
        let url = format!("http://{}{caminho}", self.endereco);
        let resposta =
            self.http
                .get(url)
                .send()
                .await
                .map_err(|causa| ErroCliente::SemConexao {
                    endereco: self.endereco,
                    causa,
                })?;
        resposta
            .error_for_status()
            .map_err(ErroCliente::RespostaInesperada)?
            .json()
            .await
            .map_err(ErroCliente::RespostaInesperada)
    }
}

/// Texto do comando `bunker apps catalogo`. Separado da impressão para
/// poder ser testado.
pub fn formatar_catalogo(apps: &[AppDoCatalogo]) -> String {
    if apps.is_empty() {
        return "O catálogo está vazio.\n".into();
    }
    let mut saida = String::new();
    for app in apps {
        saida.push_str(&format!("{} ({}) {}\n", app.nome, app.id, app.versao));
        saida.push_str(&format!("  {}\n", app.descricao));
        for permissao in &app.permissoes {
            let aviso = match permissao {
                bunker_core::manifesto::Permissao::RedeDoHost => {
                    "usa a rede do servidor diretamente"
                }
            };
            saida.push_str(&format!("  ⚠ permissão especial: {aviso}\n"));
        }
    }
    saida
}
