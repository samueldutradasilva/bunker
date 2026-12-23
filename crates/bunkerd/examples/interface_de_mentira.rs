//! A interface de verdade com um Docker de mentira, para mexer na tela sem
//! instalar nada. É também o servidor do teste no navegador.
//!
//!   scripts/compilar-interface.sh
//!   cargo run -p bunkerd --example interface_de_mentira
//!
//! Abra http://localhost:7172 e entre com "senha sintética de teste".

use bunker_core::catalogo::Catalogo;
use bunker_core::endereco::EnderecoLocal;
use bunkerd::apps::Gerenciador;
use bunkerd::apps::docker::{
    InfoConteiner, LeitorFalso,
    SituacaoDoConteiner::{self, *},
};
use bunkerd::apps::executor::ExecutorFalso;
use bunkerd::web::{self, acesso};
use std::path::Path;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dados = tempfile::tempdir().unwrap();
    let (catalogo, _) = Catalogo::carregar(&raiz.join("catalogo")).unwrap();
    let docker = Arc::new(LeitorFalso::default());
    let executor = Arc::new(ExecutorFalso::default());
    let publicados =
        r#"{"svc:vaultwarden": ["100.64.0.1"]}, {"svc:home-assistant": ["100.64.0.2"]}"#;
    executor.responder(
        "tailscale status --json",
        &format!(
            r#"{{"BackendState": "Running", "MagicDNSSuffix": "exemplo.ts.net", "CurrentTailnet": {{"MagicDNSSuffix": "exemplo.ts.net"}},
               "Self": {{"Tags": ["tag:bunker"], "CapMap": {{"service-host": [{publicados}]}}}}}}"#
        ),
    );
    let gerenciador = Gerenciador::new(Arc::new(catalogo), dados.path(), executor.clone())
        .sem_espera_do_tailscale()
        .com_leitor(docker.clone());
    gerenciador.instalar("vaultwarden").await.unwrap();
    let rede = bunker_core::manifesto::Permissao::pelo_nome("rede-do-host").unwrap();
    gerenciador
        .instalar_permitindo("home-assistant", &[rede])
        .await
        .unwrap();
    let definir = move |id: &str, situacao: SituacaoDoConteiner| {
        let nome = format!("bunker-{id}-1");
        docker.definir_log(&nome, &["<b>texto do app</b>", "erro: sem espaço em disco"]);
        docker.definir(
            &format!("bunker-{id}"),
            vec![InfoConteiner { nome, situacao }],
        );
    };
    definir("vaultwarden", Rodando);
    definir("home-assistant", Reiniciando);
    // O Docker de mentira obedece aos comandos que o Bunker roda.
    tokio::spawn(async move {
        let mut lidos = executor.historico().len();
        loop {
            for comando in executor.historico().iter().skip(lidos) {
                lidos += 1;
                for id in ["vaultwarden", "home-assistant"] {
                    if comando.starts_with("docker ") && comando.contains(id) {
                        let parou = comando.ends_with(" stop");
                        definir(id, if parou { Parado { codigo: 0 } } else { Rodando });
                    }
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    });

    let porta = std::env::args().nth(1).map_or(7172, |p| p.parse().unwrap());
    acesso::definir_senha(
        &acesso::arquivo_de_acesso(dados.path()),
        "senha sintética de teste",
    )
    .unwrap();
    let rotas = web::rotas_web(
        bunkerd::Estado {
            gerenciador: Arc::new(gerenciador),
        },
        Arc::new(acesso::Acesso::new(dados.path())),
        web::Arquivos::carregar(&raiz.join("interface/dist"))
            .expect("rode antes: scripts/compilar-interface.sh"),
        dados.path(),
    );
    let ouvinte = bunkerd::escutar(EnderecoLocal::na_porta(porta))
        .await
        .unwrap();
    println!("http://localhost:{porta}");
    axum::serve(ouvinte, rotas).await.unwrap();
}
