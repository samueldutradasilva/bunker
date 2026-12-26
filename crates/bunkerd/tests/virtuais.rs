//! Criar, ligar e remover máquinas, com um `virsh` que só lembra delas.

use bunker_core::api::{EstadoDaMaquina::*, ListaDeMaquinas, MaquinaVirtual, NovaMaquina};
use bunker_core::api::{Preparo, Teclado};
use bunkerd::maquinas::virsh_falso::VirshFalso;
use bunkerd::maquinas::virtuais::{Acao, ErroMaquina, Servidor, Virtuais};
use bunkerd::maquinas::{Maquinas, sistemas::Sistemas};
use std::sync::Arc;

const GB: u64 = 1 << 30;

struct Bancada {
    virsh: Arc<VirshFalso>,
    v: Virtuais,
    dados: tempfile::TempDir,
}

/// Servidor pronto, de 8 GB de memória, 4 processadores e 50 GB livres, com
/// o Debian já baixado.
fn bancada() -> Bancada {
    let virsh = Arc::new(VirshFalso::default());
    let dados = tempfile::tempdir().unwrap();
    for sinal in ["selo", "kvm"] {
        std::fs::write(dados.path().join(sinal), "").unwrap();
    }
    let lista =
        bunker_core::sistemas::ler(include_str!("../../../catalogo/sistemas.toml")).unwrap();
    for (id, fim) in [("debian", "iso"), ("debian-pronto", "qcow2")] {
        let s = lista.iter().find(|s| s.id == id).unwrap();
        let pasta = dados.path().join("sistemas").join(id);
        std::fs::create_dir_all(&pasta).unwrap();
        std::fs::write(pasta.join(format!("{}.{fim}", s.versao)), "sistema").unwrap();
    }
    let sistemas = Arc::new(Sistemas::new(lista, dados.path(), virsh.clone()));
    let maquinas = Arc::new(Maquinas::new(virsh.clone()).com_sinais_em(dados.path()));
    let v = Virtuais::new(maquinas, sistemas, dados.path()).com_servidor(|_| {
        Ok(Servidor {
            memoria: 8 * GB,
            processadores: 4,
            disco_livre: 50 * GB,
        })
    });
    Bancada { virsh, v, dados }
}

fn nova(nome: &str) -> NovaMaquina {
    NovaMaquina {
        nome: nome.into(),
        sistema: "debian".into(),
        memoria_gb: 2,
        processadores: 2,
        disco_gb: 20,
        preparo: None,
    }
}

fn pronta(nome: &str) -> NovaMaquina {
    NovaMaquina {
        sistema: "debian-pronto".into(),
        preparo: Some(Preparo {
            usuario: "samuel".into(),
            senha: "segredo de teste".into(),
            teclado: Teclado::Abnt2,
            janelas: false,
        }),
        ..nova(nome)
    }
}

impl Bancada {
    async fn lista(&self) -> ListaDeMaquinas {
        self.v.listar().await.unwrap()
    }

    async fn maquina(&self, nome: &str) -> MaquinaVirtual {
        let l = self.lista().await;
        l.maquinas.into_iter().find(|m| m.nome == nome).unwrap()
    }

    /// Quantos comandos do histórico contêm o trecho.
    fn pediu(&self, trecho: &str) -> usize {
        let h = self.virsh.historico.lock().unwrap();
        h.iter().filter(|l| l.contains(trecho)).count()
    }

    fn tem_disco(&self, nome: &str) -> bool {
        let pasta = self.dados.path().join("maquinas").join(nome);
        pasta.join("disco.qcow2").exists()
    }
}

#[tokio::test]
async fn cria_liga_e_le_de_volta() {
    let b = bancada();
    b.v.criar(nova("casa")).await.unwrap();
    let m = b.maquina("casa").await;
    assert_eq!(
        (m.memoria_gb, m.processadores, m.disco_gb, m.estado),
        (2, 2, 20, Ligada)
    );
    assert!(m.sistema.contains("Debian 13"), "{}", m.sistema);
    assert_eq!(b.pediu(" start bunker-casa"), 1);
    assert_eq!(
        b.v.criar(nova("casa")).await,
        Err(ErroMaquina::NaoPode(
            "já há uma máquina com esse nome".into()
        ))
    );
}

