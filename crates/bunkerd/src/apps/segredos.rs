//! Segredos dos apps: senhas e chaves que o Bunker gera na instalação.
//!
//! Ficam em `<raiz>/segredos/<id>.json`, legível só pelo dono do
//! `bunkerd` (modo 600, pasta 700). O mesmo valor é reaproveitado ao
//! atualizar ou reinstalar o app; só some quando o dono apaga os dados.
//! Nunca aparecem no catálogo nem em log.

use super::pastas::{ErroPasta, Pastas};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use yaml_serde::Value;

pub type Segredos = BTreeMap<String, String>;

fn arquivo(pastas: &Pastas, id: &str) -> PathBuf {
    pastas.raiz().join("segredos").join(format!("{id}.json"))
}

/// Lê os segredos guardados do app (vazio se não houver).
pub fn ler(pastas: &Pastas, id: &str) -> Result<Segredos, ErroPasta> {
    let caminho = arquivo(pastas, id);
    match std::fs::symlink_metadata(&caminho) {
        Ok(m) if m.file_type().is_symlink() => return Err(ErroPasta::Link(caminho)),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Segredos::new()),
        Err(e) => return Err(ErroPasta::Io(e)),
    }
    let texto = std::fs::read_to_string(&caminho)?;
    serde_json::from_str(&texto).map_err(|e| {
        ErroPasta::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("{}: {e}", caminho.display()),
        ))
    })
}

/// Garante um valor para cada nome pedido, gerando os que faltam, e devolve
/// só os nomes pedidos. Valores antigos de nomes que o manifesto não pede
/// mais continuam guardados (o dono pode voltar de versão).
pub fn garantir(pastas: &Pastas, id: &str, nomes: &[String]) -> Result<Segredos, ErroPasta> {
    if nomes.is_empty() {
        return Ok(Segredos::new());
    }
    let pasta = pastas.criar_sem_links(Path::new("segredos"))?;
    std::fs::set_permissions(&pasta, std::fs::Permissions::from_mode(0o700))?;
    let mut guardados = ler(pastas, id)?;
    let mut mudou = false;
    for nome in nomes {
        if !guardados.contains_key(nome) {
            guardados.insert(nome.clone(), valor_aleatorio()?);
            mudou = true;
        }
    }
    if mudou {
        gravar(&arquivo(pastas, id), &guardados)?;
    }
    Ok(nomes
        .iter()
        .map(|n| (n.clone(), guardados[n].clone()))
        .collect())
}

/// Apaga os segredos do app (só quando o dono apaga os dados).
pub fn apagar(pastas: &Pastas, id: &str) -> Result<(), ErroPasta> {
    let caminho = arquivo(pastas, id);
    match std::fs::symlink_metadata(&caminho) {
        Ok(_) => std::fs::remove_file(&caminho).map_err(ErroPasta::Io),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(ErroPasta::Io(e)),
    }
}

/// Escreve em arquivo temporário com modo 600 e troca de nome, para nunca
/// existir um arquivo pela metade nem um instante legível por outros.
pub fn gravar(caminho: &Path, segredos: &Segredos) -> Result<(), ErroPasta> {
    let texto = serde_json::to_string_pretty(segredos).expect("mapa de textos vira JSON");
    escrever_privado(caminho, texto.as_bytes())
}

/// Grava `conteudo` em `caminho` com modo 600, de forma atômica.
pub fn escrever_privado(caminho: &Path, conteudo: &[u8]) -> Result<(), ErroPasta> {
    let temporario = caminho.with_extension("tmp");
    let _ = std::fs::remove_file(&temporario);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporario)?;
    f.write_all(conteudo)?;
    f.sync_all()?;
    std::fs::rename(&temporario, caminho)?;
    Ok(())
}

