use bunker_core::catalogo::Catalogo;
use bunker_core::endereco::EnderecoLocal;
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
    /// Endereço da API local. Só aceita loopback (127.0.0.1 ou ::1).
    #[arg(long, env = "BUNKERD_ENDERECO", default_value_t = EnderecoLocal::default())]
    endereco: EnderecoLocal,

    /// Pasta do catálogo de apps.
    #[arg(long, env = "BUNKERD_CATALOGO", default_value = "catalogo")]
    catalogo: PathBuf,

    /// Pasta onde o Bunker guarda o estado e os dados dos apps.
    #[arg(long, env = "BUNKERD_DADOS", default_value = "/var/lib/bunker")]
    dados: PathBuf,

    /// Endereço da interface web. Também só loopback: o Tailscale a publica.
    #[arg(long, env = "BUNKERD_ENDERECO_WEB", default_value_t = EnderecoLocal::na_porta(PORTA_WEB))]
    endereco_web: EnderecoLocal,

    /// Pasta com a interface compilada (scripts/compilar-interface.sh).
    #[arg(long, env = "BUNKERD_INTERFACE", default_value = "interface/dist")]
    interface: PathBuf,

    #[command(subcommand)]
    comando: Option<Comando>,
}

const PORTA_WEB: u16 = 7172;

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

    let acesso = Arc::new(acesso::Acesso::new(&opcoes.dados));
    let estado = bunkerd::Estado {
        gerenciador: Arc::new(bunkerd::apps::Gerenciador::new(
            Arc::new(catalogo),
            opcoes.dados,
            Arc::new(bunkerd::apps::executor::ExecutorReal),
        )),
    };
    let resultado = async {
        let listener = bunkerd::escutar(opcoes.endereco).await?;
        tracing::info!(
            "bunkerd {} escutando em http://{}",
            bunkerd::VERSAO,
            listener.local_addr()?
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
        let rotas = web::rotas_web(estado.clone(), acesso, arquivos);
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
