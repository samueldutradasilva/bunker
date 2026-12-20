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
    intervalo: std::time::Duration,
}

/// O que importa do `tailscale status --json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Situacao {
    /// Sufixo da rede, como `tail73b6ba.ts.net`.
    pub sufixo: String,
    pub tags: Vec<String>,
    /// Services para os quais esta máquina já foi aprovada como host.
    /// Vem de `Self.CapMap."service-host"`, uma lista de mapas
    /// `{"svc:nome": [ips]}`; antes da aprovação o campo não existe.
    pub services_aprovados: Vec<String>,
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
    #[serde(rename = "CapMap", default)]
    capacidades: Option<serde_json::Map<String, serde_json::Value>>,
}

/// Quantas vezes conferir a aprovação, e o intervalo. Com aprovação
/// automática (autoApprovers), ela chega em poucos segundos.
const TENTATIVAS_DE_APROVACAO: u32 = 5;
const INTERVALO_DE_APROVACAO: std::time::Duration = std::time::Duration::from_secs(2);

impl Tailscale {
    pub fn new(executor: Arc<dyn Executor>) -> Self {
        Self {
            executor,
            intervalo: INTERVALO_DE_APROVACAO,
        }
    }

    /// Para testes: confere a aprovação sem esperar entre as tentativas.
    pub fn sem_espera(mut self) -> Self {
        self.intervalo = std::time::Duration::ZERO;
        self
    }

    /// Lê nome da rede e tags da máquina.
    pub async fn situacao(&self) -> Result<Situacao, String> {
        let saida = self.rodar(&["status", "--json"]).await?;
        let status: StatusJson = serde_json::from_str(&saida)
            .map_err(|_| "o Tailscale respondeu num formato inesperado".to_string())?;
        if status.sufixo.is_empty() {
            return Err("o Tailscale não está conectado (rode: sudo tailscale up)".into());
        }
        let (tags, capacidades) = match status.proprio {
            Some(p) => (
                p.tags.unwrap_or_default(),
                p.capacidades.unwrap_or_default(),
            ),
            None => (Vec::new(), Default::default()),
        };
        let services_aprovados = capacidades
            .get("service-host")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|item| item.as_object())
            .flat_map(|m| m.keys().cloned())
            .collect();
        Ok(Situacao {
            sufixo: status.sufixo.trim_end_matches('.').to_string(),
            tags,
            services_aprovados,
        })
    }

    /// Publica a porta web do app como `svc:<id>` em HTTPS. Devolve o
    /// endereço e, se o Service ainda não foi aprovado para esta máquina,
    /// um aviso com o que fazer no painel. `Err` = não publicou.
    pub async fn publicar(&self, id: &str, porta: u16) -> Result<(String, Option<String>), String> {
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
        let endereco = format!("https://{id}.{}", situacao.sufixo);
        let servico = format!("svc:{id}");
        for tentativa in 0..TENTATIVAS_DE_APROVACAO {
            if tentativa > 0 {
                tokio::time::sleep(self.intervalo).await;
            }
            if let Ok(s) = self.situacao().await {
                if s.services_aprovados.contains(&servico) {
                    return Ok((endereco, None));
                }
            }
        }
        Ok((
            endereco,
            Some(format!(
                "aguardando o Tailscale: defina o Service {id} em https://login.tailscale.com/admin/services \
                 e aprove esta máquina como host (ou inclua {servico} no autoApprovers da política)"
            )),
        ))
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
