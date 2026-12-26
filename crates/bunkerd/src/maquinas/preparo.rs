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

/// O que precisa de internet é um serviço da máquina, e não um passo do
/// cloud-init: se ela for desligada no meio ou estiver sem rede, tenta de novo
/// ao ligar.
const SERVICO: &str = "[Unit]
Description=Teclado e área de trabalho pedidos no Bunker
Wants=network-online.target
After=network-online.target
ConditionPathExists=!/var/lib/bunker-preparada

[Service]
Type=oneshot
ExecStart=/usr/local/sbin/bunker-preparar
TimeoutStartSec=infinity

[Install]
WantedBy=multi-user.target
";

/// `JANELAS` e `TECLADO` são trocados em `descrever`. Os avisos vão sem acento
/// porque aparecem antes de o console saber desenhá-los.
const PREPARAR: &str = r#"#!/bin/sh
export DEBIAN_FRONTEND=noninteractive
JANELAS="@JANELAS@"
AVISO=/etc/issue.d/bunker.issue

avisar() {
  mkdir -p /etc/issue.d
  printf "$1" > "$AVISO"
  # Mostra o aviso, se ninguem entrou ainda.
  [ -n "$(who)" ] || systemctl --no-block restart getty@tty1
}
pacotes() { apt-get -q -y -o DPkg::Lock::Timeout=900 "$@"; }
instalar() { dpkg --configure -a && pacotes update && pacotes install "$@"; }
desistir() {
  avisar 'Nao consegui terminar de preparar a maquina. Confira a internet.\nTento de novo quando ela for reiniciada.\n\n'
  exit 1
}
teclado() {
  cat > /etc/default/keyboard <<FIM
@TECLADO@
XKBVARIANT=""
XKBOPTIONS=""
BACKSPACE="guess"
FIM
  setupcon --force
}

# O Debian pronto vem sem o programa que muda o teclado do console.
if ! command -v setupcon > /dev/null; then
  avisar 'Preparando o teclado. Espere um minuto antes de entrar.\n\n'
  instalar console-setup || desistir
fi
teclado

if [ -n "$JANELAS" ]; then
  avisar 'Instalando a area de trabalho. Leva uns 10 minutos.\nNao desligue: ela reinicia sozinha e abre as janelas quando acabar.\n\n'
  # Sem aspas: cada pacote e um argumento.
  instalar $JANELAS || desistir
  # A instalacao pode ter trocado o teclado pelo padrao dela.
  teclado
fi

touch /var/lib/bunker-preparada
if [ -n "$JANELAS" ]; then
  rm -f "$AVISO"
  systemctl set-default graphical.target
  # Quem entrou no console durante a instalacao tem uma sessao sem o que a area
  # de trabalho precisa. Uma partida nova vale para todos.
  systemctl --no-block reboot
elif [ -e "$AVISO" ]; then
  avisar ''
  rm -f "$AVISO"
fi
"#;

/// O Debian esconde os usuários na entrada; com uma conta só, mostrá-la poupa
/// digitar.
const ENTRADA: &str = "[Seat:*]\ngreeter-hide-users=false\n";

/// A porta serial não conta o tamanho da janela: quem entra por ela pergunta ao
/// terminal, uma vez, onde fica o último canto.
const TAMANHO: &str = r#"if [ -n "$BASH_VERSION" ] && [ "$(tty)" = /dev/ttyS0 ]; then
  export TERM=xterm-256color
  printf '\0337\033[999;999H\033[6n\0338'
  IFS='[;' read -rs -t 2 -d R _ bunker_l bunker_c
  case "$bunker_l$bunker_c" in
    '' | *[!0-9]*) ;;
    *) stty rows "$bunker_l" cols "$bunker_c" ;;
  esac
  unset bunker_l bunker_c
fi
"#;

/// Aviso do núcleo por cima do que o dono digita parece travamento.
const CALADO: &str = "kernel.printk = 3 4 1 3\n";