#[tokio::test]
async fn acoes_chegam_ao_libvirt() {
    let b = bancada();
    b.v.criar(nova("casa")).await.unwrap();
    b.v.agir("casa", Acao::Reiniciar).await.unwrap();
    *b.virsh.teimosa.lock().unwrap() = true;
    assert!(b.maquina("casa").await.aviso.unwrap().contains("reiniciar"));
    b.v.agir("casa", Acao::Desligar).await.unwrap();
    let m = b.maquina("casa").await;
    assert_eq!(m.estado, Desligando);
    assert!(m.aviso.unwrap().contains("Pedi para a máquina desligar"));
    // Forçar duas vezes: na segunda ela já está desligada, e não é erro.
    for _ in 0..2 {
        b.v.agir("casa", Acao::Forcar).await.unwrap();
        let m = b.maquina("casa").await;
        assert_eq!((m.estado, m.aviso), (Desligada, None));
    }
    b.v.agir("casa", Acao::Desligar).await.unwrap();
    b.v.agir("casa", Acao::LigarComServidor).await.unwrap();
    assert!(b.maquina("casa").await.liga_com_servidor);
    b.v.agir("casa", Acao::NaoLigarComServidor).await.unwrap();
    assert!(!b.maquina("casa").await.liga_com_servidor);
    b.v.agir("casa", Acao::Ligar).await.unwrap();
    let m = b.maquina("casa").await;
    assert_eq!((m.estado, m.aviso), (Ligada, None));
    // Um erro de verdade continua aparecendo.
    *b.virsh.falhar_quando.lock().unwrap() = Some("destroy".into());
    assert!(b.v.agir("casa", Acao::Forcar).await.is_err());
}

#[tokio::test]
async fn maquina_que_o_bunker_nao_criou_nao_aparece_nem_e_tocada() {
    let b = bancada();
    b.virsh.por("windows-do-dono", "<domain/>", 1);
    b.virsh.por("bunker-Estranha", "<domain/>", 1);
    assert!(b.lista().await.maquinas.is_empty());
    for nome in ["windows-do-dono", "bunker-Estranha", "../windows-do-dono"] {
        assert!(b.v.agir(nome, Acao::Forcar).await.is_err(), "{nome}");
        assert!(b.v.remover(nome, None).await.is_err(), "{nome}");
    }
    assert_eq!(b.pediu("destroy") + b.pediu("undefine"), 0);
}

#[tokio::test]
async fn sem_isolamento_nao_cria_nem_liga() {
    let b = bancada();
    b.v.criar(nova("casa")).await.unwrap();
    b.v.agir("casa", Acao::Forcar).await.unwrap();
    std::fs::remove_file(b.dados.path().join("selo")).unwrap();
    for r in [
        b.v.agir("casa", Acao::Ligar).await,
        b.v.criar(nova("outra")).await,
    ] {
        assert!(matches!(r, Err(ErroMaquina::ServidorNaoPronto(_))), "{r:?}");
    }
    assert_eq!(b.pediu(" start "), 1);
    assert!(!b.tem_disco("outra"));
}

#[tokio::test]
async fn pedido_fora_do_limite_nao_cria_nada() {
    let b = bancada();
    for mudar in [
        (|n: &mut NovaMaquina| n.memoria_gb = 0) as fn(&mut NovaMaquina),
        |n| n.memoria_gb = 7, // 8 GB menos 2 de reserva
        |n| n.memoria_gb = u32::MAX,
        |n| n.processadores = 0,
        |n| n.processadores = 5,
        |n| n.disco_gb = 4,
        |n| n.disco_gb = 49,             // 50 GB menos 2 de reserva
        |n| n.sistema = "ubuntu".into(), // não foi baixado
        |n| n.sistema = "../debian".into(),
        |n| n.nome = "../fora".into(),
        |n| n.nome = "--all".into(),
    ] {
        let mut pedido = nova("casa");
        mudar(&mut pedido);
        assert!(b.v.criar(pedido.clone()).await.is_err(), "{pedido:?}");
    }
    assert_eq!(b.pediu("qemu-img") + b.pediu("define"), 0);
    // No limite, cria.
    let mut pedido = nova("casa");
    (pedido.memoria_gb, pedido.processadores, pedido.disco_gb) = (6, 4, 48);
    b.v.criar(pedido).await.unwrap();
}

