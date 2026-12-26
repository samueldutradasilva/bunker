//! Criar, ligar, desligar e remover máquinas (decisões 0020 e 0023).
//!
//! O libvirt é quem sabe quais máquinas existem. Aqui só entram as que têm
//! nome `bunker-`; as outras do servidor não aparecem nem são tocadas. Cada
//! máquina tem uma pasta, com o disco e o XML que a descreve.

use super::preparo;
use super::sistemas::{Sistemas, abrir_passagem};
use super::{FalhaDoVirsh, Maquinas};
use bunker_core::api::{EstadoDaMaquina, LimitesDasMaquinas, ListaDeMaquinas, MaquinaVirtual};
use bunker_core::api::{NovaMaquina, Preparo, Sobra, Teclado};
use bunker_core::sistemas::Sistema;
use std::collections::BTreeMap;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

/// Todo nome no libvirt começa assim.
const PREFIXO: &str = "bunker-";
const GB: u64 = 1 << 30;
/// Memória e disco que ficam para o servidor e os apps.
const RESERVA: u64 = 2 * GB;
/// O socket da porta serial, por onde o terminal conversa com a máquina.
const SERIE: &str = "serie.sock";
/// Quanto esperar uma máquina desligar antes de sugerir outra coisa.
const PACIENCIA: Duration = Duration::from_secs(60);
const DISCO_MINIMO_GB: u32 = 5;
/// A área de trabalho não anda com menos.
const MEMORIA_COM_JANELAS_GB: u32 = 2;
const DISCO_COM_JANELAS_GB: u32 = 10;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ErroMaquina {
    #[error(
        "o nome precisa ter de 1 a 30 letras minúsculas sem acento, números ou hífens, e começar com letra"
    )]
    NomeInvalido,
    #[error("{0}")]
    Conta(&'static str),
    #[error("{0}")]
    ForaDoLimite(String),
    #[error("{0}")]
    NaoPode(String),
    #[error("essa máquina não existe")]
    NaoExiste,
    #[error("o servidor ainda não pode ligar máquinas: {0}")]
    ServidorNaoPronto(String),
    #[error("o nome digitado não confere; nada foi apagado")]
    NomeNaoConfere,
    #[error("{0}")]
    Libvirt(String),
    #[error("não consegui mexer na pasta das máquinas: {0}")]
    Pasta(String),
}

impl From<io::Error> for ErroMaquina {
    fn from(e: io::Error) -> Self {
        Self::Pasta(e.to_string())
    }
}

impl From<FalhaDoVirsh> for ErroMaquina {
    fn from(f: FalhaDoVirsh) -> Self {
        Self::Libvirt(match f {
            FalhaDoVirsh::NaoInstalado => {
                "falta um programa das máquinas no servidor; rode de novo scripts/instalar-bunker.sh"
                    .into()
            }
            FalhaDoVirsh::Demorou => "o servidor demorou demais para responder".into(),
            FalhaDoVirsh::Recusou(m) => format!("o servidor não conseguiu fazer isso. Detalhe técnico: {m}"),
        })
    }
}

/// Um nome conferido: serve de nome de pasta, de argumento e de texto no XML.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Nome(String);

impl Nome {
    pub fn novo(texto: &str) -> Result<Self, ErroMaquina> {
        let bom = (1..=30).contains(&texto.len())
            && texto.starts_with(|c: char| c.is_ascii_lowercase())
            && texto
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        bom.then(|| Self(texto.into()))
            .ok_or(ErroMaquina::NomeInvalido)
    }

    fn no_libvirt(&self) -> String {
        format!("{PREFIXO}{}", self.0)
    }
}

/// O que o dono pode pedir a uma máquina que existe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acao {
    Ligar,
    Desligar,
    /// Como tirar da tomada.
    Forcar,
    Reiniciar,
    /// Volta de uma pausa, que o QEMU faz quando o disco do servidor enche.
    Continuar,
    LigarComServidor,
    NaoLigarComServidor,
}

impl Acao {
    pub fn pelo_nome(nome: &str) -> Option<Self> {
        Some(match nome {
            "ligar" => Self::Ligar,
            "desligar" => Self::Desligar,
            "forcar" => Self::Forcar,
            "reiniciar" => Self::Reiniciar,
            "continuar" => Self::Continuar,
            "ligar-com-servidor" => Self::LigarComServidor,
            "nao-ligar-com-servidor" => Self::NaoLigarComServidor,
            _ => return None,
        })
    }
}

/// O tamanho do servidor.
#[derive(Debug, Clone, Copy)]
pub struct Servidor {
    pub memoria: u64,
    pub processadores: u32,
    pub disco_livre: u64,
}

fn medir(pasta: &Path) -> io::Result<Servidor> {
    Ok(Servidor {
        memoria: crate::recursos::memoria_total()?,
        processadores: std::thread::available_parallelism()?.get() as u32,
        disco_livre: crate::recursos::disco_livre(pasta)?,
    })
}

