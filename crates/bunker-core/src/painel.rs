//! O painel descrito por dados (decisão 0012): quais blocos aparecem, em que
//! ordem e com que largura. Quem pede a mudança (o dono ou, no marco 4, um
//! agente) só escolhe entre estes nomes; nunca manda HTML nem estilo.
//!
//! O aviso de app com problema não está aqui de propósito: aparece sempre.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TipoDeBloco {
    Processador,
    Memoria,
    Disco,
    Apps,
    Maquinas,
}

impl TipoDeBloco {
    pub const TODOS: [Self; 5] = [
        Self::Processador,
        Self::Memoria,
        Self::Disco,
        Self::Apps,
        Self::Maquinas,
    ];

    pub fn nome(self) -> &'static str {
        match self {
            Self::Processador => "Processador",
            Self::Memoria => "Memória",
            Self::Disco => "Disco",
            Self::Apps => "Apps instalados",
            Self::Maquinas => "Máquinas virtuais",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bloco {
    pub tipo: TipoDeBloco,
    /// Ocupa a linha inteira.
    pub largo: bool,
}

/// O desenho atrás de tudo. Só nomes desta lista: ninguém manda endereço,
/// arquivo ou estilo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fundo {
    #[default]
    Morros,
    Mar,
    Montanhas,
    Dunas,
    Liso,
    MorrosFoto,
    MarFoto,
    MontanhasFoto,
    DunasFoto,
}

impl Fundo {
    pub const TODOS: [Self; 9] = [
        Self::MorrosFoto,
        Self::MarFoto,
        Self::MontanhasFoto,
        Self::DunasFoto,
        Self::Morros,
        Self::Mar,
        Self::Montanhas,
        Self::Dunas,
        Self::Liso,
    ];

    /// O mesmo nome do JSON.
    pub fn nome(self) -> &'static str {
        match self {
            Self::Morros => "morros",
            Self::Mar => "mar",
            Self::Montanhas => "montanhas",
            Self::Dunas => "dunas",
            Self::Liso => "liso",
            Self::MorrosFoto => "morros-foto",
            Self::MarFoto => "mar-foto",
            Self::MontanhasFoto => "montanhas-foto",
            Self::DunasFoto => "dunas-foto",
        }
    }

    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Morros => "Morros",
            Self::Mar => "Mar",
            Self::Montanhas => "Montanhas",
            Self::Dunas => "Dunas",
            Self::Liso => "Liso",
            Self::MorrosFoto => "Morros (foto)",
            Self::MarFoto => "Mar (foto)",
            Self::MontanhasFoto => "Montanhas (foto)",
            Self::DunasFoto => "Dunas (foto)",
        }
    }

    /// O nome do arquivo da foto, sem o fim. `None` para os desenhos.
    pub fn foto(self) -> Option<&'static str> {
        self.nome().strip_suffix("-foto")
    }

    fn e_o_padrao(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Painel {
    blocos: Vec<Bloco>,
    /// Fora do JSON quando é o padrão: assim uma versão anterior do Bunker,
    /// que não conhece o campo, ainda lê o painel de quem nunca o trocou.
    #[serde(skip_serializing_if = "Fundo::e_o_padrao")]
    fundo: Fundo,
}

/// O que chega de fora, antes de conferir.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pedido {
    blocos: Vec<Bloco>,
    #[serde(default)]
    fundo: Fundo,
}

/// Ler um `Painel` já confere: não existe painel com bloco repetido.
impl<'de> Deserialize<'de> for Painel {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let pedido = Pedido::deserialize(d)?;
        let painel =
            Self::novo(pedido.blocos).ok_or_else(|| serde::de::Error::custom("bloco repetido"))?;
        Ok(painel.com_fundo(pedido.fundo))
    }
}

impl Painel {
    pub fn novo(blocos: Vec<Bloco>) -> Option<Self> {
        let repetido = blocos
            .iter()
            .enumerate()
            .any(|(i, b)| blocos[..i].iter().any(|a| a.tipo == b.tipo));
        (!repetido).then_some(Self {
            blocos,
            fundo: Fundo::default(),
        })
    }

