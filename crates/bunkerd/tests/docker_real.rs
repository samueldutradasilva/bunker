//! Testes com Docker de verdade. Ficam desligados por padrão e rodam na
//! VM de testes (runner do GitHub) com:
//!
//! ```sh
//! cargo test -p bunkerd --test docker_real -- --ignored --test-threads=1
//! ```

use bunker_core::catalogo::Catalogo;
use bunkerd::apps::Gerenciador;
use bunkerd::apps::executor::{Comando, Executor, ExecutorReal};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn gerenciador(dados: &Path) -> Gerenciador {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/catalogo-teste");
    let (catalogo, recusados) = Catalogo::carregar(&raiz).unwrap();
    assert!(recusados.is_empty(), "{recusados:?}");
    Gerenciador::new(Arc::new(catalogo), dados, Arc::new(ExecutorReal))
}

async fn conteineres_do_projeto(projeto: &str) -> Vec<String> {
    let saida = ExecutorReal
        .executar(Comando {
            programa: "docker".into(),
            args: vec![
                "ps".into(),
                "--all".into(),
                "--filter".into(),
                format!("label=com.docker.compose.project={projeto}"),
                "--format".into(),
                "{{.Names}}".into(),
            ],
        })
        .await
        .unwrap();
    assert!(saida.sucesso, "{}", saida.stderr);
    saida.stdout.lines().map(String::from).collect()
}