pub struct Virtuais {
    maquinas: Arc<Maquinas>,
    sistemas: Arc<Sistemas>,
    pasta: PathBuf,
    medir: fn(&Path) -> io::Result<Servidor>,
    /// O último pedido que a máquina atende quando quiser, e quando foi feito.
    pedidos: std::sync::Mutex<BTreeMap<String, (Acao, Instant)>>,
    /// Uma mudança por vez: conferir a memória e ligar são um passo só.
    trava: Mutex<()>,
}

impl Virtuais {
    pub fn new(maquinas: Arc<Maquinas>, sistemas: Arc<Sistemas>, dados: &Path) -> Self {
        Self {
            maquinas,
            sistemas,
            pasta: dados.join("maquinas"),
            medir,
            pedidos: std::sync::Mutex::default(),
            trava: Mutex::default(),
        }
    }

    /// Para testes: um servidor de outro tamanho.
    pub fn com_servidor(mut self, medir: fn(&Path) -> io::Result<Servidor>) -> Self {
        self.medir = medir;
        self
    }

    fn pasta_de(&self, nome: &Nome) -> PathBuf {
        self.pasta.join(&nome.0)
    }

    fn disco_de(&self, nome: &Nome) -> PathBuf {
        self.pasta_de(nome).join("disco.qcow2")
    }

    fn xml_de(&self, nome: &Nome) -> PathBuf {
        self.pasta_de(nome).join("maquina.xml")
    }

    fn preparo_de(&self, nome: &Nome) -> PathBuf {
        self.pasta_de(nome).join("preparo.iso")
    }

    fn serie_de(&self, nome: &Nome) -> PathBuf {
        self.pasta_de(nome).join(SERIE)
    }

    fn servidor(&self) -> Result<Servidor, ErroMaquina> {
        std::fs::create_dir_all(&self.pasta)?;
        Ok((self.medir)(&self.pasta)?)
    }

    pub async fn listar(&self) -> Result<ListaDeMaquinas, ErroMaquina> {
        let mut maquinas = self.existentes().await?;
        self.contar_dos_pedidos(&mut maquinas);
        let mut sobras = Vec::new();
        for item in std::fs::read_dir(&self.pasta)
            .into_iter()
            .flatten()
            .flatten()
        {
            let Some(nome) = item.file_name().to_str().and_then(|n| Nome::novo(n).ok()) else {
                continue;
            };
            let disco = self.disco_de(&nome);
            if disco.exists() && maquinas.iter().all(|m| m.nome != nome.0) {
                sobras.push(Sobra {
                    ocupado: ocupado(&disco),
                    nome: nome.0,
                });
            }
        }
        sobras.sort_by(|a, b| a.nome.cmp(&b.nome));
        let limites = limites(&self.servidor()?, &maquinas);
        Ok(ListaDeMaquinas {
            maquinas,
            sobras,
            limites,
        })
    }

    /// Desligar e reiniciar são pedidos: o sistema da máquina atende no tempo
    /// dele, ou não atende. O libvirt não conta isso, e sem aviso parece que o
    /// botão não funcionou.
    fn contar_dos_pedidos(&self, maquinas: &mut [MaquinaVirtual]) {
        let mut pedidos = self.pedidos.lock().unwrap();
        pedidos.retain(|nome, (acao, quando)| {
            let Some(m) = maquinas.iter_mut().find(|m| m.nome == *nome) else {
                return false;
            };
            let Some((estado, aviso)) = andamento(*acao, quando.elapsed(), m.estado) else {
                return false;
            };
            m.estado = estado;
            m.aviso = Some(aviso.into());
            true
        });
    }

