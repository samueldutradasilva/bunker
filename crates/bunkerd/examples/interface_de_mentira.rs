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
use bunkerd::apps::executor::{Comando, Executor, ExecutorFalso, Futuro, Saida};
use bunkerd::maquinas::sistemas::Sistemas;
use bunkerd::web::{self, acesso};
use std::path::Path;
use std::sync::Arc;

/// O catálogo de verdade, menos o dono das pastas do Escuta: trocar o dono
/// pede um poder que quem testa não tem.
fn catalogo_sem_dono(raiz: &Path, dados: &Path) -> std::path::PathBuf {
    let copia = dados.join("catalogo-de-mentira");
    for app in ["escuta", "home-assistant", "vaultwarden"] {
        std::fs::create_dir_all(copia.join(app)).unwrap();
        for arquivo in ["bunker.toml", "docker-compose.yml"] {
            let texto = std::fs::read_to_string(raiz.join("catalogo").join(app).join(arquivo));
            let texto: Vec<String> = texto
                .unwrap()
                .lines()
                .filter(|l| !l.starts_with("dono_dos_dados"))
                .map(String::from)
                .collect();
            std::fs::write(copia.join(app).join(arquivo), texto.join("\n")).unwrap();
        }
    }
    copia
}

/// Um `curl` que só faz o arquivo crescer, com zeros. A primeira vez de cada
/// sistema cai no meio.
#[derive(Default)]
struct CurlDeMentira(std::sync::Mutex<Vec<String>>);

const TAMANHO_DO_SISTEMA: u64 = 64 << 20;

impl Executor for CurlDeMentira {
    fn executar(&self, c: Comando) -> Futuro<'_, std::io::Result<Saida>> {
        let destino = c.args[c.args.iter().position(|a| a == "--output").unwrap() + 1].clone();
        let mut vistos = self.0.lock().unwrap();
        let primeira = !vistos.contains(&destino);
        vistos.push(destino.clone());
        let tentativas = vistos.iter().filter(|d| **d == destino).count();
        Box::pin(async move {
            let cai = destino.contains("debian") && tentativas <= 2;
            let arquivo = std::fs::File::options()
                .create(true)
                .append(true)
                .open(destino)?;
            let ate = if cai { 3 } else { 10 };
            for parte in 1..=ate {
                if !cai || primeira {
                    let novo = TAMANHO_DO_SISTEMA * parte / 10;
                    arquivo.set_len(novo.max(arquivo.metadata()?.len()))?;
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
            }
            Ok(Saida {
                sucesso: !cai,
                stdout: String::new(),
                stderr: "curl: (6) Could not resolve host: <b>exemplo</b>".into(),
            })
        })
    }
}

fn sistemas_de_mentira(dados: &Path) -> Sistemas {
    let zeros = vec![0; TAMANHO_DO_SISTEMA as usize];
    let soma: String = <sha2::Sha256 as sha2::Digest>::digest(&zeros)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut lista =
        bunker_core::sistemas::ler(include_str!("../../../catalogo/sistemas.toml")).unwrap();
    for s in &mut lista {
        s.tamanho = TAMANHO_DO_SISTEMA;
        s.sha256 = soma.clone();
        s.enderecos.truncate(1);
    }
    Sistemas::new(lista, dados, Arc::new(CurlDeMentira::default()))
}

#[tokio::main]
async fn main() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dados = tempfile::tempdir().unwrap();
    let (catalogo, _) = Catalogo::carregar(&catalogo_sem_dono(&raiz, dados.path())).unwrap();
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
    // O Home Assistant fica como instalado antes de o Bunker guardar as
    // permissões, e há versão nova: a tela tem de perguntar.
    let arquivo = dados.path().join("estado.json");
    let mut estado: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&arquivo).unwrap()).unwrap();
    let ha = estado["apps"]["home-assistant"].as_object_mut().unwrap();
    ha.insert("versao".into(), "2026.1.0".into());
    ha.remove("permissoes");
    std::fs::write(&arquivo, estado.to_string()).unwrap();
    // A primeira imagem a baixar falha, para ver o aviso; as outras vão, devagar.
    executor.falhar_uma_vez(" pull");
    let porteira = executor.segurar();
    tokio::spawn(async move {
        loop {
            if porteira.available_permits() == 0 {
                porteira.add_permits(1);
            }
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        }
    });
    // O log do Vaultwarden cresce sozinho.
    let quem_escreve = docker.clone();
    tokio::spawn(async move {
        let mut linhas: Vec<String> = (0..60).map(|n| format!("linha {n}")).collect();
        loop {
            linhas.push(format!("linha {}", linhas.len()));
            let texto: Vec<&str> = linhas.iter().map(String::as_str).collect();
            quem_escreve.definir_log("bunker-vaultwarden-1", &texto);
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    });
    let definir = move |id: &str, situacao: SituacaoDoConteiner| {
        let nome = format!("bunker-{id}-1");
        if id != "vaultwarden" {
            docker.definir_log(&nome, &["<b>texto do app</b>", "erro: sem espaço em disco"]);
        }
        docker.definir(
            &format!("bunker-{id}"),
            vec![InfoConteiner { nome, situacao }],
        );
    };
    definir("vaultwarden", Rodando);
    definir("home-assistant", Reiniciando);
    // Na primeira conferência falta a rede das máquinas; depois, nada.
    let executor_das_maquinas = Arc::new(ExecutorFalso::default());
    let quem_responde = executor_das_maquinas.clone();
    tokio::spawn(async move {
        while !quem_responde
            .historico()
            .iter()
            .any(|l| l.contains("net-dumpxml"))
        {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        quem_responde.responder("net-list", "bunker\n");
        quem_responde.responder("net-dumpxml", "<bridge name='bunker0' stp='on'/>");
    });
    let maquinas =
        bunkerd::maquinas::Maquinas::new(executor_das_maquinas.clone()).com_sinais_em(dados.path());
    for sinal in ["selo", "kvm"] {
        std::fs::write(dados.path().join(sinal), "").unwrap();
    }
    // O Docker de mentira obedece aos comandos que o Bunker roda.
    tokio::spawn(async move {
        let mut lidos = executor.historico().len();
        loop {
            for comando in executor.historico().iter().skip(lidos) {
                lidos += 1;
                for id in ["vaultwarden", "home-assistant", "escuta"] {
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
            maquinas: Arc::new(maquinas),
            sistemas: Arc::new(sistemas_de_mentira(dados.path())),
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
