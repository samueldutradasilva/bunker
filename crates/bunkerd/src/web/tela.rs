//! A tela de uma máquina no navegador: um WebSocket ligado ao socket VNC do
//! QEMU (decisão 0024). O Bunker só passa bytes de um lado para o outro.
//!
//! Abrir um WebSocket é um GET, e a trava geral de "mesma página" só olha
//! pedidos que mudam algo. Por isso a origem é conferida aqui de novo: sem
//! isso, outro site aberto no navegador do dono poderia mexer na máquina.

use super::acesso::Acesso;
use super::{codigo_da_sessao, erro, mesma_origem};
use crate::maquinas::virtuais::{ErroMaquina, Virtuais};
use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::sync::Semaphore;

/// De quanto em quanto tempo a sessão é conferida com a tela aberta.
const VIGIA: Duration = Duration::from_secs(1);
/// Telas abertas ao mesmo tempo, somando todas as máquinas.
const TELAS: usize = 8;
/// O maior pedaço que a página pode mandar: um texto colado cabe com folga.
const MAIOR_MENSAGEM: usize = 256 * 1024;

#[derive(Clone)]
struct Telas {
    virtuais: Arc<Virtuais>,
    acesso: Arc<Acesso>,
    vagas: Arc<Semaphore>,
}

pub fn rotas(virtuais: Arc<Virtuais>, acesso: Arc<Acesso>) -> Router {
    Router::new()
        .route("/virtuais/{nome}/tela", get(abrir))
        .with_state(Telas {
            virtuais,
            acesso,
            vagas: Arc::new(Semaphore::new(TELAS)),
        })
}

async fn abrir(
    State(t): State<Telas>,
    Path(nome): Path<String>,
    cabecalhos: HeaderMap,
    pedido: WebSocketUpgrade,
) -> Response {
    if !mesma_origem(&cabecalhos) {
        return erro(StatusCode::FORBIDDEN, "pedido de outra página recusado");
    }
    // `exigir_sessao` já conferiu; aqui o código é guardado para a vigia.
    let Some(codigo) = codigo_da_sessao(&cabecalhos).map(String::from) else {
        return erro(StatusCode::UNAUTHORIZED, "entre de novo");
    };
    let Ok(vaga) = t.vagas.clone().try_acquire_owned() else {
        return erro(
            StatusCode::TOO_MANY_REQUESTS,
            "há telas demais abertas; feche uma",
        );
    };
    let soquete = match t.virtuais.soquete_da_tela(&nome).await {
        Ok(s) => s,
        Err(e) => return e.into_response(),
    };
    let maquina = match UnixStream::connect(&soquete).await {
        Ok(m) => m,
        Err(e) => {
            return ErroMaquina::Libvirt(format!("não consegui abrir a tela: {e}")).into_response();
        }
    };
    tracing::info!("interface: tela de {nome} aberta");
    pedido
        .max_message_size(MAIOR_MENSAGEM)
        .max_frame_size(MAIOR_MENSAGEM)
        .on_upgrade(async move |pagina| {
            let _vaga = vaga;
            ligar(pagina, maquina, || t.acesso.sessao_vale(&codigo)).await;
            tracing::info!("interface: tela de {nome} fechada");
        })
}

/// Passa bytes até um dos lados fechar ou a sessão acabar. As três partes
/// andam juntas: uma página que parou de ler não segura a vigia.
async fn ligar(pagina: WebSocket, maquina: UnixStream, sessao_vale: impl Fn() -> bool) {
    let (mut para_a_pagina, mut da_pagina) = pagina.split();
    let (mut da_maquina, mut para_a_maquina) = maquina.into_split();
    let ida = async {
        while let Some(Ok(mensagem)) = da_pagina.next().await {
            match mensagem {
                Message::Binary(bytes) if para_a_maquina.write_all(&bytes).await.is_ok() => {}
                Message::Ping(_) | Message::Pong(_) => {}
                // Texto, fechamento ou máquina que não ouve mais.
                _ => break,
            }
        }
    };
    let volta = async {
        let mut pedaco = vec![0; 64 * 1024];
        while let Ok(n @ 1..) = da_maquina.read(&mut pedaco).await {
            let bytes = pedaco[..n].to_vec();
            if para_a_pagina
                .send(Message::Binary(bytes.into()))
                .await
                .is_err()
            {
                break;
            }
        }
    };
    let vigia = async {
        while sessao_vale() {
            tokio::time::sleep(VIGIA).await;
        }
    };
    tokio::select! {
        () = ida => {}
        () = volta => {}
        () = vigia => {}
    }
}
