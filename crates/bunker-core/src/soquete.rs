//! Onde a CLI encontra o `bunkerd`.
//!
//! A API local não tem senha. Por isso ela não usa uma porta, que qualquer
//! programa do servidor alcança (inclusive um app com "rede do host"), e sim
//! um socket Unix: um arquivo, com dono e permissão, que o sistema só deixa
//! abrir quem estiver autorizado. Um contêiner não enxerga este arquivo.

/// Caminho padrão. O systemd cria `/run/bunker` ao ligar o serviço.
pub const SOQUETE_PADRAO: &str = "/run/bunker/api.sock";
