//! Máquinas virtuais, pelo `virsh` (decisões 0004, 0019 e 0020).
//!
//! Aqui, a conferência: este servidor consegue ter máquinas, e com o
//! isolamento de pé? Em `sistemas`, os sistemas para instalar nelas.

pub mod sistemas;

use crate::apps::executor::{Comando, Executor};
use bunker_core::api::{FaltaParaMaquinas, Maquinas as Resposta};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// A rede e a ponte criadas por `scripts/preparar-maquinas.sh`. A regra de
/// isolamento vale para a ponte, então a rede tem de estar nela.
const REDE: &str = "bunker";
const PONTE: &str = "<bridge name='bunker0'";

/// Arquivo que `bunker-isolamento.service` toca depois de repor a regra.
const SELO: &str = "/run/bunker-isolamento/em-dia";
/// O serviço roda a cada 60 s; passado disto, algo o parou.
const VALIDADE_DO_SELO: Duration = Duration::from_secs(150);

/// O Linux registra o KVM aqui quando o processador o oferece. O serviço não
/// enxerga `/dev/kvm` (`PrivateDevices`).
const KVM: &str = "/sys/class/misc/kvm";

/// Um libvirt travado não pode travar a página.
const ESPERA: Duration = Duration::from_secs(5);

pub struct Maquinas {
    executor: Arc<dyn Executor>,
    selo: PathBuf,
    kvm: PathBuf,
}

impl Maquinas {
    pub fn new(executor: Arc<dyn Executor>) -> Self {
        Self {
            executor,
            selo: SELO.into(),
            kvm: KVM.into(),
        }
    }

    /// Para testes: `selo` e `kvm` procurados nesta pasta.
    pub fn com_sinais_em(mut self, pasta: &Path) -> Self {
        self.selo = pasta.join("selo");
        self.kvm = pasta.join("kvm");
        self
    }

    /// O que falta para este servidor ter máquinas. Lista vazia: nada.
    pub async fn conferir(&self) -> Resposta {
        let mut faltas = Vec::new();
        if !self.kvm.exists() {
            faltas.push(FaltaParaMaquinas::Kvm);
        }
        let redes = match self.virsh(&["net-list", "--name"]).await {
            Ok(r) => r,
            // Sem o libvirt não dá para saber do resto.
            Err(falta) => {
                faltas.push(falta);
                return Resposta { faltas };
            }
        };
        let ligada = redes.lines().any(|l| l.trim() == REDE);
        let na_ponte = match self.virsh(&["net-dumpxml", REDE]).await {
            Ok(xml) => xml.contains(PONTE),
            Err(_) => false,
        };
        if !(ligada && na_ponte) {
            faltas.push(FaltaParaMaquinas::Rede);
        }
        if !self.isolamento_em_dia() {
            faltas.push(FaltaParaMaquinas::Isolamento);
        }
        Resposta { faltas }
    }

    fn isolamento_em_dia(&self) -> bool {
        std::fs::metadata(&self.selo)
            .and_then(|m| m.modified())
            // Hora no futuro (relógio acertado) conta como vencido: em um
            // minuto o serviço toca o arquivo de novo.
            .is_ok_and(|hora| hora.elapsed().is_ok_and(|idade| idade < VALIDADE_DO_SELO))
    }

    async fn virsh(&self, args: &[&str]) -> Result<String, FaltaParaMaquinas> {
        let args = ["-q", "-c", "qemu:///system"].iter().chain(args);
        let comando = Comando {
            programa: "virsh".into(),
            args: args.map(|a| a.to_string()).collect(),
        };
        match tokio::time::timeout(ESPERA, self.executor.executar(comando)).await {
            Ok(Ok(s)) if s.sucesso => Ok(s.stdout),
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                Err(FaltaParaMaquinas::Libvirt)
            }
            _ => Err(FaltaParaMaquinas::LibvirtParado),
        }
    }
}
