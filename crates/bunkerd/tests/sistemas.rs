//! Baixar e apagar sistemas, com um `curl` de mentira que escreve arquivos.

use bunker_core::api::SituacaoDoSistema::{self, *};
use bunker_core::sistemas::Sistema;
use bunkerd::apps::executor::{Comando, Executor, Futuro, Saida};
use bunkerd::maquinas::sistemas::{ErroSistema, Sistemas};
use std::collections::VecDeque;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// "sistema de teste" e o SHA-256 dele.
const ISO: &[u8] = b"sistema de teste";
const SOMA: &str = "b17c2ba346353c7fb50983e60e95c435ef3ac880b3d781cdbc16066136a1ac8c";
const GB: u64 = 1 << 30;

/// O que cada chamada ao `curl` faz.
enum Passo {
    Traz(&'static [u8]),
    /// Escreve um pedaço e a conexão cai.
    Cai(&'static [u8]),
    /// Escreve um pedaço e nunca termina.
    Trava(&'static [u8]),
}

#[derive(Default)]
struct Curl {
    passos: Mutex<VecDeque<Passo>>,
    pedidos: Mutex<Vec<Vec<String>>>,
}

impl Executor for Curl {
    fn executar(&self, c: Comando) -> Futuro<'_, std::io::Result<Saida>> {
        assert_eq!(c.programa, "curl");
        let destino = c.args[c.args.iter().position(|a| a == "--output").unwrap() + 1].clone();
        self.pedidos.lock().unwrap().push(c.args);
        let passo = self.passos.lock().unwrap().pop_front();
        Box::pin(async move {
            let escrever = |b: &[u8]| {
                std::fs::File::options()
                    .create(true)
                    .append(true)
                    .open(&destino)
                    .unwrap()
                    .write_all(b)
                    .unwrap()
            };
            let sucesso = match passo {
                Some(Passo::Traz(b)) => {
                    escrever(b);
                    true
                }
                Some(Passo::Cai(b)) => {
                    escrever(b);
                    false
                }
                Some(Passo::Trava(b)) => {
                    escrever(b);
                    std::future::pending().await
                }
                None => false,
            };
            Ok(Saida {
                sucesso,
                stdout: String::new(),
                stderr: "curl: (22) erro 404".into(),
            })
        })
    }
}

struct Bancada {
    curl: Arc<Curl>,
    sistemas: Sistemas,
    dados: tempfile::TempDir,
}

fn sistema(versao: &str) -> Sistema {
    Sistema {
        id: "teste".into(),
        nome: "Teste".into(),
        versao: versao.into(),
        tamanho: ISO.len() as u64,
        sha256: SOMA.into(),
        enderecos: vec!["https://a.exemplo/x".into(), "https://b.exemplo/x".into()],
        pronto: false,
        janelas: vec![],
    }
}

fn bancada(passos: Vec<Passo>) -> Bancada {
    let curl = Arc::new(Curl {
        passos: Mutex::new(passos.into()),
        ..Default::default()
    });
    let dados = tempfile::tempdir().unwrap();
    let sistemas = montar(&curl, dados.path(), vec![sistema("2.0")]);
    Bancada {
        curl,
        sistemas,
        dados,
    }
}

fn montar(curl: &Arc<Curl>, dados: &Path, lista: Vec<Sistema>) -> Sistemas {
    Sistemas::new(lista, dados, curl.clone()).com_disco_livre(|_| Ok(10 * GB))
}

impl Bancada {
    async fn situacao(&self) -> SituacaoDoSistema {
        self.sistemas.listar().await.remove(0).situacao
    }

    /// Espera o download acabar, bem ou mal.
    async fn fim(&self) -> SituacaoDoSistema {
        for _ in 0..500 {
            match self.situacao().await {
                Baixando { .. } | Conferindo => tokio::time::sleep(Duration::from_millis(10)).await,
                s => return s,
            }
        }
        panic!("o download não acabou");
    }

    fn arquivos(&self) -> Vec<String> {
        let mut nomes: Vec<String> = std::fs::read_dir(self.dados.path().join("sistemas/teste"))
            .into_iter()
            .flatten()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        nomes.sort();
        nomes
    }
}

#[tokio::test]
async fn baixa_confere_e_guarda() {
    let b = bancada(vec![Passo::Traz(ISO)]);
    assert_eq!(b.situacao().await, PorBaixar);
    b.sistemas.baixar("teste").await.unwrap();
    assert_eq!(b.fim().await, Pronto);
    assert_eq!(b.arquivos(), ["2.0.iso"]);
    assert_eq!(b.sistemas.listar().await[0].ocupado, ISO.len() as u64);
    let pedido = b.curl.pedidos.lock().unwrap()[0].join(" ");
    assert!(
        pedido.contains("--proto =https --proto-redir =https"),
        "{pedido}"
    );
    assert!(pedido.ends_with("--url https://a.exemplo/x"), "{pedido}");
    assert_eq!(
        b.sistemas.baixar("teste").await,
        Err(ErroSistema::JaBaixado)
    );
}

#[tokio::test]
async fn arquivo_adulterado_some_e_o_motivo_aparece() {
    let b = bancada(vec![Passo::Traz(b"sistema de testE"), Passo::Traz(ISO)]);
    b.sistemas.baixar("teste").await.unwrap();
    let Falhou { motivo } = b.fim().await else {
        panic!("aceitou um arquivo adulterado");
    };
    assert!(motivo.contains("não é igual ao oficial"), "{motivo}");
    assert!(b.arquivos().is_empty(), "{:?}", b.arquivos());
    // Do zero, dá para tentar de novo.
    b.sistemas.baixar("teste").await.unwrap();
    assert_eq!(b.fim().await, Pronto);
}

#[tokio::test]
async fn conexao_que_cai_continua_no_outro_endereco() {
    let b = bancada(vec![
        Passo::Cai(b"sistema"),
        Passo::Cai(b" de"),
        Passo::Traz(b" teste"),
    ]);
    b.sistemas.baixar("teste").await.unwrap();
    assert_eq!(b.fim().await, Pronto);
    let enderecos: Vec<String> = b
        .curl
        .pedidos
        .lock()
        .unwrap()
        .iter()
        .map(|p| p.last().unwrap().clone())
        .collect();
    assert_eq!(
        enderecos,
        [
            "https://a.exemplo/x",
            "https://b.exemplo/x",
            "https://a.exemplo/x"
        ]
    );
}

#[tokio::test]
async fn sem_conexao_guarda_o_pedaco_para_depois() {
    let b = bancada(vec![Passo::Cai(b"sistema")]);
    b.sistemas.baixar("teste").await.unwrap();
    let Falhou { motivo } = b.fim().await else {
        panic!("devia falhar");
    };
    assert!(motivo.contains("erro 404"), "{motivo}");
    assert_eq!(b.arquivos(), ["2.0.parcial"]);
    b.curl
        .passos
        .lock()
        .unwrap()
        .push_back(Passo::Traz(b" de teste"));
    b.sistemas.baixar("teste").await.unwrap();
    assert_eq!(b.fim().await, Pronto);
}

#[tokio::test]
async fn disco_cheio_avisa_antes_de_baixar() {
    let b = bancada(vec![]);
    let s =
        montar(&b.curl, b.dados.path(), vec![sistema("2.0")]).com_disco_livre(|_| Ok(2 * GB + 15));
    let erro = s.baixar("teste").await.unwrap_err();
    assert_eq!(erro, ErroSistema::SemEspaco { faltam: 1 });
    assert!(b.curl.pedidos.lock().unwrap().is_empty());
}

#[tokio::test]
async fn um_download_por_vez_e_apagar_no_meio_para_tudo() {
    let b = bancada(vec![Passo::Trava(b"sist")]);
    b.sistemas.baixar("teste").await.unwrap();
    while b.situacao().await != (Baixando { bytes: 4 }) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(b.sistemas.baixar("teste").await, Err(ErroSistema::Ocupado));
    b.sistemas.apagar("teste").await.unwrap();
    assert_eq!(b.situacao().await, PorBaixar);
    assert!(b.arquivos().is_empty());
}

#[tokio::test]
async fn versao_nova_tira_a_antiga_do_disco() {
    let b = bancada(vec![Passo::Traz(ISO), Passo::Traz(ISO)]);
    b.sistemas.baixar("teste").await.unwrap();
    b.fim().await;
    let sistemas = montar(&b.curl, b.dados.path(), vec![sistema("3.0")]);
    let antes = sistemas.listar().await.remove(0);
    assert_eq!((antes.situacao, antes.ocupado), (PorBaixar, 16));
    let b = Bancada { sistemas, ..b };
    b.sistemas.baixar("teste").await.unwrap();
    assert_eq!(b.fim().await, Pronto);
    assert_eq!(b.arquivos(), ["3.0.iso"]);
}

#[tokio::test]
async fn id_fora_da_lista_nao_toca_no_disco() {
    let b = bancada(vec![]);
    let vizinha = b.dados.path().join("apps");
    std::fs::create_dir(&vizinha).unwrap();
    for id in ["../apps", "", "..", "outro"] {
        assert_eq!(b.sistemas.baixar(id).await, Err(ErroSistema::ForaDaLista));
        assert_eq!(b.sistemas.apagar(id).await, Err(ErroSistema::ForaDaLista));
    }
    assert!(vizinha.is_dir());
}

/// Baixa o Debian do site oficial (800 MB), interrompe no meio e continua.
/// Roda no CI pelo workflow "Sistemas".
#[tokio::test]
#[ignore = "baixa 800 MB"]
async fn baixa_o_debian_de_verdade() {
    let mut lista =
        bunker_core::sistemas::ler(include_str!("../../../catalogo/sistemas.toml")).unwrap();
    lista.retain(|s| s.id == "debian");
    let dados = tempfile::tempdir().unwrap();
    let novo = || {
        Sistemas::new(
            lista.clone(),
            dados.path(),
            Arc::new(bunkerd::apps::executor::ExecutorReal),
        )
    };
    let parcial = dados
        .path()
        .join("sistemas/debian")
        .join(format!("{}.parcial", lista[0].versao));
    let bytes = || std::fs::metadata(&parcial).map_or(0, |m| m.len());

    // Em outro runtime, que é desligado no meio: como o bunkerd reiniciando.
    std::thread::scope(|t| {
        t.spawn(|| {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            let s = novo();
            runtime.block_on(s.baixar("debian")).unwrap();
            while bytes() < 20_000_000 {
                std::thread::sleep(Duration::from_millis(20));
            }
        });
    });
    tokio::time::sleep(Duration::from_secs(1)).await;
    let parou = bytes();
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(bytes(), parou, "o curl continuou depois de o Bunker sair");
    assert!(
        parou < lista[0].tamanho,
        "terminou antes de ser interrompido"
    );

    let s = novo();
    s.baixar("debian").await.unwrap();
    loop {
        match s.listar().await.remove(0).situacao {
            Baixando { bytes } => assert!(bytes >= parou, "recomeçou do zero"),
            Conferindo => {}
            Pronto => break,
            outra => panic!("{outra:?}"),
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}
