//! Gerência de apps: instalar e remover com o `docker compose`.

pub mod docker;
pub mod estado;
pub mod executor;
pub mod gerenciador;
pub mod pastas;
pub mod segredos;
pub mod tailscale;

pub use gerenciador::{ErroApp, Gerenciador};