#[tokio::test]
async fn a_memoria_soma_as_ligadas_e_o_disco_soma_o_prometido() {
    let b = bancada();
    let mut grande = nova("grande");
    grande.memoria_gb = 5;
    b.v.criar(grande).await.unwrap();
    // 50 livres, menos 2 de folga, menos os 20 prometidos e ainda não usados
    // (o arquivo de mentira ocupa um bloco, que arredonda a conta para cima).
    assert_eq!(b.lista().await.limites.disco_gb, 28);
    let recusa = b.v.criar(nova("casa")).await.unwrap_err();
    assert!(recusa.to_string().contains("não há memória"), "{recusa}");
    assert!(!b.tem_disco("casa"));

    b.v.agir("grande", Acao::Forcar).await.unwrap();
    b.v.criar(nova("casa")).await.unwrap();
    assert!(b.v.agir("grande", Acao::Ligar).await.is_err());

    // Ligar com o servidor: a soma também tem de caber.
    b.v.agir("casa", Acao::LigarComServidor).await.unwrap();
    assert!(b.v.agir("grande", Acao::LigarComServidor).await.is_err());
    assert!(!b.maquina("grande").await.liga_com_servidor);
}

#[tokio::test]
async fn remover_guarda_o_disco_e_ela_volta_igual() {
    let b = bancada();
    b.v.criar(nova("casa")).await.unwrap();
    let recusa = b.v.remover("casa", None).await.unwrap_err();
    assert!(recusa.to_string().contains("desligue"), "{recusa}");
    b.v.agir("casa", Acao::Forcar).await.unwrap();
    let antes = b.maquina("casa").await;

    b.v.remover("casa", None).await.unwrap();
    let l = b.lista().await;
    assert!(l.maquinas.is_empty());
    assert_eq!(l.sobras[0].nome, "casa");
    let recusa = b.v.criar(nova("casa")).await.unwrap_err();
    assert!(recusa.to_string().contains("disco guardado"), "{recusa}");

    b.v.trazer_de_volta("casa").await.unwrap();
    assert_eq!(b.maquina("casa").await, antes);
    assert!(b.lista().await.sobras.is_empty());
}

#[tokio::test]
async fn apagar_o_disco_exige_o_nome() {
    let b = bancada();
    b.v.criar(nova("casa")).await.unwrap();
    b.v.agir("casa", Acao::Forcar).await.unwrap();
    for errado in ["", "Casa", "outra"] {
        let r = b.v.remover("casa", Some(errado)).await;
        assert_eq!(r, Err(ErroMaquina::NomeNaoConfere));
    }
    assert!(b.tem_disco("casa"));
    assert_eq!(b.pediu("undefine"), 0);
    // Disco de máquina que existe não é sobra.
    assert!(b.v.apagar_sobra("casa", "casa").await.is_err());
    assert!(b.tem_disco("casa"));

    b.v.remover("casa", None).await.unwrap();
    assert!(b.v.apagar_sobra("casa", "outra").await.is_err());
    assert!(b.tem_disco("casa"));
    b.v.apagar_sobra("casa", "casa").await.unwrap();
    assert!(!b.tem_disco("casa"));

    b.v.criar(nova("casa")).await.unwrap();
    b.v.agir("casa", Acao::Forcar).await.unwrap();
    b.v.remover("casa", Some("casa")).await.unwrap();
    assert!(!b.tem_disco("casa"));
    assert!(b.lista().await.sobras.is_empty());
}

#[tokio::test]
async fn libvirt_que_recusa_nao_deixa_resto() {
    for trecho in ["qemu-img", " define "] {
        let b = bancada();
        *b.virsh.falhar_quando.lock().unwrap() = Some(trecho.into());
        assert!(b.v.criar(nova("casa")).await.is_err());
        assert!(!b.dados.path().join("maquinas/casa").exists(), "{trecho}");
    }
    // Se só não ligou, a máquina fica, e o dono sabe por quê.
    let b = bancada();
    *b.virsh.falhar_quando.lock().unwrap() = Some(" start ".into());
    let erro = b.v.criar(nova("casa")).await.unwrap_err();
    assert!(
        erro.to_string().contains("foi criada, mas não ligou"),
        "{erro}"
    );
    assert_eq!(b.maquina("casa").await.estado, Desligada);
}

