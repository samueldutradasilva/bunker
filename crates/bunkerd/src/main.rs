use bunker_core::endereco::EnderecoLocal;
use clap::Parser;

/// Daemon do Bunker.
#[derive(Parser)]
#[command(version, about)]
struct Opcoes {
    /// Endereço da API local. Só aceita loopback (127.0.0.1 ou ::1).
    #[arg(long, env = "BUNKERD_ENDERECO", default_value_t = EnderecoLocal::default())]
    endereco: EnderecoLocal,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let opcoes = Opcoes::parse();
    let listener = bunkerd::escutar(opcoes.endereco).await?;
    tracing::info!(
        "bunkerd {} escutando em http://{}",
        bunkerd::VERSAO,
        listener.local_addr()?
    );
    bunkerd::servir(listener).await
}
