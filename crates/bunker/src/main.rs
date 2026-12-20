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
    /// Apps: lista os instalados, ou use um subcomando.
    Apps {
        #[command(subcommand)]
        comando: Option<ComandoApps>,
    },
}

#[derive(Subcommand)]
enum ComandoApps {
    /// Lista os apps que o Bunker sabe instalar.
    Catalogo,
    /// Instala um app do catálogo.
    Instalar { id: String },
    /// Para e remove um app. Os dados dele continuam no disco.
    Remover { id: String },
    /// Atualiza um app para a versão do catálogo. Se falhar, ele volta
    /// para a versão anterior.
    Atualizar { id: String },
    /// Mostra o log de um app.
    Logs {
        id: String,
        /// Quantas linhas do fim mostrar (até 1000).
        #[arg(short = 'n', long, default_value_t = 100)]
        linhas: usize,
        /// Continua mostrando as linhas novas, até Ctrl+C.
        #[arg(short, long)]
        seguir: bool,
    },
    /// Liga um app instalado que estava parado.
    Iniciar { id: String },
    /// Para um app sem removê-lo.
    Parar { id: String },
    /// Reinicia os contêineres de um app.
    Reiniciar { id: String },
}

#[tokio::main]
async fn main() -> ExitCode {
    let opcoes = Opcoes::parse();
    let cliente = Cliente::new(opcoes.endereco);
    let resultado = match opcoes.comando {
        Comando::Versao => cliente.versao().await.map(|v| {
            println!("bunker  {VERSAO}");
            println!("bunkerd {}", v.bunkerd);
        }),
        Comando::Apps { comando: None } => cliente
            .instalados()
            .await
            .map(|apps| print!("{}", bunker::formatar_instalados(&apps))),
        Comando::Apps {
            comando: Some(ComandoApps::Catalogo),
        } => cliente
            .catalogo()
            .await
            .map(|apps| print!("{}", bunker::formatar_catalogo(&apps))),
        Comando::Apps {
            comando: Some(ComandoApps::Instalar { id }),
        } => {
            println!("Instalando {id}. Baixar as imagens pode levar alguns minutos...");
            cliente.instalar(&id).await.map(|app| {
                println!("{} {} instalado.", app.id, app.versao);
                match (app.endereco, app.aviso) {
                    (Some(endereco), _) => println!("Endereço: {endereco}"),
                    (None, Some(aviso)) => println!("⚠ Sem endereço HTTPS: {aviso}"),
                    (None, None) => {}
                }
            })
        }
        Comando::Apps {
            comando: Some(ComandoApps::Atualizar { id }),
        } => {
            println!("Atualizando {id}. Baixar a versão nova pode levar alguns minutos...");
            cliente
                .atualizar(&id)
                .await
                .map(|app| println!("{} atualizado para {}.", app.id, app.versao))
        }
        Comando::Apps {
            comando: Some(ComandoApps::Logs { id, linhas, seguir }),
        } => {
            if seguir {
                cliente
                    .seguir_logs(&id, linhas, |texto| {
                        use std::io::Write;
                        print!("{texto}");
                        let _ = std::io::stdout().flush();
                    })
                    .await
            } else {
                cliente.logs(&id, linhas).await.map(|linhas| {
                    for l in linhas {
                        println!("{l}");
                    }
                })
            }
        }
        Comando::Apps {
            comando: Some(ComandoApps::Iniciar { id }),
        } => cliente
            .acao(&id, "iniciar")
            .await
            .map(|()| println!("{id} iniciado.")),
        Comando::Apps {
            comando: Some(ComandoApps::Parar { id }),
        } => cliente
            .acao(&id, "parar")
            .await
            .map(|()| println!("{id} parado.")),
        Comando::Apps {
            comando: Some(ComandoApps::Reiniciar { id }),
        } => cliente
            .acao(&id, "reiniciar")
            .await
            .map(|()| println!("{id} reiniciado.")),
        Comando::Apps {
            comando: Some(ComandoApps::Remover { id }),
        } => cliente
            .remover(&id)
            .await
            .map(|()| println!("{id} removido. Os dados continuam na pasta do app.")),
    };
    match resultado {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            eprintln!("erro: {erro}");
            ExitCode::FAILURE
        }
    }
}
