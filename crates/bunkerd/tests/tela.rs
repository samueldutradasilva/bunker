//! A tela da máquina: quem pode abrir, e quando ela cai.

mod comum;

use bunkerd::maquinas::virsh_falso::VirshFalso;
use bunkerd::maquinas::{Maquinas, sistemas::Sistemas, virtuais::Virtuais};
use bunkerd::web::acesso::{Acesso, arquivo_de_acesso, definir_senha};
use bunkerd::web::{Arquivos, COOKIE, rotas_web};
use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UnixListener};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

const SENHA: &str = "senha sintética de teste";
const LIMITE: Duration = Duration::from_secs(5);

struct Bancada {
    acesso: Arc<Acesso>,
    endereco: String,
    cookie: String,
    _dados: tempfile::TempDir,
}

/// O que o QEMU de mentira faz depois de cumprimentar.
#[derive(Clone, Copy)]
enum Qemu {
    Repete,
    Sai,
    /// Manda sem parar, para encher o caminho até a página.
    Inunda,
}

async fn bancada(qemu: Qemu) -> Bancada {
    let comum::Bancada {
        mut estado, dados, ..
    } = comum::bancada_de_teste();
    let soquete = dados.path().join("vnc.sock");
    let ouvinte = UnixListener::bind(&soquete).unwrap();
    tokio::spawn(async move {
        while let Ok((mut c, _)) = ouvinte.accept().await {
            tokio::spawn(async move {
                c.write_all(b"RFB 003.008\n").await.unwrap();
                let mut b = vec![0; 64 * 1024];
                match qemu {
                    Qemu::Sai => {}
                    Qemu::Inunda => while c.write_all(&b).await.is_ok() {},
                    Qemu::Repete => {
                        while let Ok(n @ 1..) = c.read(&mut b).await {
                            c.write_all(&b[..n]).await.unwrap();
                        }
                    }
                }
            });
        }
    });
    let virsh = Arc::new(VirshFalso::default());
    *virsh.tela.lock().unwrap() = Some(soquete.display().to_string());
    virsh.por("bunker-casa", "<graphics type='vnc'>", 1);
    virsh.por("bunker-apagada", "<graphics type='vnc'>", 5);
    let marca = "<bunker:preparo teclado='abnt2'/>";
    for (nome, serie) in [("nova", "serie.sock"), ("antiga", "")] {
        virsh.por(&format!("bunker-{nome}"), &format!("{marca}{serie}"), 1);
    }
    // Um de cada vez, como a porta serial do QEMU: o segundo espera na fila.
    let pasta = dados.path().join("maquinas/nova");
    std::fs::create_dir_all(&pasta).unwrap();
    let serial = UnixListener::bind(pasta.join("serie.sock")).unwrap();
    tokio::spawn(async move {
        while let Ok((mut c, _)) = serial.accept().await {
            let mut b = [0; 1024];
            while let Ok(n @ 1..) = c.read(&mut b).await {
                c.write_all(&b[..n]).await.unwrap();
            }
        }
    });
    virsh.por("do-dono", "<graphics type='vnc'>", 1);
    let maquinas = Arc::new(Maquinas::new(virsh.clone()));
    let sistemas = Arc::new(Sistemas::new(vec![], dados.path(), virsh));
    estado.virtuais = Arc::new(Virtuais::new(maquinas, sistemas, dados.path()));

    let pasta = tempfile::tempdir().unwrap();
    for a in Arquivos::nomes() {
        std::fs::write(pasta.path().join(a), "").unwrap();
    }
    definir_senha(&arquivo_de_acesso(dados.path()), SENHA).unwrap();
    let acesso = Arc::new(Acesso::new(dados.path()));
    let Ok(cookie) = acesso.entrar(SENHA.into()).await.unwrap() else {
        panic!("não entrou");
    };
    let arquivos = Arquivos::carregar(pasta.path()).unwrap();
    let rotas = rotas_web(estado, acesso.clone(), arquivos, dados.path());
    let porta = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endereco = porta.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(porta, rotas).await });
    Bancada {
        acesso,
        endereco,
        cookie,
        _dados: dados,
    }
}

type Tela = WebSocketStream<MaybeTlsStream<TcpStream>>;

impl Bancada {
    /// `Err` traz o status da recusa.
    async fn abrir(
        &self,
        nome: &str,
        origem: Option<&str>,
        cookie: Option<&str>,
    ) -> Result<Tela, u16> {
        self.abrir_em("tela", nome, origem, cookie).await
    }

    async fn abrir_em(
        &self,
        canal: &str,
        nome: &str,
        origem: Option<&str>,
        cookie: Option<&str>,
    ) -> Result<Tela, u16> {
        let url = format!("ws://{}/api/virtuais/{nome}/{canal}", self.endereco);
        let mut pedido = url.into_client_request().unwrap();
        if let Some(o) = origem {
            pedido.headers_mut().insert("origin", o.parse().unwrap());
        }
        if let Some(c) = cookie {
            let c = format!("{COOKIE}={c}").parse().unwrap();
            pedido.headers_mut().insert("cookie", c);
        }
        match connect_async(pedido).await {
            Ok((tela, _)) => Ok(tela),
            Err(Error::Http(r)) => Err(r.status().as_u16()),
            Err(e) => panic!("{e}"),
        }
    }

    async fn abrir_certo(&self) -> Tela {
        let origem = format!("http://{}", self.endereco);
        self.abrir("casa", Some(&origem), Some(&self.cookie))
            .await
            .unwrap()
    }
}

