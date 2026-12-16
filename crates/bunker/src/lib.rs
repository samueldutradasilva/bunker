//! Cliente da API local do `bunkerd`, usado pela CLI.

use bunker_core::api::Versao;
use bunker_core::endereco::EnderecoLocal;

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
        let url = format!("http://{}/versao", self.endereco);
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
