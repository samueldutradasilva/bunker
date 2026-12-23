//! Abre o socket da API local (decisão 0015).

use std::io::{Error, ErrorKind, Result};
use std::os::unix::fs::{FileTypeExt, PermissionsExt, chown};
use std::path::Path;
use tokio::net::UnixListener;

/// Abre o socket só para o usuário do serviço (e o root). Com `grupo`, quem
/// estiver nele também entra. Grupo que não existe é erro: melhor não ligar
/// do que ligar com um acesso diferente do pedido.
pub fn abrir(caminho: &Path, grupo: Option<&str>) -> Result<UnixListener> {
    let gid = grupo.map(id_do_grupo).transpose()?;
    tirar_o_antigo(caminho)?;
    // Nasce com a permissão que o umask deixar (no serviço, 0027: ninguém de
    // fora conecta) e logo recebe a certa.
    let ouvinte = UnixListener::bind(caminho)?;
    let modo = |m| std::fs::set_permissions(caminho, std::fs::Permissions::from_mode(m));
    modo(0o600)?;
    if let Some(gid) = gid {
        chown(caminho, None, Some(gid))?;
        modo(0o660)?;
    }
    Ok(ouvinte)
}

fn id_do_grupo(nome: &str) -> Result<u32> {
    match nix::unistd::Group::from_name(nome) {
        Ok(Some(g)) => Ok(g.gid.as_raw()),
        Ok(None) => Err(Error::new(
            ErrorKind::NotFound,
            format!("o grupo \"{nome}\" não existe neste servidor"),
        )),
        Err(e) => Err(e.into()),
    }
}

/// Um `bunkerd` que caiu deixa o arquivo para trás. Só apaga se for mesmo um
/// socket e ninguém atender nele.
fn tirar_o_antigo(caminho: &Path) -> Result<()> {
    let existente = match std::fs::symlink_metadata(caminho) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if !existente.file_type().is_socket() {
        return Err(Error::new(
            ErrorKind::AlreadyExists,
            format!("{} existe e não é um socket", caminho.display()),
        ));
    }
    match std::os::unix::net::UnixStream::connect(caminho) {
        Err(e) if e.kind() == ErrorKind::ConnectionRefused => std::fs::remove_file(caminho),
        Ok(_) => Err(Error::new(
            ErrorKind::AddrInUse,
            format!("já há um bunkerd atendendo em {}", caminho.display()),
        )),
        Err(e) => Err(e),
    }
}