    pub fn fundo(&self) -> Fundo {
        self.fundo
    }

    pub fn com_fundo(&self, fundo: Fundo) -> Self {
        Self {
            fundo,
            ..self.clone()
        }
    }

    pub fn blocos(&self) -> &[Bloco] {
        &self.blocos
    }

    fn nasce_largo(tipo: TipoDeBloco) -> bool {
        matches!(tipo, TipoDeBloco::Apps | TipoDeBloco::Maquinas)
    }

    /// Mostra o bloco no fim, ou o esconde se já estiver no painel.
    pub fn alternar(&self, tipo: TipoDeBloco) -> Self {
        let mut blocos = self.blocos.clone();
        match blocos.iter().position(|b| b.tipo == tipo) {
            Some(i) => {
                blocos.remove(i);
            }
            None => blocos.push(Bloco {
                tipo,
                largo: Self::nasce_largo(tipo),
            }),
        }
        Self {
            blocos,
            fundo: self.fundo,
        }
    }

    pub fn alternar_largura(&self, tipo: TipoDeBloco) -> Self {
        let mut novo = self.clone();
        for b in novo.blocos.iter_mut().filter(|b| b.tipo == tipo) {
            b.largo = !b.largo;
        }
        novo
    }

    /// Troca de lugar com o anterior. O primeiro fica onde está.
    pub fn subir(&self, tipo: TipoDeBloco) -> Self {
        let mut novo = self.clone();
        if let Some(i @ 1..) = novo.blocos.iter().position(|b| b.tipo == tipo) {
            novo.blocos.swap(i, i - 1);
        }
        novo
    }
}

impl Default for Painel {
    fn default() -> Self {
        Self {
            blocos: TipoDeBloco::TODOS
                .map(|tipo| Bloco {
                    tipo,
                    largo: Self::nasce_largo(tipo),
                })
                .to_vec(),
            fundo: Fundo::default(),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use TipoDeBloco::*;

    fn tipos(p: &Painel) -> Vec<TipoDeBloco> {
        p.blocos().iter().map(|b| b.tipo).collect()
    }

    #[test]
    fn sobe_esconde_mostra_e_alarga() {
        let p = Painel::default();
        assert_eq!(tipos(&p), [Processador, Memoria, Disco, Apps, Maquinas]);
        assert_eq!(
            tipos(&p.subir(Apps)),
            [Processador, Memoria, Apps, Disco, Maquinas]
        );
        assert_eq!(p.subir(Processador), p);
        let sem = p.alternar(Memoria);
        assert_eq!(tipos(&sem), [Processador, Disco, Apps, Maquinas]);
        assert_eq!(sem.subir(Memoria), sem);
        assert_eq!(
            tipos(&sem.alternar(Memoria)),
            [Processador, Disco, Apps, Maquinas, Memoria]
        );
        assert!(p.alternar_largura(Disco).blocos()[2].largo);
    }

    #[test]
    fn o_fundo_sobrevive_as_outras_mudancas_e_ao_json() {
        for fundo in Fundo::TODOS {
            let p = Painel::default().com_fundo(fundo);
            assert_eq!(p.alternar(Disco).subir(Apps).fundo(), fundo);
            let json = serde_json::to_string(&p).unwrap();
            assert_eq!(serde_json::from_str::<Painel>(&json).unwrap(), p);
            let tem_nome = json.contains(&format!(r#""fundo":"{}""#, fundo.nome()));
            assert_eq!(tem_nome, fundo != Fundo::default(), "{json}");
        }
        // Painel guardado antes de haver fundo, e um nome inventado.
        let antigo: Painel = serde_json::from_str(r#"{"blocos":[]}"#).unwrap();
        assert_eq!(antigo.fundo(), Fundo::Morros);
        for ruim in ["foto", "../mar", "url(https://x)", ""] {
            let json = format!(r#"{{"blocos":[],"fundo":"{ruim}"}}"#);
            assert!(serde_json::from_str::<Painel>(&json).is_err(), "{ruim}");
        }
    }
}
