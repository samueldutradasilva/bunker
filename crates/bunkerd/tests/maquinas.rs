//! A conferência das máquinas virtuais, com `virsh` de mentira.

mod comum;

use axum::http::{Method, StatusCode};
use bunker_core::api::FaltaParaMaquinas::{self, *};
use bunkerd::apps::executor::ExecutorReal;
use bunkerd::maquinas::Maquinas;
use comum::Bancada;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Um servidor em que nada falta.
fn pronta() -> Bancada {
    let b = comum::bancada_de_teste();
    b.executor.responder("net-list", "default\nbunker\n");
    b.executor
        .responder("net-dumpxml bunker", "<bridge name='bunker0' stp='on'/>");
    selo(&b, SystemTime::now());
    std::fs::write(b.dados.path().join("kvm"), "").unwrap();
    b
}

fn selo(b: &Bancada, hora: SystemTime) {
    let arquivo = std::fs::File::create(b.dados.path().join("selo")).unwrap();
    arquivo.set_modified(hora).unwrap();
}

async fn faltas(b: &Bancada) -> Vec<FaltaParaMaquinas> {
    b.estado.maquinas.conferir().await.faltas
}

#[tokio::test]
async fn servidor_pronto_nao_tem_faltas() {
    let b = pronta();
    let (status, corpo) = b.pedir(Method::GET, "/maquinas").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(corpo, serde_json::json!({"faltas": []}));
}

#[tokio::test]
async fn sem_kvm_so_acusa_o_kvm() {
    let b = pronta();
    std::fs::remove_file(b.dados.path().join("kvm")).unwrap();
    assert_eq!(faltas(&b).await, [Kvm]);
}

#[tokio::test]
async fn rede_desligada_ou_em_outra_ponte_acusa_a_rede() {
    let b = pronta();
    b.executor.responder("net-list", "default\nbunker2\n");
    assert_eq!(faltas(&b).await, [Rede]);
    // Ligada, mas numa ponte em que a regra de isolamento não vale.
    let b = pronta();
    b.executor
        .responder("net-dumpxml bunker", "<bridge name='virbr0' stp='on'/>");
    assert_eq!(faltas(&b).await, [Rede]);
}

#[tokio::test]
async fn regra_que_ninguem_confere_acusa_o_isolamento() {
    let b = pronta();
    let agora = SystemTime::now();
    selo(&b, agora - Duration::from_secs(100));
    assert_eq!(faltas(&b).await, []);
    selo(&b, agora - Duration::from_secs(200));
    assert_eq!(faltas(&b).await, [Isolamento]);
    selo(&b, agora + Duration::from_secs(3600));
    assert_eq!(faltas(&b).await, [Isolamento]);
    std::fs::remove_file(b.dados.path().join("selo")).unwrap();
    assert_eq!(faltas(&b).await, [Isolamento]);
}

#[tokio::test]
async fn libvirt_fora_do_ar_nao_chuta_o_resto() {
    let b = pronta();
    b.executor.falhar_quando("net-list");
    assert_eq!(faltas(&b).await, [LibvirtParado]);
    assert_eq!(b.executor.historico_de("virsh").len(), 1);
}

#[tokio::test(start_paused = true)]
async fn libvirt_travado_nao_trava_a_pagina() {
    let b = pronta();
    let _porteira = b.executor.segurar();
    assert_eq!(faltas(&b).await, [LibvirtParado]);
}

#[tokio::test]
async fn sem_libvirt_diz_que_nao_esta_instalado() {
    struct SemPrograma;
    impl bunkerd::apps::executor::Executor for SemPrograma {
        fn executar(
            &self,
            mut c: bunkerd::apps::executor::Comando,
        ) -> bunkerd::apps::executor::Futuro<'_, std::io::Result<bunkerd::apps::executor::Saida>>
        {
            c.programa = "/nao/existe/virsh".into();
            Box::pin(async move { ExecutorReal.executar(c).await })
        }
    }
    let b = pronta();
    let m = Maquinas::new(Arc::new(SemPrograma)).com_sinais_em(b.dados.path());
    assert_eq!(m.conferir().await.faltas, [Libvirt]);
    // Sem KVM o instalador nem põe o libvirt: a tela tem de dizer a causa.
    let vazia = tempfile::tempdir().unwrap();
    let m = m.com_sinais_em(vazia.path());
    assert_eq!(m.conferir().await.faltas, [Kvm, Libvirt]);
}
