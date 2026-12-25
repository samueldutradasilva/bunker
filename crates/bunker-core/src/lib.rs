//! Tipos compartilhados entre o daemon (`bunkerd`) e a CLI (`bunker`).
//!
//! Tudo o que atravessa a API HTTP mora aqui. Assim, se o formato de uma
//! resposta mudar, o compilador aponta todos os lugares que precisam mudar
//! junto, nos dois programas.

pub mod api;
pub mod catalogo;
pub mod endereco;
pub mod manifesto;
pub mod painel;
pub mod sistemas;
pub mod soquete;
pub mod validacao;
