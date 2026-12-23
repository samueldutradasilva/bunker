//! Quem pode usar a interface: uma senha (a do dono) e as sessões abertas.
//!
//! A senha é definida no próprio servidor (`bunkerd senha`), direto no
//! arquivo, sem passar pela API: assim nenhum programa que alcance a porta
//! local consegue trocá-la. O arquivo guarda só o hash Argon2id.
//! As sessões ficam na memória: reiniciar o `bunkerd` pede login de novo.

use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const SENHA_MINIMA: usize = 12;
const SENHA_MAXIMA: usize = 200;
const VALIDADE: Duration = Duration::from_secs(24 * 3600);
const SESSOES_ABERTAS: usize = 20;
/// Depois destas falhas seguidas, ninguém tenta de novo até a pausa passar.
const FALHAS_SEGUIDAS: u32 = 5;
const PAUSA: Duration = Duration::from_secs(60);

#[derive(Serialize, Deserialize)]
struct Arquivo {
    formato: u32,
    senha: String,
}

type Resumo = [u8; 32];

struct Sessao {
    /// Resumo do hash da senha que abriu a sessão: trocar a senha a derruba.
    senha: Resumo,
    ate: Instant,
}

#[derive(Default)]
struct Memoria {
    sessoes: HashMap<Resumo, Sessao>,
    falhas: u32,
    pausa_ate: Option<Instant>,
}

pub struct Acesso {
    arquivo: PathBuf,
    memoria: Mutex<Memoria>,
    /// Conferir uma senha gasta memória e processador de propósito. Uma por
    /// vez, para uma rajada de tentativas não derrubar o servidor.
    vez: tokio::sync::Mutex<()>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Recusa {
    SenhaErrada,
    /// A interface ainda não tem senha.
    SemSenha,
    MuitasTentativas,
}

fn resumo(texto: &str) -> Resumo {
    Sha256::digest(texto.as_bytes()).into()
}

fn aleatorio<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(bytes)
}

pub fn arquivo_de_acesso(dados: &Path) -> PathBuf {
    dados.join("acesso.json")
}

/// Grava o hash da senha, legível só pelo dono do serviço.
pub fn definir_senha(arquivo: &Path, senha: &str) -> io::Result<()> {
    let invalida = |m: String| Err(io::Error::new(io::ErrorKind::InvalidInput, m));
    if senha.chars().count() < SENHA_MINIMA {
        return invalida(format!(
            "a senha precisa de pelo menos {SENHA_MINIMA} caracteres"
        ));
    }
    if senha.len() > SENHA_MAXIMA {
        return invalida("senha longa demais".into());
    }
    let sal =
        SaltString::encode_b64(&aleatorio::<16>()?).map_err(|e| io::Error::other(e.to_string()))?;
    let hash = Argon2::default()
        .hash_password(senha.as_bytes(), &sal)
        .map_err(|e| io::Error::other(e.to_string()))?
        .to_string();
    let texto = serde_json::to_string(&Arquivo {
        formato: 1,
        senha: hash,
    })?;
    let temporario = arquivo.with_extension("tmp");
    // Um .tmp esquecido poderia ter outra permissão: começa sempre do zero.
    match std::fs::remove_file(&temporario) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporario)?;
    f.write_all(texto.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(&temporario, arquivo)
}

impl Acesso {
    pub fn new(dados: &Path) -> Self {
        Self {
            arquivo: arquivo_de_acesso(dados),
            memoria: Mutex::default(),
            vez: tokio::sync::Mutex::new(()),
        }
    }

    /// O hash de agora, lido do disco: trocar a senha vale na hora.
    /// Arquivo ausente ou ilegível não deixa ninguém entrar.
    fn hash_da_senha(&self) -> Option<String> {
        let texto = std::fs::read_to_string(&self.arquivo).ok()?;
        match serde_json::from_str::<Arquivo>(&texto) {
            Ok(a) => Some(a.senha),
            Err(_) => {
                tracing::error!(
                    "{} está ilegível; rode `bunkerd senha`",
                    self.arquivo.display()
                );
                None
            }
        }
    }

    /// Confere a senha e abre uma sessão. Devolve o código que vai no cookie.
    pub async fn entrar(&self, senha: String) -> io::Result<Result<String, Recusa>> {
        let _vez = self.vez.lock().await;
        {
            let mut m = self.memoria.lock().unwrap();
            match m.pausa_ate {
                Some(ate) if ate > Instant::now() => return Ok(Err(Recusa::MuitasTentativas)),
                Some(_) => (m.pausa_ate, m.falhas) = (None, 0),
                None => {}
            }
        }
        let Some(hash) = self.hash_da_senha() else {
            return Ok(Err(Recusa::SemSenha));
        };
        let guardado = hash.clone();
        let confere = senha.len() <= SENHA_MAXIMA
            && tokio::task::spawn_blocking(move || {
                PasswordHash::new(&guardado).is_ok_and(|h| {
                    Argon2::default()
                        .verify_password(senha.as_bytes(), &h)
                        .is_ok()
                })
            })
            .await
            .map_err(|e| io::Error::other(e.to_string()))?;
        let codigo: String = aleatorio::<32>()?
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let mut m = self.memoria.lock().unwrap();
        if !confere {
            m.falhas += 1;
            if m.falhas >= FALHAS_SEGUIDAS {
                m.pausa_ate = Some(Instant::now() + PAUSA);
            }
            return Ok(Err(Recusa::SenhaErrada));
        }
        m.falhas = 0;
        let agora = Instant::now();
        m.sessoes.retain(|_, s| s.ate > agora);
        if m.sessoes.len() >= SESSOES_ABERTAS {
            let mais_antiga = m.sessoes.iter().min_by_key(|(_, s)| s.ate).map(|(k, _)| *k);
            mais_antiga.map(|k| m.sessoes.remove(&k));
        }
        m.sessoes.insert(
            resumo(&codigo),
            Sessao {
                senha: resumo(&hash),
                ate: agora + VALIDADE,
            },
        );
        Ok(Ok(codigo))
    }

    pub fn sessao_vale(&self, codigo: &str) -> bool {
        let Some(hash) = self.hash_da_senha() else {
            return false;
        };
        let m = self.memoria.lock().unwrap();
        m.sessoes
            .get(&resumo(codigo))
            .is_some_and(|s| s.ate > Instant::now() && s.senha == resumo(&hash))
    }

    pub fn sair(&self, codigo: &str) {
        self.memoria.lock().unwrap().sessoes.remove(&resumo(codigo));
    }

    /// Só para testes: faz de conta que `tempo` passou.
    #[doc(hidden)]
    pub fn adiantar(&self, tempo: Duration) {
        let mut m = self.memoria.lock().unwrap();
        for s in m.sessoes.values_mut() {
            s.ate = s.ate.checked_sub(tempo).unwrap_or(s.ate);
        }
        m.pausa_ate = m.pausa_ate.and_then(|p| p.checked_sub(tempo));
    }
}
