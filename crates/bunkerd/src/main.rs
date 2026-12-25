use bunker_core::catalogo::Catalogo;
use bunker_core::endereco::EnderecoLocal;
use bunker_core::sistemas::ARQUIVO_SISTEMAS;
use bunker_core::soquete::SOQUETE_PADRAO;
use bunkerd::maquinas::{Maquinas, sistemas::Sistemas, virtuais::Virtuais};
use bunkerd::web::{self, acesso};
use clap::{Parser, Subcommand};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

/// Daemon do Bunker.
#[derive(Parser)]
#[command(version, about)]
struct Opcoes {
    /// Socket da API local, usado pelo comando `bunker`.
    #[arg(long, env = "BUNKERD_SOQUETE", default_value = SOQUETE_PADRAO)]
    soquete: PathBuf,

    /// Grupo que também pode usar a API local. Sem ele, só o usuário do
    /// serviço e o root. Quem está no grupo controla todos os apps.
    #[arg(long, env = "BUNKERD_GRUPO")]
    grupo: Option<String>,

    /// Pasta do catálogo de apps.
    #[arg(long, env = "BUNKERD_CATALOGO", default_value = "catalogo")]
    catalogo: PathBuf,

    /// Pasta onde o Bunker guarda o estado e os dados dos apps.
    #[arg(long, env = "BUNKERD_DADOS", default_value = "/var/lib/bunker")]
    dados: PathBuf,

    /// Endereço da interface web. Também só loopback: o Tailscale a publica.
    #[arg(long, env = "BUNKERD_ENDERECO_WEB", default_value_t = EnderecoLocal::default())]
    endereco_web: EnderecoLocal,

    /// Pasta com a interface compilada (scripts/compilar-interface.sh).
    #[arg(long, env = "BUNKERD_INTERFACE", default_value = "interface/dist")]
    interface: PathBuf,

    #[command(subcommand)]
    comando: Option<Comando>,
}

#[derive(Subcommand)]
enum Comando {
    /// Define a senha da interface web e encerra as sessões abertas.
    Senha,
}

/// Pede a senha duas vezes sem mostrá-la. Vinda de outro programa (sem
/// terminal), lê uma linha da entrada.
fn definir_senha(dados: &std::path::Path) -> std::io::Result<()> {
    let senha = if std::io::stdin().is_terminal() {
        let senha = rpassword::prompt_password("Senha nova da interface: ")?;
        if senha != rpassword::prompt_password("Repita: ")? {
            return Err(std::io::Error::other("as duas senhas são diferentes"));
        }
        senha
    } else {
        let mut linha = String::new();
        std::io::stdin().read_line(&mut linha)?;
        linha.trim_end_matches(['\r', '\n']).to_string()
    };
    acesso::definir_senha(&acesso::arquivo_de_acesso(dados), &senha)
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let opcoes = Opcoes::parse();

    if let Some(Comando::Senha) = opcoes.comando {
        return match definir_senha(&opcoes.dados) {
            Ok(()) => {
                println!("Senha definida.");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("erro: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let (catalogo, recusados) = match Catalogo::carregar(&opcoes.catalogo) {
        Ok(resultado) => resultado,
        Err(erro) => {
            tracing::error!("{erro}");
            return ExitCode::FAILURE;
        }
    };
    for recusado in &recusados {
        tracing::warn!(
            "app em {} ficou fora do catálogo: {}",
            recusado.pasta.display(),
            recusado.motivos.join("; ")
        );
    }
    tracing::info!("catálogo com {} apps", catalogo.apps().count());

    // Lista ruim só tira os sistemas da tela; os apps seguem.
    let arquivo = opcoes.catalogo.join(ARQUIVO_SISTEMAS);
    let sistemas = std::fs::read_to_string(&arquivo)
        .map_err(|e| e.to_string())
        .and_then(|t| bunker_core::sistemas::ler(&t))
        .unwrap_or_else(|e| {
            tracing::error!("sem a lista de sistemas ({}): {e}", arquivo.display());
            Vec::new()
        });

    let acesso = Arc::new(acesso::Acesso::new(&opcoes.dados));
    let executor = Arc::new(bunkerd::apps::executor::ExecutorReal);
    let maquinas = Arc::new(Maquinas::new(executor.clone()));
    let sistemas = Arc::new(Sistemas::new(sistemas, &opcoes.dados, executor.clone()));
    let estado = bunkerd::Estado {
        virtuais: Arc::new(Virtuais::new(
            maquinas.clone(),
            sistemas.clone(),
            &opcoes.dados,
        )),
        maquinas,
        sistemas,
        gerenciador: Arc::new(bunkerd::apps::Gerenciador::new(
            Arc::new(catalogo),
            opcoes.dados.clone(),
            executor,
        )),
    };
    let resultado = async {
        let listener =
            bunkerd::soquete::abrir(&opcoes.soquete, opcoes.grupo.as_deref()).map_err(|e| {
                std::io::Error::new(e.kind(), format!("{}: {e}", opcoes.soquete.display()))
            })?;
        tracing::info!(
            "bunkerd {} atendendo em {}",
            bunkerd::VERSAO,
            opcoes.soquete.display()
        );
        // Sem os arquivos da interface, o resto do Bunker funciona igual.
        let arquivos = match web::Arquivos::carregar(&opcoes.interface) {
            Ok(a) => a,
            Err(e) => {
                tracing::warn!(
                    "interface web desligada ({}): {e}",
                    opcoes.interface.display()
                );
                return bunkerd::servir(listener, estado).await;
            }
        };
        let porta_web = bunkerd::escutar(opcoes.endereco_web).await?;
        tracing::info!("interface web em http://{}", porta_web.local_addr()?);
        let rotas = web::rotas_web(estado.clone(), acesso, arquivos, &opcoes.dados);
        tokio::try_join!(bunkerd::servir(listener, estado), async {
            axum::serve(porta_web, rotas).await
        })
        .map(|_| ())
    }
    .await;
    match resultado {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            tracing::error!("{erro}");
            ExitCode::FAILURE
        }
    }
}
