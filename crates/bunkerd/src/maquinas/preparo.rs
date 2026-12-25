//! O preparo de um sistema pronto (decisão 0027): a conta do dono, o teclado,
//! o idioma e, se ele quis, a área de trabalho.
//!
//! Quem aplica é o cloud-init, que já vem nas imagens. Ele lê YAML, e JSON é
//! YAML: escrever em JSON não deixa um texto do dono virar outra instrução.

use bunker_core::api::{Preparo, Teclado};
use serde_json::json;

/// Contas e grupos que o Linux já tem ou que ganham poder com esse nome.
const RESERVADOS: &str = "root daemon bin sys sync games man lp mail news uucp proxy www-data \
    backup list irc nobody nogroup adm tty disk kmem dialout fax voice cdrom floppy tape sudo \
    audio dip operator src shadow utmp video sasl plugdev staff users input sgx kvm render \
    crontab messagebus syslog sshd uuidd tcpdump landscape polkitd pollinate tss usbmux lxd \
    docker admin wheel netdev lightdm avahi colord pulse rtkit saned geoclue dnsmasq \
    fwupd-refresh dhcpcd cloud-init";

pub fn conferir(p: &Preparo) -> Result<(), &'static str> {
    let u = &p.usuario;
    if !((1..=30).contains(&u.len())
        && u.starts_with(|c: char| c.is_ascii_lowercase())
        && u.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
    {
        return Err(
            "o usuário precisa ter de 1 a 30 letras minúsculas sem acento, números ou hífens, e começar com letra",
        );
    }
    if u.starts_with("systemd-") || RESERVADOS.split_whitespace().any(|r| r == u) {
        return Err("esse usuário já é do próprio Linux; escolha outro");
    }
    // Um acento na senha depende do teclado e pode trancar o dono do lado de fora.
    if !(8..=72).contains(&p.senha.len()) || !p.senha.chars().all(|c| (' '..='~').contains(&c)) {
        return Err("a senha precisa ter de 8 a 72 letras, números ou símbolos, sem acento");
    }
    Ok(())
}

/// A área de trabalho é um serviço da máquina, e não um passo do cloud-init:
/// se ela for desligada no meio ou estiver sem internet, tenta de novo ao ligar.
const SERVICO: &str = "[Unit]
Description=Instala a área de trabalho pedida no Bunker
Wants=network-online.target
After=network-online.target
ConditionPathExists=!/var/lib/bunker-janelas-prontas

[Service]
Type=oneshot
ExecStart=/usr/local/sbin/bunker-janelas
TimeoutStartSec=infinity

[Install]
WantedBy=multi-user.target
";

const INSTALADOR: &str = r#"#!/bin/sh
export DEBIAN_FRONTEND=noninteractive
AVISO=/etc/issue.d/bunker.issue
if dpkg --configure -a \
  && apt-get -q -o DPkg::Lock::Timeout=900 update \
  && apt-get -q -y -o DPkg::Lock::Timeout=900 install PACOTES
then
  rm -f "$AVISO"
  touch /var/lib/bunker-janelas-prontas
  systemctl set-default graphical.target
  systemctl --no-block start graphical.target
else
  printf 'Nao consegui instalar a area de trabalho. Confira a internet.\nTento de novo quando a maquina for reiniciada.\n\n' > "$AVISO"
  systemctl --no-block restart getty@tty1
  exit 1
fi
"#;

// Sem acento: este texto aparece antes de a letra do console estar pronta.
const AVISO: &str = "Instalando a area de trabalho. Leva uns 10 minutos.\n\
    Nao desligue: a tela muda sozinha quando acabar.\n\n";