/// 32 bytes do gerador do sistema, em hexadecimal (64 caracteres).
fn valor_aleatorio() -> Result<String, ErroPasta> {
    let mut bytes = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Cópia do compose com os segredos no `environment` de todos os serviços,
/// respeitando a forma (mapa ou lista) que o serviço já usa.
pub fn injetar(compose: &Value, segredos: &Segredos) -> Value {
    let mut novo = compose.clone();
    if segredos.is_empty() {
        return novo;
    }
    let Some(servicos) = novo.get_mut("services").and_then(Value::as_mapping_mut) else {
        return novo;
    };
    for (_, servico) in servicos.iter_mut() {
        let Some(servico) = servico.as_mapping_mut() else {
            continue;
        };
        let ambiente = servico
            .entry(Value::String("environment".into()))
            .or_insert_with(|| Value::Mapping(Default::default()));
        match ambiente {
            Value::Sequence(lista) => {
                for (k, v) in segredos {
                    lista.push(Value::String(format!("{k}={v}")));
                }
            }
            Value::Mapping(mapa) => {
                for (k, v) in segredos {
                    mapa.insert(Value::String(k.clone()), Value::String(v.clone()));
                }
            }
            outro => {
                let mut mapa = yaml_serde::Mapping::new();
                for (k, v) in segredos {
                    mapa.insert(Value::String(k.clone()), Value::String(v.clone()));
                }
                *outro = Value::Mapping(mapa);
            }
        }
    }
    novo
}

#[cfg(test)]
mod testes {
    use super::*;

    fn nomes(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn gera_uma_vez_e_reaproveita() {
        let raiz = tempfile::tempdir().unwrap();
        let p = Pastas::new(raiz.path());
        let a = garantir(&p, "x", &nomes(&["CHAVE"])).unwrap();
        assert_eq!(a["CHAVE"].len(), 64);
        let b = garantir(&p, "x", &nomes(&["CHAVE"])).unwrap();
        assert_eq!(a, b, "atualizar não pode trocar a senha");
        let c = garantir(&p, "x", &nomes(&["CHAVE", "OUTRA"])).unwrap();
        assert_eq!(c["CHAVE"], a["CHAVE"]);
        assert_ne!(c["OUTRA"], c["CHAVE"]);
    }

    #[test]
    fn arquivo_e_pasta_sao_privados() {
        let raiz = tempfile::tempdir().unwrap();
        let p = Pastas::new(raiz.path());
        garantir(&p, "x", &nomes(&["CHAVE"])).unwrap();
        let modo = |c: &Path| std::fs::metadata(c).unwrap().permissions().mode() & 0o777;
        assert_eq!(modo(&raiz.path().join("segredos")), 0o700);
        assert_eq!(modo(&raiz.path().join("segredos/x.json")), 0o600);
    }

    #[test]
    fn arquivo_trocado_por_link_e_recusado() {
        let raiz = tempfile::tempdir().unwrap();
        let fora = tempfile::tempdir().unwrap();
        let p = Pastas::new(raiz.path());
        std::fs::create_dir(raiz.path().join("segredos")).unwrap();
        std::fs::write(fora.path().join("alvo"), "{}").unwrap();
        std::os::unix::fs::symlink(
            fora.path().join("alvo"),
            raiz.path().join("segredos/x.json"),
        )
        .unwrap();
        assert!(matches!(
            garantir(&p, "x", &nomes(&["CHAVE"])),
            Err(ErroPasta::Link(_))
        ));
        assert_eq!(
            std::fs::read_to_string(fora.path().join("alvo")).unwrap(),
            "{}"
        );
    }

    #[test]
    fn sem_segredos_nao_cria_nada() {
        let raiz = tempfile::tempdir().unwrap();
        let p = Pastas::new(raiz.path());
        assert!(garantir(&p, "x", &[]).unwrap().is_empty());
        assert!(!raiz.path().join("segredos").exists());
    }

    #[test]
    fn injeta_nas_duas_formas_de_environment_e_sem_environment() {
        let compose: Value = yaml_serde::from_str(
            "services:\n  a:\n    environment:\n      X: '1'\n  b:\n    environment:\n      - Y=2\n  c:\n    image: z\n",
        )
        .unwrap();
        let s: Segredos = [("CHAVE".to_string(), "abc".to_string())].into();
        let novo = injetar(&compose, &s);
        let env = |n: &str| novo["services"][n]["environment"].clone();
        assert_eq!(env("a")["CHAVE"], Value::String("abc".into()));
        assert_eq!(env("a")["X"], Value::String("1".into()));
        assert!(
            env("b")
                .as_sequence()
                .unwrap()
                .contains(&Value::String("CHAVE=abc".into()))
        );
        assert_eq!(env("c")["CHAVE"], Value::String("abc".into()));
        assert!(
            compose["services"]["a"]["environment"]
                .get("CHAVE")
                .is_none(),
            "o original não muda"
        );
    }
}