    /// As máquinas do Bunker que o libvirt conhece, em ordem de nome.
    async fn existentes(&self) -> Result<Vec<MaquinaVirtual>, ErroMaquina> {
        let todas = self.maquinas.virsh(&["list", "--all", "--name"]).await?;
        let nomes: Vec<Nome> = todas
            .lines()
            .filter_map(|l| Nome::novo(l.trim().strip_prefix(PREFIXO)?).ok())
            .collect();
        if nomes.is_empty() {
            return Ok(Vec::new());
        }
        let com_servidor = self
            .maquinas
            .virsh(&["list", "--all", "--autostart", "--name"])
            .await?;
        let estados = estados(&self.maquinas.virsh(&["domstats", "--state"]).await?);
        let mut lista = Vec::new();
        for nome in nomes {
            let no_libvirt = nome.no_libvirt();
            // Pode ter sido removida, por fora, entre um comando e outro.
            let Ok(xml) = self.maquinas.virsh(&["dumpxml", &no_libvirt]).await else {
                continue;
            };
            lista.push(MaquinaVirtual {
                sistema: entre(&xml, "<title>", "</title>").unwrap_or("").into(),
                memoria_gb: memoria_em_gb(&xml),
                processadores: conteudo(&xml, "vcpu")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0),
                disco_gb: entre(&xml, "<description>", " GB")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0),
                disco_ocupado: ocupado(&self.disco_de(&nome)),
                estado: estados
                    .get(&no_libvirt)
                    .copied()
                    .unwrap_or(EstadoDaMaquina::Desconhecido),
                aviso: None,
                teclado: teclado(&xml),
                liga_com_servidor: com_servidor.lines().any(|l| l.trim() == no_libvirt),
                nome: nome.0,
            });
        }
        lista.sort_by(|a, b| a.nome.cmp(&b.nome));
        Ok(lista)
    }

    async fn achar(
        &self,
        nome: &Nome,
    ) -> Result<(MaquinaVirtual, Vec<MaquinaVirtual>), ErroMaquina> {
        let todas = self.existentes().await?;
        let esta = todas
            .iter()
            .find(|m| m.nome == nome.0)
            .cloned()
            .ok_or(ErroMaquina::NaoExiste)?;
        Ok((esta, todas))
    }

    /// Sem KVM, rede ou regra de isolamento, máquina nenhuma liga.
    async fn exigir_servidor_pronto(&self) -> Result<(), ErroMaquina> {
        match self.maquinas.conferir().await.faltas.first() {
            None => Ok(()),
            Some(f) => Err(ErroMaquina::ServidorNaoPronto(f.texto().into())),
        }
    }

    /// Cria e liga. O sistema já tem de estar baixado e conferido.
    pub async fn criar(&self, pedido: NovaMaquina) -> Result<(), ErroMaquina> {
        let nome = Nome::novo(&pedido.nome)?;
        if let Some(p) = &pedido.preparo {
            preparo::conferir(p).map_err(ErroMaquina::Conta)?;
        }
        let _trava = self.trava.lock().await;
        self.exigir_servidor_pronto().await?;
        let (sistema, arquivo) = self
            .sistemas
            .para_instalar(&pedido.sistema)
            .ok_or_else(|| {
                ErroMaquina::NaoPode("baixe o sistema antes de criar a máquina".into())
            })?;
        if sistema.pronto != pedido.preparo.is_some() {
            return Err(ErroMaquina::Conta(if sistema.pronto {
                "escolha o usuário e a senha da máquina"
            } else {
                "com o instalador, o usuário e a senha são escolhidos na tela da máquina"
            }));
        }
        let todas = self.existentes().await?;
        if todas.iter().any(|m| m.nome == nome.0) {
            return Err(ErroMaquina::NaoPode(
                "já há uma máquina com esse nome".into(),
            ));
        }
        if self.disco_de(&nome).exists() {
            return Err(ErroMaquina::NaoPode(
                "há um disco guardado com esse nome; traga a máquina de volta, apague o disco ou escolha outro nome".into(),
            ));
        }
        let limites = limites(&self.servidor()?, &todas);
        conferir_tamanhos(&pedido, &limites)?;
        cabe_na_memoria(pedido.memoria_gb, limites.memoria_gb, &ligadas(&todas))?;

        let pasta = self.pasta_de(&nome);
        std::fs::create_dir_all(&pasta)?;
        for p in [&self.pasta, &pasta] {
            abrir_passagem(p)?;
        }
        if let Err(e) = self.definir_nova(&nome, &pedido, sistema, &arquivo).await {
            // Nada existia com este nome: a pasta é toda desta tentativa.
            let _ = std::fs::remove_dir_all(&pasta);
            return Err(e);
        }
        self.maquinas
            .virsh_demorado(&["start", &nome.no_libvirt()])
            .await
            .map_err(|e| {
                let motivo = ErroMaquina::from(e);
                ErroMaquina::Libvirt(format!("a máquina foi criada, mas não ligou: {motivo}"))
            })?;
        Ok(())
    }

    async fn definir_nova(
        &self,
        nome: &Nome,
        pedido: &NovaMaquina,
        sistema: &Sistema,
        arquivo: &Path,
    ) -> Result<(), ErroMaquina> {
        let disco = self.disco_de(nome);
        let tamanho = format!("{}G", pedido.disco_gb);
        let iso = if let Some(p) = &pedido.preparo {
            // O disco nasce como cópia do sistema pronto e cresce até o pedido;
            // na primeira vez que liga, o sistema passa a usar o disco todo.
            let (de, para) = (arquivo.to_path_buf(), disco.clone());
            tokio::task::spawn_blocking(move || std::fs::copy(de, para))
                .await
                .map_err(|e| ErroMaquina::Pasta(e.to_string()))??;
            let args = ["resize", "-q", &disco.to_string_lossy(), &tamanho];
            self.maquinas.rodar("qemu-img", &args).await?;
            self.gravar_preparo(nome, p, &sistema.janelas).await?;
            self.preparo_de(nome)
        } else {
            let disco = disco.to_string_lossy();
            let args = ["create", "-q", "-f", "qcow2", &disco, &tamanho];
            self.maquinas.rodar("qemu-img", &args).await?;
            arquivo.to_path_buf()
        };
        let mut xml = descrever(nome, pedido, &sistema.rotulo(), &disco, &iso);
        if pedido.preparo.is_some() {
            let com = format!("{}  </devices>", serie(&self.serie_de(nome)));
            xml = xml.replacen("  </devices>", &com, 1);
        }
        self.definir(nome, &xml).await
    }

    /// O disco pequeno que o cloud-init, dentro da máquina, lê na primeira vez
    /// que ela liga. Leva a senha embaralhada, como o próprio Linux a guarda.
    async fn gravar_preparo(
        &self,
        nome: &Nome,
        p: &Preparo,
        janelas: &[String],
    ) -> Result<(), ErroMaquina> {
        let pasta = self.pasta_de(nome);
        let (conta, sobre) = (pasta.join("user-data"), pasta.join("meta-data"));
        let (p, janelas, texto) = (p.clone(), janelas.to_vec(), nome.0.clone());
        // Embaralhar é lento de propósito.
        let dados = tokio::task::spawn_blocking(move || preparo::descrever(&texto, &p, &janelas))
            .await
            .map_err(|e| ErroMaquina::Pasta(e.to_string()))?;
        std::fs::write(&conta, dados)?;
        std::fs::write(&sobre, format!("instance-id: {}\n", nome.no_libvirt()))?;
        let iso = self.preparo_de(nome);
        let args = [
            "-as",
            "genisoimage",
            "-quiet",
            "-output",
            &iso.to_string_lossy(),
            "-volid",
            "cidata",
            "-joliet",
            "-rock",
            &conta.to_string_lossy(),
            &sobre.to_string_lossy(),
        ];
        let feito = self.maquinas.rodar("xorriso", &args).await;
        std::fs::remove_file(conta)?;
        std::fs::remove_file(sobre)?;
        feito?;
        Ok(())
    }

    async fn definir(&self, nome: &Nome, xml: &str) -> Result<(), ErroMaquina> {
        let arquivo = self.xml_de(nome);
        std::fs::write(&arquivo, xml)?;
        self.maquinas
            .virsh(&["define", &arquivo.to_string_lossy()])
            .await?;
        Ok(())
    }

    pub async fn agir(&self, nome: &str, acao: Acao) -> Result<(), ErroMaquina> {
        let nome = Nome::novo(nome)?;
        let _trava = self.trava.lock().await;
        let (esta, todas) = self.achar(&nome).await?;
        if ja_atendido(acao, esta.estado) {
            return Ok(());
        }
        let limite = || Ok::<_, ErroMaquina>(limites(&self.servidor()?, &todas).memoria_gb);
        let comando: &[&str] = match acao {
            Acao::Ligar => {
                self.exigir_servidor_pronto().await?;
                cabe_na_memoria(esta.memoria_gb, limite()?, &ligadas(&todas))?;
                self.garantir_terminal(&nome).await?;
                &["start"]
            }
            Acao::Desligar => &["shutdown"],
            Acao::Forcar => &["destroy"],
            Acao::Reiniciar => &["reboot"],
            Acao::Continuar => &["resume"],
            Acao::LigarComServidor => {
                // Ao ligar o servidor, quem as liga é o libvirt, sem conferir
                // a memória: a conta tem de fechar aqui.
                let outras: Vec<_> = todas
                    .iter()
                    .filter(|m| m.liga_com_servidor && m.nome != esta.nome)
                    .collect();
                cabe_na_memoria(esta.memoria_gb, limite()?, &outras)?;
                &["autostart"]
            }
            Acao::NaoLigarComServidor => &["autostart", "--disable"],
        };
        let no_libvirt = nome.no_libvirt();
        let mut args = comando.to_vec();
        args.push(&no_libvirt);
        if let Err(e) = self.maquinas.virsh_demorado(&args).await {
            // Ela pode ter desligado sozinha entre a pergunta e o comando.
            let (agora, _) = self.achar(&nome).await?;
            if !ja_atendido(acao, agora.estado) {
                return Err(e.into());
            }
        }
        let mut pedidos = self.pedidos.lock().unwrap();
        match acao {
            Acao::Desligar | Acao::Reiniciar => {
                pedidos.insert(nome.0, (acao, Instant::now()));
            }
            Acao::Ligar | Acao::Forcar => {
                pedidos.remove(&nome.0);
            }
            _ => {}
        }
        Ok(())
    }

    /// Máquina preparada antes de o terminal existir ganha a porta serial na
    /// próxima vez que liga. O sistema de dentro já sabe usá-la.
    async fn garantir_terminal(&self, nome: &Nome) -> Result<(), ErroMaquina> {
        let xml = self
            .maquinas
            .virsh(&["dumpxml", &nome.no_libvirt()])
            .await?;
        if teclado(&xml).is_none() || xml.contains(SERIE) {
            return Ok(());
        }
        let com = xml.replacen(
            "</devices>",
            &format!("{}</devices>", serie(&self.serie_de(nome))),
            1,
        );
        self.definir(nome, &com).await
    }

    /// Onde o QEMU atende a porta serial. Só há terminal em sistema que o
    /// Bunker preparou: num instalado à mão, ninguém atende do outro lado.
    pub async fn soquete_do_terminal(&self, nome: &str) -> Result<PathBuf, ErroMaquina> {
        let nome = Nome::novo(nome)?;
        let xml = self.xml_ligada(&nome).await?;
        if teclado(&xml).is_none() {
            return Err(ErroMaquina::NaoPode(
                "essa máquina foi instalada à mão e não tem terminal; use a tela".into(),
            ));
        }
        if !xml.contains(SERIE) {
            return Err(ErroMaquina::NaoPode(
                "para ganhar o terminal, desligue a máquina e ligue de novo".into(),
            ));
        }
        Ok(self.serie_de(&nome))
    }

    async fn xml_ligada(&self, nome: &Nome) -> Result<String, ErroMaquina> {
        let (esta, _) = self.achar(nome).await?;
        if esta.estado == EstadoDaMaquina::Desligada {
            return Err(ErroMaquina::NaoPode("a máquina está desligada".into()));
        }
        Ok(self
            .maquinas
            .virsh(&["dumpxml", &nome.no_libvirt()])
            .await?)
    }

    /// Onde o QEMU atende a tela desta máquina. O caminho vem do libvirt.
    pub async fn soquete_da_tela(&self, nome: &str) -> Result<PathBuf, ErroMaquina> {
        let nome = Nome::novo(nome)?;
        let xml = self.xml_ligada(&nome).await?;
        entre(&xml, "<graphics type='vnc' socket='", "'")
            .map(PathBuf::from)
            .ok_or_else(|| ErroMaquina::NaoPode("essa máquina não tem tela".into()))
    }

    /// Tira a máquina do libvirt. O disco fica, com o XML ao lado, para ela
    /// poder voltar; só some com o nome escrito em `apagar_disco_de`.
    pub async fn remover(
        &self,
        nome: &str,
        apagar_disco_de: Option<&str>,
    ) -> Result<(), ErroMaquina> {
        let nome = Nome::novo(nome)?;
        if apagar_disco_de.is_some_and(|d| d != nome.0) {
            return Err(ErroMaquina::NomeNaoConfere);
        }
        let _trava = self.trava.lock().await;
        let (esta, _) = self.achar(&nome).await?;
        if esta.estado != EstadoDaMaquina::Desligada {
            return Err(ErroMaquina::NaoPode(
                "desligue a máquina antes de remover".into(),
            ));
        }
        let no_libvirt = nome.no_libvirt();
        if apagar_disco_de.is_none() && self.pasta_de(&nome).is_dir() {
            let xml = self
                .maquinas
                .virsh(&["dumpxml", "--inactive", &no_libvirt])
                .await?;
            std::fs::write(self.xml_de(&nome), xml)?;
        }
        self.maquinas.virsh(&["undefine", &no_libvirt]).await?;
        if apagar_disco_de.is_some() {
            self.apagar_pasta(&nome)?;
        }
        Ok(())
    }

    /// Uma sobra só existe se o libvirt não conhece mais a máquina.
    async fn exigir_sobra(&self, nome: &Nome) -> Result<(), ErroMaquina> {
        if self.existentes().await?.iter().any(|m| m.nome == nome.0) {
            return Err(ErroMaquina::NaoPode("essa máquina ainda existe".into()));
        }
        if !self.disco_de(nome).exists() {
            return Err(ErroMaquina::NaoExiste);
        }
        Ok(())
    }

    /// Refaz, desligada, a máquina que foi removida sem apagar o disco.
    pub async fn trazer_de_volta(&self, nome: &str) -> Result<(), ErroMaquina> {
        let nome = Nome::novo(nome)?;
        let _trava = self.trava.lock().await;
        self.exigir_sobra(&nome).await?;
        let xml = std::fs::read_to_string(self.xml_de(&nome))?;
        self.definir(&nome, &xml).await
    }

    pub async fn apagar_sobra(&self, nome: &str, digitado: &str) -> Result<(), ErroMaquina> {
        let nome = Nome::novo(nome)?;
        if digitado != nome.0 {
            return Err(ErroMaquina::NomeNaoConfere);
        }
        let _trava = self.trava.lock().await;
        self.exigir_sobra(&nome).await?;
        self.apagar_pasta(&nome)
    }

    fn apagar_pasta(&self, nome: &Nome) -> Result<(), ErroMaquina> {
        match std::fs::remove_dir_all(self.pasta_de(nome)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

/// Qualquer estado que não seja "desligada" segura a memória.
fn ligadas(todas: &[MaquinaVirtual]) -> Vec<&MaquinaVirtual> {
    todas
        .iter()
        .filter(|m| m.estado != EstadoDaMaquina::Desligada)
        .collect()
}

fn cabe_na_memoria(
    pedida: u32,
    limite: u32,
    outras: &[&MaquinaVirtual],
) -> Result<(), ErroMaquina> {
    let em_uso: u32 = outras.iter().map(|m| m.memoria_gb).sum();
    if pedida + em_uso <= limite {
        return Ok(());
    }
    Err(ErroMaquina::ForaDoLimite(format!(
        "não há memória: as máquinas podem usar {limite} GB ao todo, {em_uso} GB já têm dono e esta pede {pedida} GB"
    )))
}

/// O máximo de cada coisa, com 2 GB de memória e de disco para o servidor.
/// Os discos crescem com o uso, então o que já foi prometido às outras
/// máquinas e ainda não foi ocupado também conta.
fn limites(s: &Servidor, todas: &[MaquinaVirtual]) -> LimitesDasMaquinas {
    let prometido: u64 = todas
        .iter()
        .map(|m| (u64::from(m.disco_gb) * GB).saturating_sub(m.disco_ocupado))
        .sum();
    let disco = s.disco_livre.saturating_sub(prometido + RESERVA) / GB;
    LimitesDasMaquinas {
        memoria_gb: (s.memoria.saturating_sub(RESERVA) / GB) as u32,
        processadores: s.processadores,
        disco_minimo_gb: DISCO_MINIMO_GB,
        disco_gb: disco as u32,
    }
}

fn conferir_tamanhos(p: &NovaMaquina, l: &LimitesDasMaquinas) -> Result<(), ErroMaquina> {
    let fora = |t: String| Err(ErroMaquina::ForaDoLimite(t));
    if !(1..=l.memoria_gb).contains(&p.memoria_gb) {
        return fora(format!("a memória pode ir de 1 a {} GB", l.memoria_gb));
    }
    if !(1..=l.processadores).contains(&p.processadores) {
        return fora(format!(
            "os processadores podem ir de 1 a {}",
            l.processadores
        ));
    }
    if l.disco_gb < DISCO_MINIMO_GB {
        return fora(format!(
            "não há disco: uma máquina pede pelo menos {DISCO_MINIMO_GB} GB, e só {} GB podem ser usados",
            l.disco_gb
        ));
    }
    if p.preparo.as_ref().is_some_and(|p| p.janelas)
        && (p.memoria_gb < MEMORIA_COM_JANELAS_GB || p.disco_gb < DISCO_COM_JANELAS_GB)
    {
        return fora(format!(
            "com área de trabalho, a máquina precisa de pelo menos {MEMORIA_COM_JANELAS_GB} GB de memória e {DISCO_COM_JANELAS_GB} GB de disco"
        ));
    }
    if !(DISCO_MINIMO_GB..=l.disco_gb).contains(&p.disco_gb) {
        return fora(format!(
            "o disco pode ir de {DISCO_MINIMO_GB} a {} GB",
            l.disco_gb
        ));
    }
    Ok(())
}

/// Os caminhos vêm da configuração do Bunker, não da página; mesmo assim, um
/// `'` ou `<` neles não pode virar outra coisa no XML.
fn escapar(texto: &str) -> String {
    texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;")
}

/// O XML da máquina. Função pura: do dono só entram um nome já conferido e
/// números.
fn descrever(nome: &Nome, p: &NovaMaquina, sistema: &str, disco: &Path, iso: &Path) -> String {
    let (disco, iso) = (
        escapar(&disco.to_string_lossy()),
        escapar(&iso.to_string_lossy()),
    );
    format!(
        "<domain type='kvm'>
  <name>{nome}</name>
  <title>{sistema}</title>
  <description>{disco_gb} GB de disco. Criada pelo Bunker: mude por ele.</description>
{preparo}  <memory unit='KiB'>{memoria}</memory>
  <vcpu>{processadores}</vcpu>
  <os><type arch='x86_64' machine='q35'>hvm</type></os>
  <features><acpi/><apic/></features>
  <cpu mode='host-passthrough'/>
  <clock offset='utc'/>
  <on_crash>destroy</on_crash>
  <devices>
    <disk type='file' device='disk'>
      <driver name='qemu' type='qcow2' discard='unmap'/>
      <source file='{disco}'/>
      <target dev='vda' bus='virtio'/>
      <boot order='1'/>
    </disk>
    <disk type='file' device='cdrom'>
      <driver name='qemu' type='raw'/>
      <source file='{iso}' startupPolicy='optional'/>
      <target dev='sda' bus='sata'/>
      <readonly/>
      <boot order='2'/>
    </disk>
    <interface type='network'>
      <source network='{rede}'/>
      <model type='virtio'/>
      <port isolated='yes'/>
    </interface>
    <channel type='unix'><target type='virtio' name='org.qemu.guest_agent.0'/></channel>
    <input type='tablet' bus='usb'/>
    <graphics type='vnc'><listen type='socket'/></graphics>
    <video><model type='virtio'/></video>
    <rng model='virtio'><backend model='random'>/dev/urandom</backend></rng>
  </devices>
</domain>
",
        nome = nome.no_libvirt(),
        sistema = escapar(sistema),
        disco_gb = p.disco_gb,
        memoria = u64::from(p.memoria_gb) * (GB / 1024),
        processadores = p.processadores,
        preparo = p
            .preparo
            .as_ref()
            .map_or(String::new(), |p| marca_do_preparo(p.teclado)),
        rede = super::REDE,
    )
}

fn serie(soquete: &Path) -> String {
    format!(
        "    <serial type='unix'><source mode='bind' path='{}'/></serial>\n",
        escapar(&soquete.to_string_lossy())
    )
}

/// Guardada pelo libvirt junto da máquina: a tela precisa saber o teclado.
fn marca_do_preparo(teclado: Teclado) -> String {
    let teclado = match teclado {
        Teclado::Abnt2 => "abnt2",
        Teclado::Americano => "americano",
    };
    format!(
        "  <metadata><bunker:preparo xmlns:bunker='https://github.com/samueldutradasilva/bunker' teclado='{teclado}'/></metadata>\n"
    )
}

/// O libvirt troca as aspas da marca ao guardar.
fn teclado(xml: &str) -> Option<Teclado> {
    let marca = entre(xml, "<bunker:preparo", ">")?;
    let valor = marca.split_once("teclado=")?.1;
    match valor.trim_matches(['\'', '"', '/']) {
        "abnt2" => Some(Teclado::Abnt2),
        "americano" => Some(Teclado::Americano),
        _ => None,
    }
}

fn entre<'a>(texto: &'a str, inicio: &str, fim: &str) -> Option<&'a str> {
    let resto = &texto[texto.find(inicio)? + inicio.len()..];
    Some(&resto[..resto.find(fim)?])
}

