//! Endereço HTTPS com o Tailscale de verdade. Desligado por padrão; roda
//! na VM de testes (que tem a tag tag:bunker e o Service svc:whoami
//! definido e aprovado) com:
//!
//! ```sh
//! cargo test -p bunkerd --test tailscale_real -- --ignored --nocapture
//! ```

use bunker_core::catalogo::Catalogo;
use bunkerd::apps::Gerenciador;
use bunkerd::apps::executor::{Comando, Executor, ExecutorReal};
use std::path::Path;
use std::sync::Arc;

async fn rodar(programa: &str, args: &[&str]) -> String {
    let s = ExecutorReal
        .executar(Comando {
            programa: programa.into(),
            args: args.iter().map(|a| a.to_string()).collect(),
        })
        .await
        .unwrap();
    format!("{}{}", s.stdout, s.stderr)
}

#[tokio::test]
#[ignore = "precisa de Docker e Tailscale; roda na VM de testes"]
async fn publica_e_retira_o_endereco_https_do_app() {
    let dados = tempfile::tempdir().unwrap();
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/catalogo-teste");
    let (catalogo, _) = Catalogo::carregar(&raiz).unwrap();
    let g = Gerenciador::new(Arc::new(catalogo), dados.path(), Arc::new(ExecutorReal));

    let app = g.instalar("whoami").await.unwrap();
    println!("endereço: {:?}\naviso: {:?}", app.endereco, app.aviso);
    // Fatos para o desenho do "aguardando Tailscale" (T04).
    println!(
        "serve status:\n{}",
        rodar("tailscale", &["serve", "status", "--json"]).await
    );
    // Espera o anúncio chegar ao servidor de controle e mostra o que ele
    // devolve sobre os Services desta máquina (aprovação e IP).
    tokio::time::sleep(std::time::Duration::from_secs(10)).await;
    let status = rodar("tailscale", &["status", "--json"]).await;
    let json: serde_json::Value = serde_json::from_str(&status).unwrap_or_default();
    println!("service-host: {}", json["Self"]["CapMap"]["service-host"]);
    println!(
        "resolve: {}",
        rodar("getent", &["hosts", "whoami.tail73b6ba.ts.net"]).await
    );
    let https = rodar(
        "curl",
        &[
            "-sS",
            "-m",
            "20",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            &format!("{}/", app.endereco.clone().unwrap_or_default()),
        ],
    )
    .await;
    println!("curl https: {https}");

    let endereco = app.endereco.expect("o app deveria ganhar um endereço");
    assert!(endereco.starts_with("https://whoami."), "{endereco}");
    let serve = rodar("tailscale", &["serve", "status", "--json"]).await;
    assert!(serve.contains("svc:whoami"), "{serve}");

    g.remover("whoami").await.unwrap();
    let serve = rodar("tailscale", &["serve", "status", "--json"]).await;
    println!("serve status depois de remover:\n{serve}");
    assert!(!serve.contains("svc:whoami"), "{serve}");
}
