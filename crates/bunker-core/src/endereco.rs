//! Endereço em que a interface web do `bunkerd` escuta.
//!
//! Ela fala HTTP puro, então só atende dentro do próprio servidor; quem a leva
//! para fora, com HTTPS, é o Tailscale (decisão 0013). Por isso
//! este tipo **não deixa existir** um endereço que não seja de loopback:
//! se não dá para construir o valor errado, não dá para usá-lo por engano.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::str::FromStr;

/// Porta padrão da interface web.
pub const PORTA_PADRAO: u16 = 7172;

/// Um endereço garantidamente de loopback (`127.0.0.0/8` ou `::1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnderecoLocal(SocketAddr);

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ErroEndereco {
    #[error("endereço inválido: {0}")]
    Invalido(String),
    #[error("o bunkerd só escuta dentro do próprio servidor (127.0.0.1 ou ::1); recusado: {0}")]
    NaoLocal(SocketAddr),
}

impl EnderecoLocal {
    /// Aceita o endereço só se for de loopback.
    pub fn novo(addr: SocketAddr) -> Result<Self, ErroEndereco> {
        if addr.ip().is_loopback() {
            Ok(Self(addr))
        } else {
            Err(ErroEndereco::NaoLocal(addr))
        }
    }

    /// `127.0.0.1` na porta indicada (0 = o sistema escolhe uma livre).
    pub fn na_porta(porta: u16) -> Self {
        Self(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), porta))
    }

    pub fn socket_addr(&self) -> SocketAddr {
        self.0
    }
}

impl Default for EnderecoLocal {
    fn default() -> Self {
        Self::na_porta(PORTA_PADRAO)
    }
}

impl FromStr for EnderecoLocal {
    type Err = ErroEndereco;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let addr: SocketAddr = s
            .parse()
            .map_err(|_| ErroEndereco::Invalido(s.to_string()))?;
        Self::novo(addr)
    }
}

impl fmt::Display for EnderecoLocal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn aceita_loopback_ipv4_e_ipv6() {
        assert!("127.0.0.1:7171".parse::<EnderecoLocal>().is_ok());
        assert!("127.0.0.53:80".parse::<EnderecoLocal>().is_ok());
        assert!("[::1]:7171".parse::<EnderecoLocal>().is_ok());
    }

    #[test]
    fn recusa_qualquer_endereco_que_nao_seja_loopback() {
        // Teste adversarial: cada um destes exporia a senha sem HTTPS.
        for s in [
            "0.0.0.0:7171",
            "[::]:7171",
            "192.168.1.127:7171",
            "100.64.158.70:7171",
            "[::ffff:127.0.0.1]:7171",
        ] {
            let r = s.parse::<EnderecoLocal>();
            assert!(
                matches!(r, Err(ErroEndereco::NaoLocal(_))),
                "{s} deveria ser recusado, veio {r:?}"
            );
        }
    }

    #[test]
    fn recusa_texto_que_nao_e_endereco() {
        assert!(matches!(
            "localhost:7171".parse::<EnderecoLocal>(),
            Err(ErroEndereco::Invalido(_))
        ));
    }

    #[test]
    fn padrao_e_127_0_0_1_na_porta_padrao() {
        assert_eq!(
            EnderecoLocal::default().to_string(),
            format!("127.0.0.1:{PORTA_PADRAO}")
        );
    }
}
