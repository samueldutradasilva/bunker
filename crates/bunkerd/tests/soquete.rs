//! O socket da API local: quem abre, e o que acontece ao religar.

use std::io::ErrorKind;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn modo(p: &Path) -> u32 {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

fn meu_grupo() -> nix::unistd::Group {
    nix::unistd::Group::from_gid(nix::unistd::getegid())
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn so_o_dono_ou_o_grupo_pedido_abrem() {
    let d = tempfile::tempdir().unwrap();
    let s = d.path().join("api.sock");
    let ouvinte = bunkerd::soquete::abrir(&s, None).unwrap();
    assert_eq!(modo(&s), 0o600);
    drop(ouvinte);
    let g = meu_grupo();
    let _ouvinte = bunkerd::soquete::abrir(&s, Some(&g.name)).unwrap();
    assert_eq!(modo(&s), 0o660);
    assert_eq!(std::fs::metadata(&s).unwrap().gid(), g.gid.as_raw());
}

#[tokio::test]
async fn grupo_que_nao_existe_impede_de_ligar() {
    let d = tempfile::tempdir().unwrap();
    let s = d.path().join("api.sock");
    let e = bunkerd::soquete::abrir(&s, Some("grupo-que-nao-existe")).unwrap_err();
    assert!(e.to_string().contains("grupo-que-nao-existe"));
    assert!(!s.exists());
}

#[tokio::test]
async fn religa_sobre_o_resto_antigo_mas_nao_sobre_outro_nem_sobre_arquivo() {
    let d = tempfile::tempdir().unwrap();
    let s = d.path().join("api.sock");
    let primeiro = bunkerd::soquete::abrir(&s, None).unwrap();
    let e = bunkerd::soquete::abrir(&s, None).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::AddrInUse);
    drop(primeiro);
    assert!(s.exists(), "o arquivo fica para trás");
    bunkerd::soquete::abrir(&s, None).unwrap();

    let arquivo = d.path().join("importante.txt");
    std::fs::write(&arquivo, "não apague").unwrap();
    let link = d.path().join("link.sock");
    std::os::unix::fs::symlink(&arquivo, &link).unwrap();
    for ruim in [&arquivo, &link] {
        let e = bunkerd::soquete::abrir(ruim, None).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::AlreadyExists);
    }
    assert_eq!(std::fs::read_to_string(&arquivo).unwrap(), "não apague");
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