/// O `user-data` do cloud-init.
pub fn descrever(maquina: &str, p: &Preparo, janelas: &[String]) -> String {
    let embaralhada = sha_crypt::sha512_simple(
        &p.senha,
        &sha_crypt::Sha512Params::new(200_000).expect("dentro do que o formato aceita"),
    )
    .expect("o sorteio do sistema não falha");
    let teclado = match p.teclado {
        Teclado::Abnt2 => json!({ "layout": "br", "model": "abnt2" }),
        Teclado::Americano => json!({ "layout": "us", "model": "pc105" }),
    };
    // Depois da primeira vez o cloud-init não tem mais o que fazer. Desligado,
    // ele não cria outra conta se o disco do preparo sumir.
    let mut comandos = vec![json!(["touch", "/etc/cloud/cloud-init.disabled"])];
    let mut arquivos = Vec::new();
    if p.janelas {
        let instalador = INSTALADOR.replace("PACOTES", &janelas.join(" "));
        arquivos = vec![
            json!({ "path": "/usr/local/sbin/bunker-janelas", "permissions": "0755", "content": instalador }),
            json!({ "path": "/etc/systemd/system/bunker-janelas.service", "content": SERVICO }),
            json!({ "path": "/etc/issue.d/bunker.issue", "content": AVISO }),
        ];
        comandos.push(json!([
            "systemctl",
            "enable",
            "--now",
            "--no-block",
            "bunker-janelas.service"
        ]));
    }
    let tudo = json!({
        "hostname": maquina,
        "manage_etc_hosts": "localhost",
        "locale": "pt_BR.UTF-8",
        "timezone": "America/Sao_Paulo",
        "keyboard": teclado,
        "users": [{
            "name": p.usuario,
            "gecos": p.usuario,
            "groups": ["sudo"],
            "shell": "/bin/bash",
            "lock_passwd": false,
            "passwd": embaralhada,
        }],
        "ssh_pwauth": false,
        "write_files": arquivos,
        "runcmd": comandos,
    });
    format!("#cloud-config\n{tudo:#}\n")
}

#[cfg(test)]
mod testes {
    use super::*;

    fn preparo(usuario: &str, senha: &str) -> Preparo {
        Preparo {
            usuario: usuario.into(),
            senha: senha.into(),
            teclado: Teclado::Abnt2,
            janelas: false,
        }
    }

    #[test]
    fn recusa_conta_que_nao_serviria() {
        assert_eq!(conferir(&preparo("samuel", "a'b\"c: {}\\ #")), Ok(()));
        for ruim in [
            "",
            "Samuel",
            "1a",
            "-a",
            "a b",
            "a:b",
            "é",
            "a\n",
            "root",
            "sudo",
            "admin",
            "systemd-network",
        ] {
            assert!(
                conferir(&preparo(ruim, "senha de teste")).is_err(),
                "{ruim:?}"
            );
        }
        for ruim in ["", "curta77", "com acentó", "duas\nlinhas", &"a".repeat(73)] {
            assert!(conferir(&preparo("a", ruim)).is_err(), "{ruim:?}");
        }
    }

    #[test]
    fn a_senha_so_sai_embaralhada() {
        let mut p = preparo("samuel", "segredo de teste");
        assert!(!format!("{p:?}").contains("segredo"));
        let texto = descrever("casa", &p, &[]);
        assert!(!texto.contains("segredo"));
        let lido: serde_json::Value =
            serde_json::from_str(texto.strip_prefix("#cloud-config\n").unwrap()).unwrap();
        let guardada = lido["users"][0]["passwd"].as_str().unwrap();
        assert!(sha_crypt::sha512_check("segredo de teste", guardada).is_ok());
        assert!(sha_crypt::sha512_check("outra senha", guardada).is_err());
        assert_eq!(lido["keyboard"]["layout"], "br");
        assert_eq!(lido["hostname"], "casa");
        assert!(!texto.contains("bunker-janelas"));

        p.janelas = true;
        let texto = descrever("casa", &p, &["xfce4".into(), "lightdm".into()]);
        assert!(texto.contains("install xfce4 lightdm\\n"), "{texto}");
    }
}
