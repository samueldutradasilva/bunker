//! O endereço HTTPS de cada app, pelo Tailscale (decisão 0006).
//!
//! Cada app vira um Tailscale Service com nome próprio:
//! `https://<id>.<sua-rede>.ts.net`. O Tailscale emite o certificado e
//! encaminha para a porta web do app em 127.0.0.1. Só a `porta_web`
//! declarada no manifesto é publicada.
//!
//! Nada aqui derruba uma instalação: sem Tailscale, o app continua
//! funcionando dentro do servidor, e o estado explica o que falta.

use super::executor::{Comando, Executor};
use serde::Deserialize;
use std::sync::Arc;

/// Tag que a máquina precisa ter para hospedar Services.
pub const TAG_DO_BUNKER: &str = "tag:bunker";

pub struct Tailscale {
    executor: Arc<dyn Executor>,
}

/// O que importa do `tailscale status --json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Situacao {
    /// Sufixo da rede, como `tail73b6ba.ts.net`.
    pub sufixo: String,
    pub tags: Vec<String>,
}

#[derive(Deserialize)]
struct StatusJson {
    #[serde(rename = "MagicDNSSuffix", default)]
    sufixo: String,
    #[serde(rename = "Self", default)]
    proprio: Option<ProprioJson>,
}

#[derive(Deserialize)]
struct ProprioJson {
    #[serde(rename = "Tags", default)]
    tags: Option<Vec<String>>,
}

impl Tailscale {
    pub fn new(executor: Arc<dyn Executor>) -> Self {
        Self { executor }
    }

    /// Lê nome da rede e tags da máquina.
    pub async fn situacao(&self) -> Result<Situacao, String> {
        let saida = self.rodar(&["status", "--json"]).await?;
        let status: StatusJson = serde_json::from_str(&saida)
            .map_err(|_| "o Tailscale respondeu num formato inesperado".to_string())?;
        if status.sufixo.is_empty() {
            return Err("o Tailscale não está conectado (rode: sudo tailscale up)".into());
        }
        Ok(Situacao {
            sufixo: status.sufixo.trim_end_matches('.').to_string(),
            tags: status.proprio.and_then(|p| p.tags).unwrap_or_default(),
        })
    }

    /// Publica a porta web do app como `svc:<id>` em HTTPS. Devolve o
    /// endereço, ou o motivo de não ter publicado.
    pub async fn publicar(&self, id: &str, porta: u16) -> Result<String, String> {
        let situacao = self.situacao().await?;
        if !situacao.tags.iter().any(|t| t == TAG_DO_BUNKER) {
            return Err(format!(
                "a máquina não tem a tag {TAG_DO_BUNKER}; rode: sudo tailscale up --advertise-tags={TAG_DO_BUNKER}"
            ));
        }
        self.rodar(&[
            "serve",
            &format!("--service=svc:{id}"),
            "--https=443",
            &format!("127.0.0.1:{porta}"),
        ])
        .await?;
        Ok(format!("https://{id}.{}", situacao.sufixo))
    }

    /// Tira todos os endereços do Service do app.
    pub async fn retirar(&self, id: &str) -> Result<(), String> {
        self.rodar(&["serve", "clear", &format!("svc:{id}")])
            .await
            .map(|_| ())
    }

    async fn rodar(&self, args: &[&str]) -> Result<String, String> {
        let saida = self
            .executor
            .executar(Comando {
                programa: "tailscale".into(),
                args: args.iter().map(|a| a.to_string()).collect(),
            })
            .await
            .map_err(|e| format!("não consegui rodar o tailscale: {e}"))?;
        if saida.sucesso {
            Ok(saida.stdout)
        } else {
            Err(format!("o tailscale recusou: {}", saida.stderr.trim()))
        }
    }
}
