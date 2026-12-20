//! A CLI conversando com um bunkerd de verdade, por TCP, em loopback.

use bunker::Cliente;
use bunker_core::catalogo::Catalogo;
use bunker_core::endereco::EnderecoLocal;
use std::sync::Arc;

/// Sobe um bunkerd real numa porta livre, com o catálogo do repositório.
async fn bunkerd_de_teste() -> EnderecoLocal {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalogo");
    let (catalogo, _) = Catalogo::carregar(&raiz).unwrap();
    // Executor falso: o teste não precisa de Docker.
    let executor = Arc::new(bunkerd::apps::executor::ExecutorFalso::default());
    let dados = tempfile::tempdir().unwrap().keep();
    let estado = bunkerd::Estado {
        gerenciador: Arc::new(bunkerd::apps::Gerenciador::new(
            Arc::new(catalogo),
            dados,
            executor,
        )),
    };
    // Porta 0: o sistema escolhe uma livre, para os testes não brigarem.
    let listener = bunkerd::escutar(EnderecoLocal::na_porta(0)).await.unwrap();
    let endereco = EnderecoLocal::novo(listener.local_addr().unwrap()).unwrap();
    tokio::spawn(bunkerd::servir(listener, estado));
    endereco
}

#[tokio::test]
async fn cliente_le_a_versao_de_um_bunkerd_real() {
    let endereco = bunkerd_de_teste().await;
    let versao = Cliente::new(endereco).versao().await.unwrap();
    assert_eq!(versao.bunkerd, bunkerd::VERSAO);
}

#[tokio::test]
async fn sem_bunkerd_o_erro_explica_o_que_fazer() {
    // Abre e fecha uma porta para ter certeza de que nada escuta nela.
    let porta = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let erro = Cliente::new(EnderecoLocal::na_porta(porta))
        .versao()
        .await
        .unwrap_err();
    assert!(erro.to_string().contains("Ele está rodando?"), "{erro}");
}

#[tokio::test]
async fn catalogo_formatado_mostra_o_aviso_de_permissao() {
    let endereco = bunkerd_de_teste().await;
    let apps = Cliente::new(endereco).catalogo().await.unwrap();
    let texto = bunker::formatar_catalogo(&apps);
    assert!(texto.contains("Escuta (escuta) 0.1.0"), "{texto}");
    assert!(texto.contains("Vaultwarden (vaultwarden)"), "{texto}");
    let ha = texto.split("Home Assistant").nth(1).unwrap();
    assert!(
        ha.lines()
            .take(3)
            .any(|l| l.contains("⚠ permissão especial")),
        "{texto}"
    );
}

#[tokio::test]
async fn instalar_e_remover_pela_cli_mostram_o_motivo_do_daemon() {
    let cliente = Cliente::new(bunkerd_de_teste().await);
    assert_eq!(cliente.instalados().await.unwrap(), vec![]);
    let app = cliente.instalar("vaultwarden").await.unwrap();
    assert_eq!(app.versao, "1.37.5");
    let erro = cliente.instalar("vaultwarden").await.unwrap_err();
    assert_eq!(erro.to_string(), "o app \"vaultwarden\" já está instalado");
    let erro = cliente.instalar("../../etc").await.unwrap_err();
    assert_eq!(erro.to_string(), "o app \"../../etc\" não está no catálogo");
    cliente.remover("vaultwarden", false).await.unwrap();
    assert_eq!(cliente.instalados().await.unwrap(), vec![]);
}

#[tokio::test]
async fn seguir_logs_pela_cli_recebe_as_linhas_ao_vivo() {
    // bunkerd real (por TCP) com leitor de Docker falso.
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalogo");
    let (catalogo, _) = Catalogo::carregar(&raiz).unwrap();
    let docker = Arc::new(bunkerd::apps::docker::LeitorFalso::default());
    let estado = bunkerd::Estado {
        gerenciador: Arc::new(
            bunkerd::apps::Gerenciador::new(
                Arc::new(catalogo),
                tempfile::tempdir().unwrap().keep(),
                Arc::new(bunkerd::apps::executor::ExecutorFalso::default()),
            )
            .sem_espera_do_tailscale()
            .com_leitor(docker.clone()),
        ),
    };
    let listener = bunkerd::escutar(EnderecoLocal::na_porta(0)).await.unwrap();
    let endereco = EnderecoLocal::novo(listener.local_addr().unwrap()).unwrap();
    tokio::spawn(bunkerd::servir(listener, estado));
    let cliente = Cliente::new(endereco);
    cliente.instalar("vaultwarden").await.unwrap();
    docker.definir(
        "bunker-vaultwarden",
        vec![bunkerd::apps::docker::InfoConteiner {
            nome: "e-1".into(),
            situacao: bunkerd::apps::docker::SituacaoDoConteiner::Rodando,
        }],
    );
    docker.definir_log("e-1", &["antes"]);

    let recebido = Arc::new(std::sync::Mutex::new(String::new()));
    let r = recebido.clone();
    let tarefa = tokio::spawn(async move {
        cliente
            .seguir_logs("vaultwarden", 10, |t| r.lock().unwrap().push_str(t))
            .await
    });
    // Espera o acompanhamento abrir e manda uma linha nova.
    while docker
        .fluxos_abertos
        .load(std::sync::atomic::Ordering::SeqCst)
        == 0
    {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    docker.escrever("e-1", "depois");
    let limite = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !recebido.lock().unwrap().contains("depois") {
        assert!(
            std::time::Instant::now() < limite,
            "a linha nova não chegou"
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(*recebido.lock().unwrap(), "antes\ndepois\n");
    tarefa.abort();
}

#[tokio::test]
async fn cli_confirma_permissao_e_apaga_dados_quando_pedido() {
    let cliente = Cliente::new(bunkerd_de_teste().await);
    let erro = cliente.instalar("home-assistant").await.unwrap_err();
    assert!(
        erro.to_string()
            .ends_with("bunker apps instalar home-assistant --permitir rede-do-host"),
        "{erro}"
    );
    let app = cliente
        .instalar_permitindo("home-assistant", &["rede-do-host".into()])
        .await
        .unwrap();
    assert_eq!(app.id, "home-assistant");
    cliente.remover("home-assistant", true).await.unwrap();
    // Os dados já foram apagados e o app não está instalado: nada a fazer.
    let erro = cliente.remover("home-assistant", true).await.unwrap_err();
    assert_eq!(
        erro.to_string(),
        "o app \"home-assistant\" não está instalado"
    );
}
