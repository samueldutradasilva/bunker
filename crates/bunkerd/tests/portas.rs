//! O `bunkerd` de verdade, num processo à parte.
//!
//! Fica fora de `soquete.rs` de propósito: ao criar um processo, o filho
//! segura por um instante cópias dos sockets abertos pelos outros testes do
//! mesmo arquivo, e "ninguém atende mais neste socket" deixa de ser verdade.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn modo(p: &Path) -> u32 {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

/// O programa de verdade: a única porta aberta é a da interface, com login.
#[test]
fn o_bunkerd_so_abre_a_porta_da_interface() {
    let d = tempfile::tempdir().unwrap();
    for nome in [
        "index.html",
        "estilo.css",
        "inicio.js",
        "interface.js",
        "interface_bg.wasm",
    ] {
        std::fs::write(d.path().join(nome), "").unwrap();
    }
    let soquete = d.path().join("api.sock");
    let livre = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let porta = livre.local_addr().unwrap().port();
    drop(livre);
    let catalogo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalogo");
    let mut filho = Command::new(env!("CARGO_BIN_EXE_bunkerd"))
        .env_remove("BUNKERD_GRUPO")
        .arg("--dados")
        .arg(d.path())
        .arg("--interface")
        .arg(d.path())
        .arg("--catalogo")
        .arg(catalogo)
        .arg("--soquete")
        .arg(&soquete)
        .args(["--endereco-web", &format!("127.0.0.1:{porta}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let inicio = Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", porta)).is_err() {
        assert!(inicio.elapsed() < Duration::from_secs(20), "não subiu");
        std::thread::sleep(Duration::from_millis(50));
    }
    let portas = portas_de(filho.id());
    let modo_do_soquete = modo(&soquete);
    filho.kill().unwrap();
    filho.wait().unwrap();
    assert_eq!(portas, [porta]);
    assert_eq!(modo_do_soquete, 0o600);
}

/// Portas TCP em que o processo escuta, segundo o Linux.
fn portas_de(pid: u32) -> Vec<u16> {
    let meus: Vec<PathBuf> = std::fs::read_dir(format!("/proc/{pid}/fd"))
        .unwrap()
        .filter_map(|f| std::fs::read_link(f.ok()?.path()).ok())
        .collect();
    let mut portas = Vec::new();
    for tabela in ["tcp", "tcp6"] {
        let Ok(texto) = std::fs::read_to_string(format!("/proc/{pid}/net/{tabela}")) else {
            continue;
        };
        for linha in texto.lines().skip(1) {
            let c: Vec<&str> = linha.split_whitespace().collect();
            let escutando = c[3] == "0A";
            if escutando && meus.contains(&PathBuf::from(format!("socket:[{}]", c[9]))) {
                let porta = c[1].rsplit(':').next().unwrap();
                portas.push(u16::from_str_radix(porta, 16).unwrap());
            }
        }
    }
    portas
}
