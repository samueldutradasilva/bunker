//! Formatos das respostas da API local do `bunkerd`.

use serde::{Deserialize, Serialize};

/// Resposta de `GET /saude`: diz se o daemon está de pé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saude {
    pub status: String,
}

/// Resposta de `GET /versao`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Versao {
    /// Versão do `bunkerd` que respondeu.
    pub bunkerd: String,
}
