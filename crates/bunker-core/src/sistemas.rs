//! A lista de sistemas para as máquinas virtuais (`catalogo/sistemas.toml`).
//!
//! O dono escolhe por `id`; endereço e SHA-256 vêm só deste arquivo.

use serde::Deserialize;

/// Nome do arquivo dentro da pasta do catálogo.
pub const ARQUIVO_SISTEMAS: &str = "sistemas.toml";
const TAMANHO_MAXIMO: u64 = 20 << 30;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sistema {
    pub id: String,
    pub nome: String,
    pub versao: String,
    /// Em bytes.
    pub tamanho: u64,
    pub sha256: String,
    /// Na ordem de tentar.
    pub enderecos: Vec<String>,
    /// Já instalado, à espera da conta do dono. Senão, é um instalador.
    #[serde(default)]
    pub pronto: bool,
    /// Pacotes da área de trabalho, para um sistema pronto.
    #[serde(default)]
    pub janelas: Vec<String>,
}

impl Sistema {
    /// Como o dono o vê. A versão de um sistema pronto é só a data em que a
    /// imagem foi feita.
    pub fn rotulo(&self) -> String {
        if self.pronto {
            self.nome.clone()
        } else {
            format!("{} {}", self.nome, self.versao)
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Arquivo {
    #[serde(default)]
    sistema: Vec<Sistema>,
}

/// Lê e confere. Um sistema errado recusa a lista inteira: ela é do próprio
/// Bunker, então o erro é nosso e tem de aparecer.
pub fn ler(texto: &str) -> Result<Vec<Sistema>, String> {
    let lista = toml::from_str::<Arquivo>(texto)
        .map_err(|e| e.to_string())?
        .sistema;
    for (i, s) in lista.iter().enumerate() {
        conferir(s).map_err(|m| format!("sistema \"{}\": {m}", s.id))?;
        if lista[..i].iter().any(|a| a.id == s.id) {
            return Err(format!("sistema \"{}\" repetido", s.id));
        }
    }
    Ok(lista)
}

/// `id` e `versao` viram nome de pasta e de arquivo.
fn conferir(s: &Sistema) -> Result<(), &'static str> {
    let so = |t: &str, extra: char| {
        (1..=40).contains(&t.len())
            && t.starts_with(|c: char| c.is_ascii_alphanumeric())
            && t.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == extra)
    };
    if !so(&s.id, '-') {
        return Err("id só pode ter letras minúsculas, números e hífen");
    }
    if !so(&s.versao, '.') {
        return Err("versão só pode ter letras minúsculas, números e ponto");
    }
    if s.sha256.len() != 64 || !s.sha256.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) {
        return Err("o SHA-256 precisa de 64 dígitos de 0 a f, minúsculos");
    }
    if !(1..=TAMANHO_MAXIMO).contains(&s.tamanho) {
        return Err("tamanho fora do limite (até 20 GB)");
    }
    if s.enderecos.is_empty() || s.enderecos.iter().any(|e| !e.starts_with("https://")) {
        return Err("os endereços precisam começar com https://");
    }
    if s.janelas.iter().any(|p| !so(p, '-')) {
        return Err("pacote só pode ter letras minúsculas, números e hífen");
    }
    if s.pronto == s.janelas.is_empty() {
        return Err("janelas são só para sistema pronto, e ele precisa delas");
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    const BOM: &str = r#"
[[sistema]]
id = "debian"
nome = "Debian"
versao = "13.8.0"
tamanho = 10
sha256 = "3770c7a54890f7574a68a8b402e553806a81d6bccfb379554caad3a9a857931e"
enderecos = ["https://exemplo.org/a.iso"]
"#;

    #[test]
    fn a_lista_do_repositorio_e_valida() {
        let lista = ler(include_str!("../../../catalogo/sistemas.toml")).unwrap();
        let ids: Vec<&str> = lista.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["ubuntu-pronto", "debian-pronto", "ubuntu", "debian"]);
    }

    #[test]
    fn recusa_o_que_poderia_virar_caminho_ou_download_inseguro() {
        assert_eq!(ler(BOM).unwrap().len(), 1);
        for (de, para) in [
            ("\"debian\"", "\"../debian\""),
            ("\"debian\"", "\"\""),
            ("13.8.0", "../13"),
            ("13.8.0", ".."),
            ("13.8.0", "13/8"),
            ("https://", "http://"),
            ("https://", "file://"),
            ("[\"https://exemplo.org/a.iso\"]", "[]"),
            ("3770c7", "3770C7"),
            ("3770c7", ""),
            ("tamanho = 10", "tamanho = 0"),
            ("tamanho = 10", "tamanho = 99999999999"),
            ("nome =", "outro = 1\nnome ="),
            ("nome =", "pronto = true\nnome ="),
            ("nome =", "janelas = [\"xfce4\"]\nnome ="),
            ("nome =", "pronto = true\njanelas = [\"a; reboot\"]\nnome ="),
            ("nome =", "pronto = true\njanelas = [\"-y\"]\nnome ="),
        ] {
            let ruim = BOM.replace(de, para);
            assert_ne!(ruim, BOM);
            assert!(ler(&ruim).is_err(), "{de} → {para}");
        }
        let pronto = BOM.replace("nome =", "pronto = true\njanelas = [\"xfce4\"]\nnome =");
        assert_eq!(ler(&pronto).unwrap()[0].rotulo(), "Debian");
        assert_eq!(ler(BOM).unwrap()[0].rotulo(), "Debian 13.8.0");
        assert!(ler(&BOM.repeat(2)).unwrap_err().contains("repetido"));
    }
}
