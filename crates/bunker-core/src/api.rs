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
    /// O nome para mostrar. Sai do catálogo; sem ele, é o `id`.
    #[serde(default)]
    pub nome: String,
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
    /// Com a versão, quando ela diz algo ao dono.
    pub nome: String,
    /// Já instalado: pede um `Preparo` ao criar a máquina.
    pub pronto: bool,
    pub tamanho: u64,
    /// O que já está no disco: inteiro, um pedaço ou uma versão antiga.
    pub ocupado: u64,
    pub situacao: SituacaoDoSistema,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EstadoDaMaquina {
    Ligada,
    Desligando,
    Desligada,
    /// O QEMU pausa a máquina quando o disco do servidor enche.
    Pausada,
    Desconhecido,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaquinaVirtual {
    pub nome: String,
    /// Nome e versão do sistema com que foi criada.
    pub sistema: String,
    pub memoria_gb: u32,
    pub processadores: u32,
    /// Até onde o disco pode crescer.
    pub disco_gb: u32,
    /// O que ele ocupa agora, em bytes.
    pub disco_ocupado: u64,
    pub estado: EstadoDaMaquina,
    pub liga_com_servidor: bool,
    /// Em que pé está o último pedido do dono, quando há o que dizer.
    pub aviso: Option<String>,
    /// O teclado com que ela foi preparada. Quem usou o instalador escolheu lá.
    pub teclado: Option<Teclado>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Teclado {
    Abnt2,
    Americano,
}

/// O que um sistema pronto precisa saber para a primeira vez que liga.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preparo {
    pub usuario: String,
    pub senha: String,
    pub teclado: Teclado,
    /// Instalar também a área de trabalho.
    pub janelas: bool,
}

/// À mão, para a senha nunca parar num log.
impl std::fmt::Debug for Preparo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Preparo")
            .field("usuario", &self.usuario)
            .field("teclado", &self.teclado)
            .field("janelas", &self.janelas)
            .finish_non_exhaustive()
    }
}

/// O disco de uma máquina removida, que o dono não quis apagar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sobra {
    pub nome: String,
    pub ocupado: u64,
}

/// O máximo que uma máquina nova pode pedir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitesDasMaquinas {
    /// Vale para a soma de todas as máquinas ligadas.
    pub memoria_gb: u32,
    pub processadores: u32,
    pub disco_minimo_gb: u32,
    pub disco_gb: u32,
}

/// Resposta de `GET /api/virtuais`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListaDeMaquinas {
    pub maquinas: Vec<MaquinaVirtual>,
    pub sobras: Vec<Sobra>,
    pub limites: LimitesDasMaquinas,
}

/// Corpo de `POST /api/virtuais`. `sistema` é um `id` da lista.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NovaMaquina {
    pub nome: String,
    pub sistema: String,
    pub memoria_gb: u32,
    pub processadores: u32,
    pub disco_gb: u32,
    /// Só, e sempre, para um sistema pronto.
    #[serde(default)]
    pub preparo: Option<Preparo>,
}

/// Corpo de `POST /api/virtuais/{nome}/remover` e de
/// `POST /api/sobras/{nome}/apagar`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemocaoDeMaquina {
    /// O nome da máquina, digitado pelo dono, para apagar o disco.
    #[serde(default)]
    pub apagar_disco_de: Option<String>,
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