/// Desligar pelo Bunker é como apertar o botão da máquina. A área de trabalho
/// tomaria o botão para si e perguntaria, numa tela que o dono pode não ver.
const BOTAO: &str = "[Login]\nHandlePowerKey=poweroff\nPowerKeyIgnoreInhibited=yes\n";

/// Sem isto, o disco do preparo aparece na área de trabalho.
const ESCONDER: &str = "ENV{ID_FS_LABEL}==\"cidata\", ENV{UDISKS_IGNORE}=\"1\"\n";

/// O `user-data` do cloud-init.
pub fn descrever(maquina: &str, p: &Preparo, janelas: &[String]) -> String {
    let embaralhada = sha_crypt::sha512_simple(
        &p.senha,
        &sha_crypt::Sha512Params::new(200_000).expect("dentro do que o formato aceita"),
    )
    .expect("o sorteio do sistema não falha");
    let (layout, modelo) = match p.teclado {
        Teclado::Abnt2 => ("br", "abnt2"),
        Teclado::Americano => ("us", "pc105"),
    };
    let janelas = if p.janelas {
        janelas.join(" ")
    } else {
        String::new()
    };
    let preparar = PREPARAR.replace("@JANELAS@", &janelas).replace(
        "@TECLADO@",
        &format!("XKBLAYOUT=\"{layout}\"\nXKBMODEL=\"{modelo}\""),
    );
    let tudo = json!({
        "hostname": maquina,
        "manage_etc_hosts": "localhost",
        "locale": "pt_BR.UTF-8",
        "timezone": "America/Sao_Paulo",
        // No Debian, o idioma só é gerado se já estiver nesta lista.
        "bootcmd": ["grep -qs '^pt_BR.UTF-8' /etc/locale.gen || echo 'pt_BR.UTF-8 UTF-8' >> /etc/locale.gen"],
        "users": [{
            "name": p.usuario,
            "gecos": p.usuario,
            "groups": ["sudo"],
            "shell": "/bin/bash",
            "lock_passwd": false,
            "passwd": embaralhada,
        }],
        "ssh_pwauth": false,
        "write_files": [
            { "path": "/usr/local/sbin/bunker-preparar", "permissions": "0755", "content": preparar },
            { "path": "/etc/systemd/system/bunker-preparar.service", "content": SERVICO },
            { "path": "/etc/lightdm/lightdm.conf.d/50-bunker.conf", "content": ENTRADA },
            { "path": "/etc/udev/rules.d/90-bunker.rules", "content": ESCONDER },
            { "path": "/etc/profile.d/bunker-terminal.sh", "content": TAMANHO },
            { "path": "/etc/sysctl.d/90-bunker.conf", "content": CALADO },
            { "path": "/etc/systemd/logind.conf.d/50-bunker.conf", "content": BOTAO },
        ],
        // Depois da primeira vez o cloud-init não tem mais o que fazer.
        // Desligado, ele não cria outra conta se o disco do preparo sumir.
        "runcmd": [
            ["touch", "/etc/cloud/cloud-init.disabled"],
            ["sysctl", "-q", "-p", "/etc/sysctl.d/90-bunker.conf"],
            ["systemctl", "enable", "--now", "--no-block", "bunker-preparar.service"],
        ],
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
        assert_eq!(lido["hostname"], "casa");
        let roteiro = |texto: &str| -> String {
            let v: serde_json::Value =
                serde_json::from_str(texto.strip_prefix("#cloud-config\n").unwrap()).unwrap();
            v["write_files"][0]["content"].as_str().unwrap().into()
        };
        assert!(roteiro(&texto).contains("\nXKBLAYOUT=\"br\"\nXKBMODEL=\"abnt2\"\n"));
        assert!(roteiro(&texto).contains("\nJANELAS=\"\"\n"));

        p.janelas = true;
        let texto = descrever("casa", &p, &["xfce4".into(), "lightdm".into()]);
        assert!(roteiro(&texto).contains("\nJANELAS=\"xfce4 lightdm\"\n"));
        assert!(!roteiro(&texto).contains("@JANELAS@") && !roteiro(&texto).contains("@TECLADO@"));
    }
}