/// O texto de `<marca …>texto</marca>`, com ou sem atributos.
fn conteudo<'a>(xml: &'a str, marca: &str) -> Option<&'a str> {
    entre(xml, &format!("<{marca}"), &format!("</{marca}>"))?
        .split_once('>')
        .map(|(_, t)| t.trim())
}

/// O libvirt devolve sempre em KiB. Arredonda para cima, para a conta da
/// memória nunca ficar menor que a verdade.
fn memoria_em_gb(xml: &str) -> u32 {
    conteudo(xml, "memory")
        .and_then(|m| m.parse::<u64>().ok())
        .map_or(0, |kib| (kib * 1024).div_ceil(GB) as u32)
}

/// Lê `virsh domstats --state`: um bloco por máquina, com `state.state=N`.
/// Pedir o que já aconteceu não é erro.
fn ja_atendido(acao: Acao, estado: EstadoDaMaquina) -> bool {
    match acao {
        Acao::Desligar | Acao::Forcar => estado == EstadoDaMaquina::Desligada,
        Acao::Ligar => estado == EstadoDaMaquina::Ligada,
        _ => false,
    }
}

/// O que dizer de um pedido feito há `passou`. `None`: não há mais o que dizer.
fn andamento(
    acao: Acao,
    passou: Duration,
    estado: EstadoDaMaquina,
) -> Option<(EstadoDaMaquina, &'static str)> {
    use EstadoDaMaquina::{Desligando, Ligada};
    if !matches!(estado, Ligada | Desligando) {
        return None;
    }
    match acao {
        Acao::Desligar if passou < PACIENCIA => Some((
            Desligando,
            "Pedi para a máquina desligar. Pode levar um minuto.",
        )),
        Acao::Desligar if passou < 10 * PACIENCIA => Some((
            estado,
            "A máquina ainda não desligou. Abra a tela dela: pode haver uma pergunta à espera. Se não houver, use Forçar desligamento.",
        )),
        Acao::Reiniciar if passou < PACIENCIA / 2 => Some((
            estado,
            "Pedi para a máquina reiniciar. A tela volta em instantes.",
        )),
        _ => None,
    }
}

