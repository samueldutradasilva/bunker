use bunker::{Cliente, VERSAO};
use bunker_core::soquete::SOQUETE_PADRAO;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

/// Linha de comando do Bunker.
#[derive(Parser)]
#[command(version, about)]
struct Opcoes {
    /// Socket da API local do bunkerd.
    #[arg(long, global = true, env = "BUNKERD_SOQUETE", default_value = SOQUETE_PADRAO)]
    soquete: PathBuf,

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
    /// Diz se o servidor pode ter máquinas virtuais e, se não, o que falta.
    Maquinas,
}

#[derive(Subcommand)]
enum ComandoApps {
    /// Lista os apps que o Bunker sabe instalar.
    Catalogo,
    /// Instala um app do catálogo.
    Instalar {
        id: String,
        /// Confirma permissões especiais que o app pede (ex.: rede-do-host).
        #[arg(long, value_delimiter = ',')]
        permitir: Vec<String>,
    },
    /// Para e remove um app. Os dados dele continuam no disco, a menos que
    /// você peça para apagar.
    Remover {
        id: String,
        /// Apaga também os dados do app. Não tem volta.
        #[arg(long)]
        apagar_dados: bool,
    },
    /// Atualiza um app para a versão do catálogo. Se falhar, ele volta
    /// para a versão anterior.
    Atualizar {
        id: String,
        /// Confirma permissões especiais que a versão nova pede a mais.
        #[arg(long, value_delimiter = ',')]
        permitir: Vec<String>,
    },
    /// Mostra as senhas e chaves que o Bunker gerou para o app.
    Segredo { id: String },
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
    let cliente = Cliente::new(opcoes.soquete);
    let resultado = match opcoes.comando {
        Comando::Versao => cliente.versao().await.map(|v| {
            println!("bunker  {VERSAO}");
            println!("bunkerd {}", v.bunkerd);
        }),
        Comando::Maquinas => cliente
            .maquinas()
            .await
            .map(|m| print!("{}", bunker::formatar_maquinas(&m))),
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
            comando: Some(ComandoApps::Instalar { id, permitir }),
        } => {
            println!("Instalando {id}. Baixar as imagens pode levar alguns minutos...");
            cliente.instalar_permitindo(&id, &permitir).await.map(|app| {
                println!("{} {} instalado.", app.id, app.versao);
                match (app.endereco, app.aviso) {
                    (Some(endereco), _) => println!("Endereço: {endereco}"),
                    (None, Some(aviso)) => println!("⚠ Sem endereço HTTPS: {aviso}"),
                    (None, None) => {}
                }
            })
        }
        Comando::Apps {
            comando: Some(ComandoApps::Atualizar { id, permitir }),
        } => {
            println!("Atualizando {id}. Baixar a versão nova pode levar alguns minutos...");
            cliente
                .atualizar(&id, &permitir)
                .await
                .map(|app| println!("{} atualizado para {}.", app.id, app.versao))
        }
        Comando::Apps {
            comando: Some(ComandoApps::Segredo { id }),
        } => cliente.segredos(&id).await.map(|segredos| {
            if segredos.is_empty() {
                println!("{id} não tem segredos gerados pelo Bunker.");
            }
            for (nome, valor) in segredos {
                println!("{nome}={valor}");
            }
        }),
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
            comando: Some(ComandoApps::Remover { id, apagar_dados }),
        } => cliente.remover(&id, apagar_dados).await.map(|()| {
            if apagar_dados {
                println!("{id} removido e dados apagados.");
            } else {
                println!(
                    "{id} removido. Os dados continuam na pasta do app; para apagar: bunker apps remover {id} --apagar-dados"
                );
            }
        }),
    };
    match resultado {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            eprintln!("erro: {erro}");
            ExitCode::FAILURE
        }
    }
}