/// Lê até a conexão acabar.
async fn cair(tela: &mut Tela) {
    timeout(LIMITE, async {
        while let Some(Ok(_)) = tela.next().await {}
    })
    .await
    .expect("a tela devia ter caído");
}

#[tokio::test]
async fn os_bytes_passam_nos_dois_sentidos() {
    let b = bancada(Qemu::Repete).await;
    let mut tela = b.abrir_certo().await;
    let ola = tela.next().await.unwrap().unwrap();
    assert_eq!(ola.into_data().as_ref(), b"RFB 003.008\n");
    tela.send(Message::Binary(vec![1, 2, 3].into()))
        .await
        .unwrap();
    let volta = tela.next().await.unwrap().unwrap();
    assert_eq!(volta.into_data().as_ref(), [1, 2, 3]);
}

#[tokio::test]
async fn so_o_dono_na_propria_pagina_abre() {
    let b = bancada(Qemu::Repete).await;
    let certa = format!("http://{}", b.endereco);
    let (certa, c) = (Some(certa.as_str()), Some(b.cookie.as_str()));
    let de_fora = Some("https://outro.exemplo.ts.net");
    for (nome, origem, cookie, status) in [
        ("casa", certa, None, 401),
        ("casa", certa, Some("0000"), 401),
        ("casa", de_fora, c, 403),
        ("casa", None, c, 403),
        ("casa", Some("null"), c, 403),
        ("apagada", certa, c, 409),
        ("outra", certa, c, 404),
        ("do-dono", certa, c, 404),
        ("..%2Fcasa", certa, c, 400),
    ] {
        let r = b.abrir(nome, origem, cookie).await;
        assert_eq!(r.err(), Some(status), "{nome} {origem:?} {cookie:?}");
    }
    assert!(b.abrir("casa", certa, c).await.is_ok());
}

#[tokio::test]
async fn sair_derruba_a_tela_aberta() {
    let b = bancada(Qemu::Repete).await;
    let mut tela = b.abrir_certo().await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    tela.send(Message::Binary(vec![7].into())).await.unwrap();
    tela.next().await.unwrap().unwrap(); // com sessão, continua de pé
    b.acesso.sair(&b.cookie);
    cair(&mut tela).await;
}

#[tokio::test]
async fn sair_derruba_ate_a_pagina_que_parou_de_ler() {
    let b = bancada(Qemu::Inunda).await;
    let mut tela = b.abrir_certo().await;
    // Ninguém lê: o caminho enche e o envio do servidor fica parado.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    b.acesso.sair(&b.cookie);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    cair(&mut tela).await;
}

#[tokio::test]
async fn maquina_que_desliga_fecha_a_tela() {
    let b = bancada(Qemu::Sai).await;
    cair(&mut b.abrir_certo().await).await;
}

#[tokio::test]
async fn ha_um_limite_de_telas_e_fechar_devolve_a_vaga() {
    let b = bancada(Qemu::Repete).await;
    let mut abertas = Vec::new();
    for _ in 0..8 {
        abertas.push(b.abrir_certo().await);
    }
    let origem = format!("http://{}", b.endereco);
    let nona = b.abrir("casa", Some(&origem), Some(&b.cookie)).await;
    assert_eq!(nona.err(), Some(429));
    abertas.clear();
    tokio::time::sleep(Duration::from_millis(300)).await;
    b.abrir_certo().await;
}

#[tokio::test]
async fn terminal_so_abre_para_o_dono_e_onde_existe() {
    let b = bancada(Qemu::Repete).await;
    let certa = format!("http://{}", b.endereco);
    let (certa, c) = (Some(certa.as_str()), Some(b.cookie.as_str()));
    for (nome, origem, cookie, status) in [
        ("nova", certa, None, 401),
        ("nova", certa, Some("0000"), 401),
        ("nova", Some("https://outro.exemplo.ts.net"), c, 403),
        ("nova", None, c, 403),
        ("antiga", certa, c, 409),  // ainda sem a porta serial
        ("casa", certa, c, 409),    // instalada à mão
        ("apagada", certa, c, 409), // desligada
        ("do-dono", certa, c, 404),
        ("..%2Fnova", certa, c, 400),
    ] {
        let r = b.abrir_em("terminal", nome, origem, cookie).await;
        assert_eq!(r.err(), Some(status), "{nome} {origem:?} {cookie:?}");
    }
    let mut t = b.abrir_em("terminal", "nova", certa, c).await.unwrap();
    t.send(Message::Binary(b"ls\n".to_vec().into()))
        .await
        .unwrap();
    assert_eq!(
        t.next().await.unwrap().unwrap().into_data().as_ref(),
        b"ls\n"
    );
    b.acesso.sair(&b.cookie);
    cair(&mut t).await;
}

#[tokio::test]
async fn abrir_o_terminal_de_novo_fecha_o_anterior() {
    let b = bancada(Qemu::Repete).await;
    let origem = format!("http://{}", b.endereco);
    let abrir = || b.abrir_em("terminal", "nova", Some(&origem), Some(&b.cookie));
    let mut primeiro = abrir().await.unwrap();
    let mut segundo = abrir().await.unwrap();
    let fim = timeout(LIMITE, primeiro.next()).await.unwrap();
    let Some(Ok(Message::Close(Some(motivo)))) = fim else {
        panic!("{fim:?}");
    };
    assert_eq!(u16::from(motivo.code), 4001);
    segundo.send(Message::Binary(vec![9].into())).await.unwrap();
    let volta = timeout(LIMITE, segundo.next()).await.unwrap();
    assert_eq!(volta.unwrap().unwrap().into_data().as_ref(), [9]);
}
