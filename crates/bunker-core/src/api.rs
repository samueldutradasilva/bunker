//! Formatos das respostas da API local do `bunkerd`.

use crate::manifesto::{Manifesto, Permissao};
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

/// Um app do catálogo, como a API mostra (`GET /catalogo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppDoCatalogo {
    pub id: String,
    pub nome: String,
    pub descricao: String,
    pub versao: String,
    pub permissoes: Vec<Permissao>,
}

impl From<&Manifesto> for AppDoCatalogo {
    fn from(m: &Manifesto) -> Self {
        let meta = &m.metadados;
        Self {
            id: meta.id.clone(),
            nome: meta.nome.clone(),
            descricao: meta.descricao.clone(),
            versao: meta.versao.clone(),
            permissoes: meta.permissoes.clone(),
        }
    }
}

/// Um app instalado (`GET /apps`, `POST /apps/{id}/instalar`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInstalado {
    pub id: String,
    pub versao: String,
    /// Endereço HTTPS pelo Tailscale, quando publicado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endereco: Option<String>,
    /// Por que o app ficou sem endereço, quando ficou.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aviso: Option<String>,
    /// `rodando`, `parado`, `com-problema`, `em-operacao` ou `desconhecido`.
    #[serde(default)]
    pub estado: String,
    /// Detalhe do estado, como as últimas linhas de log de um problema.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motivo: Option<String>,
    /// Versão do catálogo, quando é diferente da instalada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub versao_disponivel: Option<String>,
    /// O que a versão nova pede e o dono ainda não permitiu a este app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permissoes_novas: Vec<Permissao>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TipoDeOperacao {
    Instalar,
    Atualizar,
    Remover,
}

/// Corpo de `POST /api/apps/{id}/remover`, da interface.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remocao {
    /// O nome do app, digitado pelo dono, para apagar também os dados. Sem
    /// ele, os dados ficam.
    #[serde(default)]
    pub apagar_dados_de: Option<String>,
}

/// Uma instalação, atualização ou remoção pedida pela interface
/// (`GET /api/operacoes`). As que deram certo saem da lista.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operacao {
    pub app: String,
    pub tipo: TipoDeOperacao,
    /// `None` enquanto anda; o motivo, quando falhou.
    pub erro: Option<String>,
}

/// Corpo de toda resposta de erro da API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Erro {
    pub erro: String,
}

/// Uso do servidor (`GET /api/recursos`). Tamanhos em bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recursos {
    /// De 0 a 100, somando todos os núcleos.
    pub processador: u8,
    pub memoria_total: u64,
    pub memoria_usada: u64,
    /// Só o que os apps podem ocupar: sem a parte reservada ao root.
    pub disco_total: u64,
    pub disco_usado: u64,
}

/// Uma coisa que falta para o servidor ter máquinas virtuais.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FaltaParaMaquinas {
    Libvirt,
    LibvirtParado,
    Kvm,
    Rede,
    Isolamento,
}

impl FaltaParaMaquinas {
    /// O que falta e o que fazer, pronto para mostrar.
    pub fn texto(self) -> &'static str {
        match self {
            Self::Libvirt => {
                "O programa que cuida das máquinas (libvirt) não está instalado. \
                 No servidor, rode de novo scripts/instalar-bunker.sh."
            }
            Self::LibvirtParado => {
                "O programa que cuida das máquinas (libvirt) não respondeu. \
                 No servidor, veja: systemctl status libvirtd"
            }
            Self::Kvm => {
                "O processador não oferece virtualização (KVM) a este servidor. \
                 Ligue-a na BIOS ou, se ele já é uma máquina virtual, no programa que a roda."
            }
            Self::Rede => {
                "A rede isolada das máquinas não está de pé. \
                 No servidor, rode: sudo bash scripts/preparar-maquinas.sh"
            }
            Self::Isolamento => {
                "A regra que separa as máquinas da sua casa não foi conferida nos últimos minutos. \
                 No servidor, veja: systemctl status bunker-isolamento.timer"
            }
        }
    }
}

/// Resposta de `GET /maquinas`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Maquinas {
    /// Vazia: o servidor está pronto.
    pub faltas: Vec<FaltaParaMaquinas>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SituacaoDoSistema {
    PorBaixar,
    Baixando { bytes: u64 },
    Conferindo,
    Pronto,
    Falhou { motivo: String },
}

/// Um sistema da lista das máquinas (`GET /api/sistemas`). Tamanhos em bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SistemaDisponivel {
    pub id: String,
    pub nome: String,
    pub versao: String,
    pub tamanho: u64,
    /// O que já está no disco: inteiro, um pedaço ou uma versão antiga.
    pub ocupado: u64,
    pub situacao: SituacaoDoSistema,
}

/// Corpo de `POST /api/entrar`, da interface web. Sem `Debug`, para a senha
/// não ir parar num log por engano.
#[derive(Clone, Serialize, Deserialize)]
pub struct Entrada {
    pub senha: String,
}

/// Resposta de `GET /apps/{id}/logs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Logs {
    pub linhas: Vec<String>,
}
