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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Painel {
    blocos: Vec<Bloco>,
}

/// O que chega de fora, antes de conferir.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pedido {
    blocos: Vec<Bloco>,
}

/// Ler um `Painel` já confere: não existe painel com bloco repetido.
impl<'de> Deserialize<'de> for Painel {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let pedido = Pedido::deserialize(d)?;
        Self::novo(pedido.blocos).ok_or_else(|| serde::de::Error::custom("bloco repetido"))
    }
}

impl Painel {
    pub fn novo(blocos: Vec<Bloco>) -> Option<Self> {
        let repetido = blocos
            .iter()
            .enumerate()
            .any(|(i, b)| blocos[..i].iter().any(|a| a.tipo == b.tipo));
        (!repetido).then_some(Self { blocos })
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
        Self { blocos }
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
}
