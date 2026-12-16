use bunker::{Cliente, VERSAO};
use bunker_core::endereco::EnderecoLocal;
use clap::{Parser, Subcommand};
use std::process::ExitCode;

/// Linha de comando do Bunker.
#[derive(Parser)]
#[command(version, about)]
struct Opcoes {
    /// Endereço da API local do bunkerd.
    #[arg(long, global = true, env = "BUNKERD_ENDERECO", default_value_t = EnderecoLocal::default())]
    endereco: EnderecoLocal,

    #[command(subcommand)]
    comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
    /// Mostra a versão da CLI e do bunkerd.
    Versao,
}

#[tokio::main]
async fn main() -> ExitCode {
    let opcoes = Opcoes::parse();
    let cliente = Cliente::new(opcoes.endereco);
    match opcoes.comando {
        Comando::Versao => match cliente.versao().await {
            Ok(v) => {
                println!("bunker  {VERSAO}");
                println!("bunkerd {}", v.bunkerd);
                ExitCode::SUCCESS
            }
            Err(erro) => {
                eprintln!("erro: {erro}");
                ExitCode::FAILURE
            }
        },
    }
}