fn estados(texto: &str) -> BTreeMap<String, EstadoDaMaquina> {
    let mut lidos = BTreeMap::new();
    let mut atual = None;
    for linha in texto.lines().map(str::trim) {
        if let Some(nome) = linha.strip_prefix("Domain: '") {
            atual = Some(nome.trim_end_matches('\'').to_string());
        } else if let (Some(nome), Some(n)) = (&atual, linha.strip_prefix("state.state=")) {
            // Os números são de virDomainState, na documentação do libvirt.
            let estado = match n {
                "1" | "2" => EstadoDaMaquina::Ligada,
                "3" | "7" => EstadoDaMaquina::Pausada,
                "4" => EstadoDaMaquina::Desligando,
                "5" | "6" => EstadoDaMaquina::Desligada,
                _ => EstadoDaMaquina::Desconhecido,
            };
            lidos.insert(nome.clone(), estado);
        }
    }
    lidos
}

/// O que o disco ocupa de verdade, não o tamanho que ele pode chegar a ter.
fn ocupado(disco: &Path) -> u64 {
    std::fs::metadata(disco).map_or(0, |m| m.blocks() * 512)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nome_que_viraria_caminho_opcao_ou_xml_e_recusado() {
        for bom in ["a", "debian-13", "x2"] {
            assert!(Nome::novo(bom).is_ok(), "{bom}");
        }
        let longo = "a".repeat(31);
        for ruim in [
            "", "-a", "--all", "1a", "A", "ç", "a b", "a/b", "..", "a.b", "a_b", "a'b", "a<b",
            "a&b", "a\n", "a\0", &longo,
        ] {
            assert_eq!(Nome::novo(ruim), Err(ErroMaquina::NomeInvalido), "{ruim:?}");
        }
    }

    #[test]
    fn o_xml_tem_o_isolamento_e_nao_deixa_texto_escapar() {
        let pedido = NovaMaquina {
            nome: "teste".into(),
            sistema: "debian".into(),
            memoria_gb: 2,
            processadores: 3,
            disco_gb: 20,
            preparo: None,
        };
        let xml = descrever(
            &Nome::novo("teste").unwrap(),
            &pedido,
            "Debian <13> & 'cia'",
            Path::new("/d'ados/disco.qcow2"),
            Path::new("/x/<iso>"),
        );
        assert!(xml.contains("<port isolated='yes'/>"));
        assert!(xml.contains("<source network='bunker'/>"));
        assert!(xml.contains("<listen type='socket'/>"), "VNC sem porta");
        assert!(xml.contains("Debian &lt;13&gt; &amp; &apos;cia&apos;"));
        assert!(xml.contains("file='/d&apos;ados/disco.qcow2'"));
        assert!(xml.contains("file='/x/&lt;iso&gt;'"));
        // O que se escreve é o que se lê de volta.
        assert_eq!(memoria_em_gb(&xml), 2);
        assert_eq!(conteudo(&xml, "vcpu"), Some("3"));
        assert_eq!(entre(&xml, "<description>", " GB"), Some("20"));
    }

    #[test]
    fn conta_do_pedido_ate_a_maquina_atender() {
        use EstadoDaMaquina::*;
        let s = Duration::from_secs;
        let estado = |a, passou, e| andamento(a, passou, e).map(|(e, _)| e);
        assert_eq!(estado(Acao::Desligar, s(1), Ligada), Some(Desligando));
        assert_eq!(estado(Acao::Desligar, s(61), Ligada), Some(Ligada));
        assert_eq!(estado(Acao::Desligar, s(601), Ligada), None);
        assert_eq!(estado(Acao::Desligar, s(1), Desligada), None);
        assert_eq!(estado(Acao::Reiniciar, s(1), Ligada), Some(Ligada));
        assert_eq!(estado(Acao::Reiniciar, s(31), Ligada), None);
        let depois = andamento(Acao::Desligar, s(61), Ligada).unwrap().1;
        assert!(depois.contains("Forçar desligamento"));
    }

    #[test]
    fn le_o_teclado_com_qualquer_aspa() {
        for t in [Teclado::Abnt2, Teclado::Americano] {
            let marca = marca_do_preparo(t);
            assert_eq!(teclado(&marca), Some(t));
            assert_eq!(teclado(&marca.replace('\'', "\"")), Some(t));
        }
        assert_eq!(teclado("<domain/>"), None);
    }

    #[test]
    fn le_a_resposta_do_libvirt() {
        let e = estados(
            "Domain: 'bunker-a'\n  state.state=1\n  state.reason=1\n\nDomain: 'outra'\n  state.state=5\n\nDomain: 'bunker-b'\n  state.state=3\n",
        );
        assert_eq!(e["bunker-a"], EstadoDaMaquina::Ligada);
        assert_eq!(e["outra"], EstadoDaMaquina::Desligada);
        assert_eq!(e["bunker-b"], EstadoDaMaquina::Pausada);
        assert_eq!(
            conteudo("<vcpu placement='static'>4</vcpu>", "vcpu"),
            Some("4")
        );
        assert_eq!(memoria_em_gb("<memory unit='KiB'>1048577</memory>"), 2);
    }
}
