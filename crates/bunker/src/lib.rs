//! Cliente da API local do `bunkerd`, usado pela CLI.

use bunker_core::api::{self, AppDoCatalogo, Versao};
use serde::de::DeserializeOwned;
use std::path::PathBuf;
use std::time::Duration;

/// Versão da CLI.
pub const VERSAO: &str = env!("CARGO_PKG_VERSION");

/// Quanto esperar para conectar. O daemon está na mesma máquina: se não
/// responde em 5 s, não está rodando.
const TEMPO_PARA_CONECTAR: Duration = Duration::from_secs(5);
/// Limite total de uma operação. Instalar baixa imagens de vários GB.
const TEMPO_MAXIMO: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, thiserror::Error)]
pub enum ErroCliente {
    #[error("não consegui falar com o bunkerd em {}. Ele está rodando? ({causa})", soquete.display())]
    SemConexao {
        soquete: PathBuf,
        causa: reqwest::Error,
    },
    /// O sistema não deixou abrir o socket (decisão 0015).
    #[error(
        "sem permissão para usar o Bunker. Rode com sudo, ou entre no grupo bunker-dono (sudo usermod -aG bunker-dono SEU-USUARIO) e abra outra sessão"
    )]
    SemPermissao,
    /// O daemon recusou o pedido e explicou o motivo.
    #[error("{0}")]
    Recusado(String),
    #[error("o bunkerd respondeu algo inesperado: {0}")]
    RespostaInesperada(reqwest::Error),
}

pub struct Cliente {
    soquete: PathBuf,
    http: reqwest::Client,
}

pub fn formatar_maquinas(m: &api::Maquinas) -> String {
    if m.faltas.is_empty() {
        return "Este servidor está pronto para máquinas virtuais.\n".into();
    }
    let faltas: String = m
        .faltas
        .iter()
        .map(|f| format!("- {}\n", f.texto()))
        .collect();
    format!("Este servidor ainda não pode ter máquinas virtuais:\n{faltas}")
}

impl Cliente {
    pub fn new(soquete: impl Into<PathBuf>) -> Self {
        let soquete = soquete.into();
        // Sem limite total no cliente: cada pedido comum põe o seu
        // (TEMPO_MAXIMO); acompanhar logs ao vivo não tem fim marcado.
        let http = reqwest::Client::builder()
            .connect_timeout(TEMPO_PARA_CONECTAR)
            .unix_socket(soquete.clone())
            .build()
            .expect("configuração fixa do cliente HTTP");
        Self { soquete, http }
    }

    pub async fn versao(&self) -> Result<Versao, ErroCliente> {
        self.pedir(reqwest::Method::GET, "/versao").await
    }

    pub async fn catalogo(&self) -> Result<Vec<AppDoCatalogo>, ErroCliente> {
        self.pedir(reqwest::Method::GET, "/catalogo").await
    }

    pub async fn instalados(&self) -> Result<Vec<api::AppInstalado>, ErroCliente> {
        self.pedir(reqwest::Method::GET, "/apps").await
    }

    pub async fn maquinas(&self) -> Result<api::Maquinas, ErroCliente> {
        self.pedir(reqwest::Method::GET, "/maquinas").await
    }

    pub async fn instalar(&self, id: &str) -> Result<api::AppInstalado, ErroCliente> {
        self.instalar_permitindo(id, &[]).await
    }

    /// Segredos gerados para o app (nome → valor).
    pub async fn segredos(
        &self,
        id: &str,
    ) -> Result<std::collections::BTreeMap<String, String>, ErroCliente> {
        self.pedir(
            reqwest::Method::GET,
            &format!("/apps/{}/segredos", caminho_seguro(id)),
        )
        .await
    }

    /// Instala confirmando as permissões especiais listadas.
    pub async fn instalar_permitindo(
        &self,
        id: &str,
        permitir: &[String],
    ) -> Result<api::AppInstalado, ErroCliente> {
        self.pedir(
            reqwest::Method::POST,
            &caminho_permitindo(id, "instalar", permitir),
        )
        .await
    }

