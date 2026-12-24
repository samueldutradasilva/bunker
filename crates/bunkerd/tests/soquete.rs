//! O socket da API local: quem abre, e o que acontece ao religar.

use std::io::ErrorKind;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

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
