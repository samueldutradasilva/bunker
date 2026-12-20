//! O "porteiro": decide se um manifesto é seguro para instalar.
//!
//! Controlar o Docker equivale a ser administrador do servidor (decisão
//! 0004). Por isso tratamos todo manifesto como não confiável, mesmo os do
//! nosso catálogo, e recusamos tudo o que daria a um app poder sobre o
//! servidor inteiro.
//!
//! A estratégia é de **lista de permitidos**: só chaves conhecidas, só
//! montagens `./...`, só portas em `127.0.0.1`, só `network_mode: host` com
//! permissão declarada. O que não está na lista é recusado.
//!
//! Esta função é pura: recebe o manifesto já lido e devolve a lista de
//! violações. Links simbólicos dentro da pasta de dados só existem na hora
//! da instalação, então essa checagem fica no instalador (T03).

use crate::manifesto::{Manifesto, Permissao};
use std::fmt;
use yaml_serde::Value;

/// Um motivo para recusar o manifesto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violacao {
    IdInvalido(String),
    ComposeSemServicos,
    /// YAML com âncora de mesclagem (`<<`) ou tag (`!reset`, `!override`):
    /// o Docker interpreta, mas o validador não enxergaria o resultado.
    YamlNaoSuportado(String),
    ChaveProibida {
        onde: String,
        chave: String,
    },
    ChaveDesconhecidaNoTopo(String),
    VolumeForaDaPasta {
        servico: String,
        origem: String,
    },
    SocketDoDocker {
        servico: String,
        origem: String,
    },
    RedeDoHostSemPermissao {
        servico: String,
    },
    ModoDeRedeProibido {
        servico: String,
        modo: String,
    },
    PortaExposta {
        servico: String,
        porta: String,
    },
    PortaWebNaoPublicada(u16),
    FormatoInvalido {
        onde: String,
        detalhe: String,
    },
}

impl fmt::Display for Violacao {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IdInvalido(id) => write!(
                f,
                "id \"{id}\" inválido: use só letras minúsculas, números e hífen (até 40)"
            ),
            Self::ComposeSemServicos => write!(f, "o compose não define nenhum serviço"),
            Self::YamlNaoSuportado(o) => write!(
                f,
                "{o}: âncoras de mesclagem (<<) e tags (!...) não são aceitas"
            ),
            Self::ChaveProibida { onde, chave } => {
                write!(f, "{onde}: a chave \"{chave}\" não é permitida")
            }
            Self::ChaveDesconhecidaNoTopo(c) => {
                write!(f, "chave \"{c}\" não é permitida no topo do compose")
            }
            Self::VolumeForaDaPasta { servico, origem } => write!(
                f,
                "serviço {servico}: o volume \"{origem}\" precisa ser uma subpasta da pasta do app (./...)"
            ),
            Self::SocketDoDocker { servico, origem } => write!(
                f,
                "serviço {servico}: acesso ao Docker (\"{origem}\") daria controle total do servidor"
            ),
            Self::RedeDoHostSemPermissao { servico } => write!(
                f,
                "serviço {servico}: usa a rede do host sem declarar a permissão rede-do-host"
            ),
            Self::ModoDeRedeProibido { servico, modo } => {
                write!(
                    f,
                    "serviço {servico}: network_mode \"{modo}\" não é permitido"
                )
            }
            Self::PortaExposta { servico, porta } => write!(
                f,
                "serviço {servico}: a porta \"{porta}\" precisa ser publicada só em 127.0.0.1"
            ),
            Self::PortaWebNaoPublicada(p) => write!(
                f,
                "a porta_web {p} não está publicada em 127.0.0.1 por nenhum serviço"
            ),
            Self::FormatoInvalido { onde, detalhe } => write!(f, "{onde}: {detalhe}"),
        }
    }
}

/// Chaves de serviço permitidas. Qualquer outra é recusada: uma lista de
/// proibidas sempre esquece alguma (`networks` com rede externa `host`,
/// `develop` lendo pastas do servidor, `deploy` reservando dispositivos...).
const CHAVES_PERMITIDAS_NO_SERVICO: &[&str] = &[
    "image",
    "restart",
    "environment",
    "ports",
    "expose",
    "volumes",
    "tmpfs",
    "network_mode",
    "command",
    "entrypoint",
    "working_dir",
    "user",
    "healthcheck",
    "depends_on",
    "stop_grace_period",
    "stop_signal",
    "init",
    "shm_size",
    "ulimits",
    "mem_limit",
    "cpus",
    "read_only",
    "cap_drop",
    "dns",
    "extra_hosts",
    "hostname",
    "tty",
    "stdin_open",
];

/// Chaves permitidas no topo do compose. Sem `networks`, `volumes`,
/// `secrets`, `configs` e `include`: todas apontam para fora do app.
const CHAVES_PERMITIDAS_NO_TOPO: &[&str] = &["name", "services"];