    /// Ação sem resposta: `iniciar`, `parar` ou `reiniciar`.
    pub async fn acao(&self, id: &str, acao: &str) -> Result<(), ErroCliente> {
        self.enviar(
            reqwest::Method::POST,
            &format!("/apps/{}/{}", caminho_seguro(id), caminho_seguro(acao)),
        )
        .await
        .map(|_| ())
    }

    /// Atualiza confirmando as permissões que a versão nova pede a mais.
    pub async fn atualizar(
        &self,
        id: &str,
        permitir: &[String],
    ) -> Result<api::AppInstalado, ErroCliente> {
        self.pedir(
            reqwest::Method::POST,
            &caminho_permitindo(id, "atualizar", permitir),
        )
        .await
    }

    pub async fn remover(&self, id: &str, apagar_dados: bool) -> Result<(), ErroCliente> {
        let extra = if apagar_dados {
            "?apagar_dados=true"
        } else {
            ""
        };
        self.enviar(
            reqwest::Method::POST,
            &format!("/apps/{}/remover{extra}", caminho_seguro(id)),
        )
        .await
        .map(|_| ())
    }

    async fn pedir<T: DeserializeOwned>(
        &self,
        metodo: reqwest::Method,
        caminho: &str,
    ) -> Result<T, ErroCliente> {
        self.enviar(metodo, caminho)
            .await?
            .json()
            .await
            .map_err(ErroCliente::RespostaInesperada)
    }

    /// Últimas `n` linhas de log do app.
    pub async fn logs(&self, id: &str, n: usize) -> Result<Vec<String>, ErroCliente> {
        let corpo: api::Logs = self
            .pedir(
                reqwest::Method::GET,
                &format!("/apps/{}/logs?linhas={n}", caminho_seguro(id)),
            )
            .await?;
        Ok(corpo.linhas)
    }

    /// Acompanha os logs ao vivo, chamando `cada_pedaco` com o texto que
    /// chega, até o app parar ou o processo ser interrompido.
    pub async fn seguir_logs(
        &self,
        id: &str,
        n: usize,
        mut cada_pedaco: impl FnMut(&str),
    ) -> Result<(), ErroCliente> {
        let caminho = format!("/apps/{}/logs?linhas={n}&seguir=true", caminho_seguro(id));
        let mut resposta = self
            .enviar_sem_limite(reqwest::Method::GET, &caminho)
            .await?;
        while let Some(pedaco) = resposta
            .chunk()
            .await
            .map_err(ErroCliente::RespostaInesperada)?
        {
            cada_pedaco(&String::from_utf8_lossy(&pedaco));
        }
        Ok(())
    }

    async fn enviar(
        &self,
        metodo: reqwest::Method,
        caminho: &str,
    ) -> Result<reqwest::Response, ErroCliente> {
        self.enviar_com(metodo, caminho, Some(TEMPO_MAXIMO)).await
    }

    async fn enviar_sem_limite(
        &self,
        metodo: reqwest::Method,
        caminho: &str,
    ) -> Result<reqwest::Response, ErroCliente> {
        self.enviar_com(metodo, caminho, None).await
    }

    async fn enviar_com(
        &self,
        metodo: reqwest::Method,
        caminho: &str,
        limite: Option<Duration>,
    ) -> Result<reqwest::Response, ErroCliente> {
        // O nome não importa: a conexão vai sempre pelo socket.
        let url = format!("http://bunker{caminho}");
        let mut pedido = self.http.request(metodo, url);
        if let Some(limite) = limite {
            pedido = pedido.timeout(limite);
        }
        let resposta = pedido.send().await.map_err(|causa| {
            if sem_permissao(&causa) {
                ErroCliente::SemPermissao
            } else {
                ErroCliente::SemConexao {
                    soquete: self.soquete.clone(),
                    causa,
                }
            }
        })?;
        if resposta.status().is_success() {
            return Ok(resposta);
        }
        // O daemon manda {"erro": "..."}; se vier outra coisa, mostra o status.
        let status = resposta.status();
        match resposta.json::<api::Erro>().await {
            Ok(corpo) => Err(ErroCliente::Recusado(corpo.erro)),
            Err(_) => Err(ErroCliente::Recusado(format!(
                "o bunkerd respondeu {status}"
            ))),
        }
    }
}