/// GET simples, sem biblioteca: tenta por até 30 s enquanto o contêiner sobe.
fn http_get(porta: u16) -> String {
    let limite = Instant::now() + Duration::from_secs(30);
    loop {
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", porta)) {
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let _ = s.write_all(b"GET / HTTP/1.0\r\nHost: localhost\r\n\r\n");
            let mut corpo = String::new();
            if s.read_to_string(&mut corpo).is_ok() && !corpo.is_empty() {
                return corpo;
            }
        }
        assert!(
            Instant::now() < limite,
            "porta {porta} não respondeu em 30 s"
        );
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[tokio::test]
#[ignore = "precisa de Docker; roda na VM de testes"]
async fn instala_responde_e_remove_com_docker_de_verdade() {
    let dados = tempfile::tempdir().unwrap();
    let g = gerenciador(dados.path());

    g.instalar("whoami").await.unwrap();
    assert_eq!(conteineres_do_projeto("bunker-whoami").await.len(), 1);
    assert!(http_get(18999).contains("Hostname:"));
    assert!(dados.path().join("apps/whoami/dados").is_dir());

    g.remover("whoami").await.unwrap();
    assert!(conteineres_do_projeto("bunker-whoami").await.is_empty());
    // A porta só escuta em 127.0.0.1, conferido pelo validador; aqui
    // conferimos que nada ficou de pé depois de remover.
    assert!(TcpStream::connect(("127.0.0.1", 18999)).is_err());
}

#[tokio::test]
#[ignore = "precisa de Docker; roda na VM de testes"]
async fn imagem_inexistente_falha_e_nao_deixa_rastro() {
    let dados = tempfile::tempdir().unwrap();
    let raiz_catalogo = tempfile::tempdir().unwrap();
    let pasta = raiz_catalogo.path().join("quebrado");
    std::fs::create_dir(&pasta).unwrap();
    std::fs::write(
        pasta.join("bunker.toml"),
        "id = \"quebrado\"\nnome = \"q\"\ndescricao = \"q\"\nversao = \"0\"\nporta_web = 18998\n",
    )
    .unwrap();
    std::fs::write(
        pasta.join("docker-compose.yml"),
        "services:\n  web:\n    image: bunker-teste/imagem-que-nao-existe:0\n    ports:\n      - \"127.0.0.1:18998:80\"\n",
    )
    .unwrap();
    let (catalogo, _) = Catalogo::carregar(raiz_catalogo.path()).unwrap();
    let g = Gerenciador::new(Arc::new(catalogo), dados.path(), Arc::new(ExecutorReal));

    let erro = g.instalar("quebrado").await.unwrap_err().to_string();
    assert!(erro.contains("baixar as imagens"), "{erro}");
    assert!(conteineres_do_projeto("bunker-quebrado").await.is_empty());
    assert!(!dados.path().join("apps/quebrado").exists());
    assert!(g.instalados().await.unwrap().apps.is_empty());
}

/// Espera até `limite` o estado do app chegar a `esperado`.
async fn esperar_estado(
    g: &Gerenciador,
    id: &str,
    esperado: &str,
) -> bunkerd::apps::gerenciador::Situacao {
    let limite = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let estado = g.instalados().await.unwrap();
        let app = estado.apps.get(id).unwrap().clone();
        let s = g.situacao(id, &app).await;
        if s.estado == esperado || std::time::Instant::now() > limite {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

#[tokio::test]
#[ignore = "precisa de Docker; roda na VM de testes"]
async fn estado_parar_e_iniciar_com_docker_de_verdade() {
    let dados = tempfile::tempdir().unwrap();
    let g = gerenciador(dados.path());
    g.instalar("whoami").await.unwrap();

    assert_eq!(
        esperar_estado(&g, "whoami", "rodando").await.estado,
        "rodando"
    );
    g.parar("whoami").await.unwrap();
    let s = esperar_estado(&g, "whoami", "parado").await;
    assert_eq!(s.estado, "parado", "{s:?}");
    g.iniciar("whoami").await.unwrap();
    assert_eq!(
        esperar_estado(&g, "whoami", "rodando").await.estado,
        "rodando"
    );
    g.reiniciar("whoami").await.unwrap();
    assert_eq!(
        esperar_estado(&g, "whoami", "rodando").await.estado,
        "rodando"
    );

    g.remover("whoami").await.unwrap();
}

#[tokio::test]
#[ignore = "precisa de Docker; roda na VM de testes"]
async fn app_que_cai_aparece_com_problema_e_o_log() {
    let dados = tempfile::tempdir().unwrap();
    let g = gerenciador(dados.path());
    g.instalar("quebra").await.unwrap();

    let s = esperar_estado(&g, "quebra", "com-problema").await;
    println!("{s:?}");
    g.remover("quebra").await.unwrap();
    assert_eq!(s.estado, "com-problema", "{s:?}");
    let motivo = s.motivo.unwrap_or_default();
    assert!(
        motivo.contains("arquivo de configuração ausente"),
        "{motivo}"
    );
}

#[tokio::test]
#[ignore = "precisa de Docker; roda na VM de testes"]
async fn logs_e_acompanhamento_com_docker_de_verdade() {
    use futures_util::StreamExt;
    let dados = tempfile::tempdir().unwrap();
    let g = gerenciador(dados.path());
    g.instalar("quebra").await.unwrap();
    // Espera o contêiner cair ao menos uma vez e escrever no log.
    esperar_estado(&g, "quebra", "com-problema").await;

    let linhas = g.logs("quebra", 5).await.unwrap();
    println!("últimas linhas: {linhas:?}");
    assert!(
        linhas
            .iter()
            .any(|l| l.contains("arquivo de configuração ausente")),
        "{linhas:?}"
    );

    let mut fluxo = g.acompanhar_logs("quebra", 1).await.unwrap();
    let primeira = tokio::time::timeout(Duration::from_secs(15), fluxo.next())
        .await
        .expect("o acompanhamento não mandou nada em 15 s");
    println!("ao vivo: {primeira:?}");
    assert!(primeira.is_some());
    drop(fluxo);

    g.remover("quebra").await.unwrap();
}

/// Catálogo temporário com o whoami numa versão e imagem escolhidas, para
/// simular o catálogo mudando entre uma instalação e uma atualização.
fn catalogo_whoami(versao: &str, imagem: &str) -> (tempfile::TempDir, Catalogo) {
    let origem = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/catalogo-teste/whoami");
    let pasta = tempfile::tempdir().unwrap();
    let destino = pasta.path().join("whoami");
    std::fs::create_dir(&destino).unwrap();
    let metadados = std::fs::read_to_string(origem.join("bunker.toml"))
        .unwrap()
        .replace("versao = \"1.12.0\"", &format!("versao = \"{versao}\""));
    let compose = std::fs::read_to_string(origem.join("docker-compose.yml"))
        .unwrap()
        .replace("traefik/whoami:v1.12.0", imagem);
    std::fs::write(destino.join("bunker.toml"), metadados).unwrap();
    std::fs::write(destino.join("docker-compose.yml"), compose).unwrap();
    let (catalogo, recusados) = Catalogo::carregar(pasta.path()).unwrap();
    assert!(recusados.is_empty(), "{recusados:?}");
    (pasta, catalogo)
}

async fn imagem_rodando(projeto: &str) -> String {
    let nome = conteineres_do_projeto(projeto).await.remove(0);
    let saida = ExecutorReal
        .executar(Comando {
            programa: "docker".into(),
            args: vec![
                "inspect".into(),
                "--format".into(),
                "{{.Config.Image}}".into(),
                nome,
            ],
        })
        .await
        .unwrap();
    assert!(saida.sucesso, "{}", saida.stderr);
    saida.stdout.trim().to_string()
}

#[tokio::test]
#[ignore = "precisa de Docker; roda na VM de testes"]
async fn atualiza_e_volta_quando_a_versao_nova_falha() {
    let dados = tempfile::tempdir().unwrap();
    let com = |catalogo: Catalogo| {
        Gerenciador::new(Arc::new(catalogo), dados.path(), Arc::new(ExecutorReal))
            .sem_espera_do_tailscale()
    };

    let (_a, antigo) = catalogo_whoami("1.11.0", "traefik/whoami:v1.11.0");
    com(antigo).instalar("whoami").await.unwrap();
    assert_eq!(
        imagem_rodando("bunker-whoami").await,
        "traefik/whoami:v1.11.0"
    );
    std::fs::write(dados.path().join("apps/whoami/dados/guardado.txt"), "oi").unwrap();

    // Versão nova boa: troca a imagem e mantém os dados.
    let (_b, novo) = catalogo_whoami("1.12.0", "traefik/whoami:v1.12.0");
    let app = com(novo).atualizar("whoami", &[]).await.unwrap();
    assert_eq!(app.versao, "1.12.0");
    assert_eq!(
        imagem_rodando("bunker-whoami").await,
        "traefik/whoami:v1.12.0"
    );
    assert!(http_get(18999).contains("Hostname:"));
    assert!(
        dados
            .path()
            .join("apps/whoami/dados/guardado.txt")
            .is_file()
    );

    // Versão nova quebrada (imagem inexistente): volta e segue respondendo.
    let (_c, quebrado) = catalogo_whoami("9.9.9", "traefik/whoami:v0.0.0-nao-existe");
    let g = com(quebrado);
    let erro = g.atualizar("whoami", &[]).await.unwrap_err().to_string();
    assert!(erro.contains("continua na versão 1.12.0"), "{erro}");
    assert_eq!(
        imagem_rodando("bunker-whoami").await,
        "traefik/whoami:v1.12.0"
    );
    assert!(http_get(18999).contains("Hostname:"));

    g.remover("whoami").await.unwrap();
    assert!(conteineres_do_projeto("bunker-whoami").await.is_empty());
}

#[tokio::test]
#[ignore = "precisa de Docker; roda na VM de testes"]
async fn segredo_chega_ao_conteiner_de_verdade() {
    let dados = tempfile::tempdir().unwrap();
    let g = gerenciador(dados.path());
    g.instalar("segredo").await.unwrap();
    let esperado = g.segredos("segredo").await.unwrap()["CHAVE_DE_TESTE"].clone();
    let nome = conteineres_do_projeto("bunker-segredo").await.remove(0);
    let saida = ExecutorReal
        .executar(Comando {
            programa: "docker".into(),
            args: vec![
                "exec".into(),
                nome,
                "printenv".into(),
                "CHAVE_DE_TESTE".into(),
            ],
        })
        .await
        .unwrap();
    assert!(saida.sucesso, "{}", saida.stderr);
    assert_eq!(saida.stdout.trim(), esperado);
    g.remover_e_apagar_dados("segredo").await.unwrap();
    assert!(conteineres_do_projeto("bunker-segredo").await.is_empty());
    assert!(!dados.path().join("segredos/segredo.json").exists());
}
