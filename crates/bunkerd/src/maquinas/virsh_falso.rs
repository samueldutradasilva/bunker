//! Para testes e para a interface de mentira: um `virsh` que lembra das
//! máquinas, só com os comandos que o Bunker usa.

use crate::apps::executor::{Comando, Executor, Futuro, Saida};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Clone)]
pub struct MaquinaFalsa {
    pub xml: String,
    /// O número de `state.state`: 1 ligada, 3 pausada, 5 desligada.
    pub estado: u8,
    pub com_servidor: bool,
}

#[derive(Default)]
pub struct VirshFalso {
    pub maquinas: Mutex<BTreeMap<String, MaquinaFalsa>>,
    pub historico: Mutex<Vec<String>>,
    /// Quantas vezes a rede `bunker` ainda aparece desligada.
    pub sem_rede: Mutex<u32>,
    /// Comandos que contenham este trecho falham.
    pub falhar_quando: Mutex<Option<String>>,
    /// O socket da tela das máquinas ligadas.
    pub tela: Mutex<Option<String>>,
    /// `shutdown` não desliga, como um sistema que ignora o pedido.
    pub teimosa: Mutex<bool>,
}

impl VirshFalso {
    pub fn por(&self, nome: &str, xml: &str, estado: u8) {
        self.maquinas.lock().unwrap().insert(
            nome.into(),
            MaquinaFalsa {
                xml: xml.into(),
                estado,
                com_servidor: false,
            },
        );
    }

    fn responder(&self, args: &[&str]) -> Result<String, String> {
        let mut maquinas = self.maquinas.lock().unwrap();
        let nome = args.last().copied().unwrap_or_default();
        match args {
            ["net-list", "--name"] => {
                let mut faltam = self.sem_rede.lock().unwrap();
                if *faltam > 0 {
                    *faltam -= 1;
                    return Ok("default\n".into());
                }
                return Ok("bunker\n".into());
            }
            ["net-dumpxml", "bunker"] => return Ok("<bridge name='bunker0'/>".into()),
            ["list", "--all", resto @ ..] => {
                let so_as_que_ligam = resto.contains(&"--autostart");
                return Ok(maquinas
                    .iter()
                    .filter(|(_, m)| m.com_servidor || !so_as_que_ligam)
                    .map(|(n, _)| format!("{n}\n"))
                    .collect());
            }
            ["domstats", "--state"] => {
                return Ok(maquinas
                    .iter()
                    .map(|(n, m)| format!("Domain: '{n}'\n  state.state={}\n\n", m.estado))
                    .collect());
            }
            ["define", arquivo] => {
                let xml = std::fs::read_to_string(arquivo).map_err(|e| e.to_string())?;
                let nome = xml.split("<name>").nth(1).unwrap();
                let nome = nome.split("</name>").next().unwrap().to_string();
                let nova = MaquinaFalsa {
                    xml,
                    estado: 5,
                    com_servidor: false,
                };
                maquinas.insert(nome, nova);
                return Ok(String::new());
            }
            _ => {}
        }
        let m = maquinas
            .get_mut(nome)
            .ok_or_else(|| format!("error: failed to get domain '{nome}'"))?;
        match args[0] {
            "dumpxml" => {
                let tela = self.tela.lock().unwrap().clone().filter(|_| m.estado != 5);
                return Ok(match tela {
                    Some(t) => m.xml.replace(
                        "<graphics type='vnc'>",
                        &format!("<graphics type='vnc' socket='{t}'>"),
                    ),
                    None => m.xml.clone(),
                });
            }
            "undefine" => {
                maquinas.remove(nome);
            }
            "shutdown" | "destroy" if m.estado == 5 => {
                return Err("error: domain is not running".into());
            }
            "start" => m.estado = 1,
            "shutdown" if *self.teimosa.lock().unwrap() => {}
            "shutdown" | "destroy" => m.estado = 5,
            "resume" => m.estado = 1,
            "reboot" => {}
            "autostart" => m.com_servidor = !args.contains(&"--disable"),
            outro => panic!("o virsh de mentira não conhece {outro}"),
        }
        Ok(String::new())
    }
}

impl Executor for VirshFalso {
    fn executar(&self, c: Comando) -> Futuro<'_, std::io::Result<Saida>> {
        let linha = format!("{} {}", c.programa, c.args.join(" "));
        let falhar = self.falhar_quando.lock().unwrap().clone();
        let resposta = if falhar.is_some_and(|t| linha.contains(&t)) {
            Err("erro simulado pelo teste".to_string())
        } else if c.programa == "qemu-img" {
            let disco = &c.args[c.args.len() - 2];
            std::fs::write(disco, "disco de mentira")
                .map_or_else(|e| Err(e.to_string()), |()| Ok(String::new()))
        } else if c.programa == "xorriso" {
            // O "ISO" é o próprio user-data, para o teste poder ler.
            let saida = c.args.iter().position(|a| a == "-output").unwrap() + 1;
            let conta = &c.args[c.args.len() - 2];
            std::fs::copy(conta, &c.args[saida])
                .map_or_else(|e| Err(e.to_string()), |_| Ok(String::new()))
        } else {
            let args: Vec<&str> = c.args.iter().map(String::as_str).collect();
            assert_eq!(args[..3], ["-q", "-c", "qemu:///system"]);
            self.responder(&args[3..])
        };
        self.historico.lock().unwrap().push(linha);
        Box::pin(async move {
            Ok(Saida {
                sucesso: resposta.is_ok(),
                stdout: resposta.clone().unwrap_or_default(),
                stderr: resposta.err().unwrap_or_default(),
            })
        })
    }
}