/// Valida um manifesto. Lista vazia = aceito.
pub fn validar(m: &Manifesto) -> Vec<Violacao> {
    let mut v = Vec::new();
    let meta = &m.metadados;

    if !id_valido(&meta.id) {
        v.push(Violacao::IdInvalido(meta.id.clone()));
    }

    validar_dono_e_segredos(meta, &mut v);
    procurar_yaml_nao_suportado(&m.compose, "compose", &mut v);

    let Some(topo) = m.compose.as_mapping() else {
        v.push(Violacao::FormatoInvalido {
            onde: "compose".into(),
            detalhe: "o arquivo precisa ser um mapa YAML".into(),
        });
        return v;
    };

    for chave in topo.keys() {
        let nome = texto_da_chave(chave);
        if !CHAVES_PERMITIDAS_NO_TOPO.contains(&nome.as_str()) {
            v.push(Violacao::ChaveDesconhecidaNoTopo(nome));
        }
    }

    let servicos = topo.get("services").and_then(Value::as_mapping);
    let Some(servicos) = servicos.filter(|s| !s.is_empty()) else {
        v.push(Violacao::ComposeSemServicos);
        return v;
    };

    let rede_do_host_permitida = meta.permissoes.contains(&Permissao::RedeDoHost);
    let mut usa_rede_do_host = false;
    let mut porta_web_publicada = false;

    for (nome, servico) in servicos {
        let nome = texto_da_chave(nome);
        for var in variaveis_do_servico(servico) {
            if meta.segredos.contains(&var) {
                v.push(Violacao::FormatoInvalido {
                    onde: format!("serviço {nome}"),
                    detalhe: format!(
                        "{var} é um segredo: o Bunker gera o valor, não escreva no environment"
                    ),
                });
            }
        }
        let Some(servico) = servico.as_mapping() else {
            v.push(Violacao::FormatoInvalido {
                onde: format!("serviço {nome}"),
                detalhe: "precisa ser um mapa".into(),
            });
            continue;
        };

        for chave in servico.keys() {
            let chave = texto_da_chave(chave);
            if !CHAVES_PERMITIDAS_NO_SERVICO.contains(&chave.as_str()) {
                v.push(Violacao::ChaveProibida {
                    onde: format!("serviço {nome}"),
                    chave,
                });
            }
        }

        if let Some(modo) = servico.get("network_mode") {
            match modo.as_str() {
                Some("host") => {
                    usa_rede_do_host = true;
                    if !rede_do_host_permitida {
                        v.push(Violacao::RedeDoHostSemPermissao {
                            servico: nome.clone(),
                        });
                    }
                }
                outro => v.push(Violacao::ModoDeRedeProibido {
                    servico: nome.clone(),
                    modo: outro.unwrap_or("?").into(),
                }),
            }
        }

        if let Some(volumes) = servico.get("volumes") {
            validar_volumes(&nome, volumes, &mut v);
        }

        if let Some(portas) = servico.get("ports") {
            let Some(portas) = portas.as_sequence() else {
                v.push(Violacao::FormatoInvalido {
                    onde: format!("serviço {nome}"),
                    detalhe: "ports precisa ser uma lista".into(),
                });
                continue;
            };
            for porta in portas {
                match porta_local(porta) {
                    Some(publicada) => {
                        if publicada == meta.porta_web {
                            porta_web_publicada = true;
                        }
                    }
                    None => v.push(Violacao::PortaExposta {
                        servico: nome.clone(),
                        porta: resumo(porta),
                    }),
                }
            }
        }
    }

    // Com a rede do host, o app atende direto na porta do servidor.
    if !porta_web_publicada && !usa_rede_do_host {
        v.push(Violacao::PortaWebNaoPublicada(meta.porta_web));
    }

    v
}

