//! Quem roda programas externos (o `docker`).
//!
//! O gerenciador nunca chama o sistema direto: ele pede a um `Executor`.
//! Em produção, o executor real cria o processo. Nos testes, um executor
//! falso só anota o que foi pedido e devolve a resposta combinada. Assim
//! dá para testar instalar, falhar e desfazer sem ter Docker.

use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;

/// Um programa e seus argumentos, sempre em lista. Nunca passa por um
/// shell: um id ou caminho com `;` ou `$()` chega ao programa como texto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comando {
    pub programa: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saida {
    pub sucesso: bool,
    pub stdout: String,
    pub stderr: String,
}

pub type Futuro<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait Executor: Send + Sync {
    fn executar(&self, comando: Comando) -> Futuro<'_, std::io::Result<Saida>>;
}

/// Cria processos de verdade.
pub struct ExecutorReal;

impl Executor for ExecutorReal {
    fn executar(&self, comando: Comando) -> Futuro<'_, std::io::Result<Saida>> {
        Box::pin(async move {
            let saida = tokio::process::Command::new(&comando.programa)
                .args(&comando.args)
                .kill_on_drop(true)
                .output()
                .await?;
            Ok(Saida {
                sucesso: saida.status.success(),
                stdout: String::from_utf8_lossy(&saida.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&saida.stderr).into_owned(),
            })
        })
    }
}

/// Para testes: anota os comandos e falha quando os argumentos contêm
/// um trecho combinado.
#[derive(Default)]
pub struct ExecutorFalso {
    pub comandos: Mutex<Vec<Comando>>,
    falhar_quando: Mutex<Option<String>>,
    /// Se houver, cada comando espera uma licença antes de responder:
    /// serve para segurar uma operação no meio e testar concorrência.
    porteira: Mutex<Option<std::sync::Arc<tokio::sync::Semaphore>>>,
    /// Saídas combinadas: o primeiro par cujo trecho aparece na linha de
    /// comando (programa + argumentos) responde com aquele stdout.
    respostas: Mutex<Vec<(String, String)>>,
    /// Falha só no primeiro comando que contiver o trecho.
    falhar_uma_vez: Mutex<Option<String>>,
}

impl ExecutorFalso {
    /// Comandos cuja linha contenha `trecho` respondem `stdout`. A resposta
    /// mais nova para o mesmo trecho vale, para simular uma mudança no meio
    /// do teste (por exemplo, a aprovação do Tailscale chegando).
    pub fn responder(&self, trecho: &str, stdout: &str) {
        self.respostas
            .lock()
            .unwrap()
            .insert(0, (trecho.to_string(), stdout.to_string()));
    }

    /// Só os comandos de um programa (`docker`, `tailscale`).
    pub fn historico_de(&self, programa: &str) -> Vec<String> {
        self.historico()
            .into_iter()
            .filter(|l| l.starts_with(&format!("{programa} ")))
            .collect()
    }

    /// O próximo comando cujos argumentos contenham `trecho` falha.
    pub fn falhar_quando(&self, trecho: &str) {
        *self.falhar_quando.lock().unwrap() = Some(trecho.to_string());
    }

    /// Só o primeiro comando cujos argumentos contenham `trecho` falha;
    /// os seguintes passam.
    pub fn falhar_uma_vez(&self, trecho: &str) {
        *self.falhar_uma_vez.lock().unwrap() = Some(trecho.to_string());
    }

    /// Faz os próximos comandos esperarem até `liberar` ser chamado.
    pub fn segurar(&self) -> std::sync::Arc<tokio::sync::Semaphore> {
        let porteira = std::sync::Arc::new(tokio::sync::Semaphore::new(0));
        *self.porteira.lock().unwrap() = Some(porteira.clone());
        porteira
    }

    /// Os comandos já executados, cada um como uma linha de texto.
    pub fn historico(&self) -> Vec<String> {
        self.comandos
            .lock()
            .unwrap()
            .iter()
            .map(|c| format!("{} {}", c.programa, c.args.join(" ")))
            .collect()
    }
}

impl Executor for ExecutorFalso {
    fn executar(&self, comando: Comando) -> Futuro<'_, std::io::Result<Saida>> {
        let linha = format!("{} {}", comando.programa, comando.args.join(" "));
        let stdout = self
            .respostas
            .lock()
            .unwrap()
            .iter()
            .find(|(t, _)| linha.contains(t.as_str()))
            .map(|(_, s)| s.clone())
            .unwrap_or_default();
        let falha = self
            .falhar_quando
            .lock()
            .unwrap()
            .as_deref()
            .is_some_and(|t| linha.contains(t));
        let falha = falha || {
            let mut uma_vez = self.falhar_uma_vez.lock().unwrap();
            let bate = uma_vez.as_deref().is_some_and(|t| linha.contains(t));
            if bate {
                *uma_vez = None;
            }
            bate
        };
        self.comandos.lock().unwrap().push(comando);
        let porteira = self.porteira.lock().unwrap().clone();
        Box::pin(async move {
            if let Some(p) = porteira {
                p.acquire().await.expect("porteira fechada").forget();
            }
            Ok(Saida {
                sucesso: !falha,
                stdout: if falha { String::new() } else { stdout },
                stderr: if falha {
                    "erro simulado pelo teste".into()
                } else {
                    String::new()
                },
            })
        })
    }
}
