//! Processador, memória e disco do servidor, lidos do Linux.

use bunker_core::api::Recursos;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;
use std::time::Duration;

/// O uso do processador é a diferença entre duas leituras.
const ENTRE_LEITURAS: Duration = Duration::from_millis(250);

pub async fn medir(dados: &Path) -> Result<Recursos> {
    let antes = processador(&std::fs::read_to_string("/proc/stat")?)?;
    tokio::time::sleep(ENTRE_LEITURAS).await;
    let depois = processador(&std::fs::read_to_string("/proc/stat")?)?;
    let (memoria_total, memoria_usada) = memoria(&std::fs::read_to_string("/proc/meminfo")?)?;
    // O disco onde ficam os dados dos apps, que é o que enche.
    let disco = nix::sys::statvfs::statvfs(dados)?;
    let bloco = disco.fragment_size() as u64;
    let disco_usado = (disco.blocks() as u64).saturating_sub(disco.blocks_free() as u64) * bloco;
    let disco_livre = disco.blocks_available() as u64 * bloco;
    Ok(Recursos {
        processador: uso(antes, depois),
        memoria_total,
        memoria_usada,
        disco_total: disco_usado + disco_livre,
        disco_usado,
    })
}

/// A memória do servidor, em bytes.
pub fn memoria_total() -> Result<u64> {
    memoria(&std::fs::read_to_string("/proc/meminfo")?).map(|(total, _)| total)
}

/// O que os apps e as máquinas ainda podem ocupar, em bytes.
pub fn disco_livre(pasta: &Path) -> Result<u64> {
    let disco = nix::sys::statvfs::statvfs(pasta)?;
    Ok(disco.blocks_available() as u64 * disco.fragment_size() as u64)
}

fn estranho(arquivo: &str) -> Error {
    Error::new(ErrorKind::InvalidData, format!("não entendi {arquivo}"))
}

/// (tempo total, tempo parado) somando todos os núcleos.
fn processador(texto: &str) -> Result<(u64, u64)> {
    let tempos: Vec<u64> = texto
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("cpu "))
        .ok_or_else(|| estranho("/proc/stat"))?
        .split_whitespace()
        // user nice system idle iowait irq softirq steal; os dois seguintes já estão em user e nice.
        .take(8)
        .map(|n| n.parse().map_err(|_| estranho("/proc/stat")))
        .collect::<Result<_>>()?;
    if tempos.len() < 5 {
        return Err(estranho("/proc/stat"));
    }
    Ok((tempos.iter().sum(), tempos[3] + tempos[4]))
}

fn uso(antes: (u64, u64), depois: (u64, u64)) -> u8 {
    let total = depois.0.saturating_sub(antes.0);
    let parado = depois.1.saturating_sub(antes.1).min(total);
    if total == 0 {
        return 0;
    }
    ((total - parado) * 100 / total) as u8
}

/// (total, usada) em bytes. "Usada" não conta o que o Linux só guarda por
/// conveniência e devolve quando alguém precisa.
fn memoria(texto: &str) -> Result<(u64, u64)> {
    let campo = |nome: &str| {
        texto
            .lines()
            .find_map(|l| l.strip_prefix(nome)?.strip_prefix(':'))
            .and_then(|v| v.trim().strip_suffix(" kB")?.trim().parse::<u64>().ok())
            .map(|kb| kb * 1024)
            .ok_or_else(|| estranho("/proc/meminfo"))
    };
    let total = campo("MemTotal")?;
    Ok((total, total.saturating_sub(campo("MemAvailable")?)))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn calcula_o_uso_pela_diferenca() {
        let a = processador("cpu  100 0 100 700 100 0 0 0 50 0\ncpu0 1 1").unwrap();
        let b = processador("cpu  150 0 125 800 125 0 0 0 99 0\n").unwrap();
        assert_eq!(a, (1000, 800));
        assert_eq!(uso(a, b), 37); // 75 de 200
        assert_eq!(uso(a, a), 0);
        assert_eq!(uso(b, a), 0, "contador que voltou não vira número absurdo");
    }

    #[test]
    fn memoria_usada_desconta_a_que_esta_disponivel() {
        let t = "MemTotal:       1000 kB\nMemFree:         100 kB\nMemAvailable:    600 kB\n";
        assert_eq!(memoria(t).unwrap(), (1_024_000, 409_600));
    }

    #[test]
    fn texto_estranho_e_erro_e_nao_zero() {
        for t in ["", "cpu  1 2", "cpu  a b c d e", "intr 1"] {
            assert!(processador(t).is_err(), "{t}");
        }
        assert!(memoria("MemTotal: 10 kB\n").is_err());
    }

    #[tokio::test]
    async fn mede_este_computador() {
        let r = medir(Path::new("/")).await.unwrap();
        assert!(r.processador <= 100);
        assert!(r.memoria_usada > 0 && r.memoria_usada < r.memoria_total);
        assert!(r.disco_usado <= r.disco_total && r.disco_total > 0);
    }
}
