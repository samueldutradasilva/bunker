use bunker_core::catalogo::Catalogo;
use bunker_core::endereco::EnderecoLocal;
use clap::Parser;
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
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let opcoes = Opcoes::parse();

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
        bunkerd::servir(listener, estado).await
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