#[tokio::test]
async fn sistema_pronto_nasce_com_a_conta_do_dono() {
    let b = bancada();
    b.v.criar(pronta("casa")).await.unwrap();
    let m = b.maquina("casa").await;
    assert_eq!((m.sistema.as_str(), m.estado), ("Debian 13", Ligada));
    assert_eq!(m.teclado, Some(Teclado::Abnt2));
    assert_eq!(b.pediu("qemu-img resize"), 1);
    assert_eq!(b.pediu("qemu-img create"), 0);

    let pasta = b.dados.path().join("maquinas/casa");
    let preparo = std::fs::read_to_string(pasta.join("preparo.iso")).unwrap();
    assert!(preparo.contains("\"name\": \"samuel\""), "{preparo}");
    let xml = std::fs::read_to_string(pasta.join("maquina.xml")).unwrap();
    assert!(xml.contains("casa/preparo.iso'"), "{xml}");
    // A senha não fica em arquivo nem passa por linha de comando.
    for item in std::fs::read_dir(&pasta).unwrap() {
        let item = item.unwrap().path();
        assert!(!item.ends_with("user-data") && !item.ends_with("meta-data"));
        assert!(!std::fs::read_to_string(&item).unwrap().contains("segredo"));
    }
    assert_eq!(b.pediu("segredo"), 0);

    // A que usa o instalador não tem teclado conhecido.
    b.v.agir("casa", Acao::Forcar).await.unwrap();
    b.v.criar(nova("outra")).await.unwrap();
    assert_eq!(b.maquina("outra").await.teclado, None);
}

#[tokio::test]
async fn conta_que_nao_serve_nao_cria_nada() {
    let b = bancada();
    let mudar = |f: fn(&mut NovaMaquina)| {
        let mut p = pronta("casa");
        f(&mut p);
        p
    };
    for ruim in [
        mudar(|n| n.preparo = None),
        mudar(|n| n.sistema = "debian".into()),
        mudar(|n| n.preparo.as_mut().unwrap().usuario = "root".into()),
        mudar(|n| n.preparo.as_mut().unwrap().senha = "curta".into()),
        mudar(|n| {
            n.preparo.as_mut().unwrap().janelas = true;
            n.memoria_gb = 1;
        }),
        mudar(|n| {
            n.preparo.as_mut().unwrap().janelas = true;
            n.disco_gb = 9;
        }),
    ] {
        assert!(b.v.criar(ruim.clone()).await.is_err(), "{ruim:?}");
    }
    assert_eq!(b.pediu("qemu-img") + b.pediu("define"), 0);
    *b.virsh.falhar_quando.lock().unwrap() = Some("xorriso".into());
    assert!(b.v.criar(pronta("casa")).await.is_err());
    assert!(!b.dados.path().join("maquinas/casa").exists());
}

#[tokio::test]
async fn maquina_preparada_antes_do_terminal_o_ganha_ao_ligar() {
    let b = bancada();
    b.v.criar(pronta("casa")).await.unwrap();
    let arquivo = b.dados.path().join("maquinas/casa/maquina.xml");
    let nova = std::fs::read_to_string(&arquivo).unwrap();
    assert_eq!(nova.matches("casa/serie.sock").count(), 1, "{nova}");

    // Como era antes: sem a porta serial.
    let antiga: Vec<&str> = nova.lines().filter(|l| !l.contains("<serial")).collect();
    b.virsh.por("bunker-casa", &antiga.join("\n"), 5);
    for _ in 0..2 {
        b.v.agir("casa", Acao::Ligar).await.unwrap();
        let xml = b.virsh.maquinas.lock().unwrap()["bunker-casa"].xml.clone();
        assert_eq!(xml.matches("casa/serie.sock").count(), 1, "{xml}");
        assert!(b.v.soquete_do_terminal("casa").await.is_ok());
        b.v.agir("casa", Acao::Forcar).await.unwrap();
    }

    // A instalada à mão não muda.
    b.v.criar(self::nova("outra")).await.unwrap();
    b.v.agir("outra", Acao::Forcar).await.unwrap();
    b.v.agir("outra", Acao::Ligar).await.unwrap();
    let xml = b.virsh.maquinas.lock().unwrap()["bunker-outra"].xml.clone();
    assert!(!xml.contains("<serial"), "{xml}");
}