/// O motivo verdadeiro fica embrulhado em outros erros: desce até achá-lo.
fn sem_permissao(erro: &reqwest::Error) -> bool {
    let mut atual: Option<&dyn std::error::Error> = Some(erro);
    while let Some(e) = atual {
        if e.downcast_ref::<std::io::Error>()
            .is_some_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied)
        {
            return true;
        }
        atual = e.source();
    }
    false
}

fn caminho_permitindo(id: &str, acao: &str, permitir: &[String]) -> String {
    let lista: Vec<String> = permitir.iter().map(|p| caminho_seguro(p)).collect();
    format!(
        "/apps/{}/{acao}?permitir={}",
        caminho_seguro(id),
        lista.join(",")
    )
}

/// O id vai no caminho da URL: troca qualquer caractere fora de
/// `[a-z0-9-]` pelo código `%XX`, para que `/` ou `?` não mudem a rota.
fn caminho_seguro(id: &str) -> String {
    id.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'0'..=b'9' | b'-' => (b as char).to_string(),
            outro => format!("%{outro:02X}"),
        })
        .collect()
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

/// Texto do comando `bunker apps`.
pub fn formatar_instalados(apps: &[api::AppInstalado]) -> String {
    if apps.is_empty() {
        return "Nenhum app instalado. Veja o catálogo com: bunker apps catalogo\n".into();
    }
    let mut saida = String::new();
    for a in apps {
        let estado = match a.estado.as_str() {
            "rodando" => "rodando",
            "parado" => "parado",
            "com-problema" => "⚠ com problema",
            "em-operacao" => "em operação",
            _ => "estado desconhecido",
        };
        saida.push_str(&format!("{} {}  {estado}\n", a.id, a.versao));
        if let Some(motivo) = &a.motivo {
            for linha in motivo.lines() {
                saida.push_str(&format!("  │ {linha}\n"));
            }
        }
        if let Some(endereco) = &a.endereco {
            saida.push_str(&format!("  {endereco}\n"));
        }
        if let Some(aviso) = &a.aviso {
            saida.push_str(&format!("  ⚠ endereço HTTPS: {aviso}\n"));
        }
        if let Some(nova) = &a.versao_disponivel {
            saida.push_str(&format!(
                "  ⬆ versão {nova} disponível: bunker apps atualizar {}\n",
                a.id
            ));
        }
    }
    saida
}

#[cfg(test)]
mod testes {
    use super::caminho_seguro;

    #[test]
    fn listagem_mostra_estado_motivo_e_endereco() {
        let apps = vec![
            bunker_core::api::AppInstalado {
                nome: String::new(),
                id: "escuta".into(),
                versao: "0.1.0".into(),
                endereco: Some("https://escuta.x.ts.net".into()),
                aviso: None,
                estado: "rodando".into(),
                motivo: None,
                versao_disponivel: Some("0.2.0".into()),
                permissoes_novas: vec![],
            },
            bunker_core::api::AppInstalado {
                nome: String::new(),
                id: "vaultwarden".into(),
                versao: "1.37.5".into(),
                endereco: None,
                aviso: None,
                estado: "com-problema".into(),
                motivo: Some("vw-1: erro 1\nerro 2".into()),
                versao_disponivel: None,
                permissoes_novas: vec![],
            },
        ];
        assert_eq!(
            super::formatar_instalados(&apps),
            "escuta 0.1.0  rodando\n  https://escuta.x.ts.net\n  ⬆ versão 0.2.0 disponível: bunker apps atualizar escuta\nvaultwarden 1.37.5  ⚠ com problema\n  │ vw-1: erro 1\n  │ erro 2\n"
        );
    }

    #[test]
    fn id_estranho_nao_muda_a_rota() {
        assert_eq!(caminho_seguro("escuta"), "escuta");
        assert_eq!(caminho_seguro("../x?a"), "%2E%2E%2Fx%3Fa");
    }
}