fn id_valido(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && !id.starts_with('-')
        && !id.ends_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn validar_volumes(servico: &str, volumes: &Value, v: &mut Vec<Violacao>) {
    let Some(lista) = volumes.as_sequence() else {
        v.push(Violacao::FormatoInvalido {
            onde: format!("serviço {servico}"),
            detalhe: "volumes precisa ser uma lista".into(),
        });
        return;
    };
    for volume in lista {
        let origem = match volume {
            // Forma curta: "origem:destino[:modo]".
            Value::String(s) => match s.split_once(':') {
                Some((origem, _)) => origem.to_string(),
                // Sem ":" o Compose cria um volume anônimo, gerenciado pelo
                // Docker fora da pasta do app (até "./x" vira isso).
                None => {
                    v.push(Violacao::VolumeForaDaPasta {
                        servico: servico.into(),
                        origem: s.clone(),
                    });
                    continue;
                }
            },
            // Forma longa: { type: bind, source: ..., target: ... }.
            Value::Mapping(m) => {
                let tipo = m.get("type").and_then(Value::as_str).unwrap_or("");
                let origem = m.get("source").and_then(Value::as_str);
                // tmpfs vive só na memória: aceito, desde que sem origem.
                if tipo == "tmpfs" && origem.is_none() {
                    continue;
                }
                origem.unwrap_or("").to_string()
            }
            outro => resumo(outro),
        };
        if origem.contains("docker.sock") || origem.contains("/run/docker") {
            v.push(Violacao::SocketDoDocker {
                servico: servico.into(),
                origem,
            });
        } else if !origem_dentro_da_pasta(&origem) {
            v.push(Violacao::VolumeForaDaPasta {
                servico: servico.into(),
                origem,
            });
        }
    }
}

/// Aceita só uma subpasta `./algo`, sem `..`, sem variáveis (`$`) e sem
/// `~`. A pasta inteira (`.`) é recusada: o app poderia escrever ali um
/// `.env`, que o `docker compose` lê e que mudaria a próxima execução.
fn origem_dentro_da_pasta(origem: &str) -> bool {
    let Some(resto) = origem.strip_prefix("./") else {
        return false;
    };
    let partes: Vec<&str> = resto
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    !partes.is_empty()
        && !origem.contains('$')
        && !origem.contains('~')
        && !origem.contains('\\')
        && partes.iter().all(|parte| *parte != "..")
}

/// Devolve a porta do servidor se ela estiver publicada só em 127.0.0.1.
fn porta_local(porta: &Value) -> Option<u16> {
    match porta {
        // "127.0.0.1:8080:80" ou "127.0.0.1:8080:80/tcp".
        Value::String(s) => {
            let resto = s.strip_prefix("127.0.0.1:")?;
            let (publicada, _) = resto.split_once(':')?;
            publicada.parse().ok()
        }
        // { host_ip: 127.0.0.1, published: 8080, target: 80 }
        Value::Mapping(m) => {
            if m.get("host_ip").and_then(Value::as_str) != Some("127.0.0.1") {
                return None;
            }
            match m.get("published")? {
                Value::Number(n) => n.as_u64().and_then(|n| u16::try_from(n).ok()),
                Value::String(s) => s.parse().ok(),
                _ => None,
            }
        }
        // Número solto ("80") publica em todas as interfaces.
        _ => None,
    }
}

fn procurar_yaml_nao_suportado(valor: &Value, onde: &str, v: &mut Vec<Violacao>) {
    match valor {
        Value::Tagged(_) => v.push(Violacao::YamlNaoSuportado(onde.into())),
        Value::Mapping(m) => {
            for (chave, filho) in m {
                let nome = texto_da_chave(chave);
                if nome == "<<" {
                    v.push(Violacao::YamlNaoSuportado(onde.into()));
                }
                procurar_yaml_nao_suportado(filho, &format!("{onde}.{nome}"), v);
            }
        }
        Value::Sequence(s) => {
            for filho in s {
                procurar_yaml_nao_suportado(filho, onde, v);
            }
        }
        _ => {}
    }
}

fn texto_da_chave(chave: &Value) -> String {
    match chave {
        Value::String(s) => s.clone(),
        outro => resumo(outro),
    }
}

fn resumo(valor: &Value) -> String {
    yaml_serde::to_string(valor)
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// Maior uid aceito em `dono_dos_dados`; 0 (root) nunca.
const MAIOR_UID: u32 = 65_534;

fn validar_dono_e_segredos(meta: &crate::manifesto::Metadados, v: &mut Vec<Violacao>) {
    if let Some(uid) = meta.dono_dos_dados {
        if uid == 0 || uid > MAIOR_UID {
            v.push(Violacao::FormatoInvalido {
                onde: "bunker.toml: dono_dos_dados".into(),
                detalhe: format!(
                    "{uid} não é aceito: use um uid de 1 a {MAIOR_UID} (nunca 0, o root)"
                ),
            });
        }
    }
    let mut vistos = std::collections::HashSet::new();
    for nome in &meta.segredos {
        if !nome_de_segredo_valido(nome) {
            v.push(Violacao::FormatoInvalido {
                onde: "bunker.toml: segredos".into(),
                detalhe: format!(
                    "\"{nome}\" inválido: use letras maiúsculas, números e _, começando por letra (até 64)"
                ),
            });
        }
        if !vistos.insert(nome.as_str()) {
            v.push(Violacao::FormatoInvalido {
                onde: "bunker.toml: segredos".into(),
                detalhe: format!("\"{nome}\" aparece mais de uma vez"),
            });
        }
    }
}

fn nome_de_segredo_valido(nome: &str) -> bool {
    let mut letras = nome.chars();
    matches!(letras.next(), Some('A'..='Z'))
        && nome.len() <= 64
        && letras.all(|c| matches!(c, 'A'..='Z' | '0'..='9' | '_'))
}

/// Nomes de variáveis que um serviço define em `environment`, no formato
/// de mapa ou de lista (`NOME=valor`).
pub fn variaveis_do_servico(servico: &Value) -> Vec<String> {
    match servico.get("environment") {
        Some(Value::Mapping(m)) => m.keys().map(texto_da_chave).collect(),
        Some(Value::Sequence(l)) => l
            .iter()
            .filter_map(Value::as_str)
            .map(|item| item.split('=').next().unwrap_or("").to_string())
            .collect(),
        _ => Vec::new(),
    }
}
