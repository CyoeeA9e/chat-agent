use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub listen_addr: SocketAddr,
    pub database: DatabaseConfig,
    pub server_identity_seed: [u8; 32],
}

#[derive(Debug, Clone)]
pub enum DatabaseConfig {
    Path(PathBuf),
    InMemory,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            listen_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 7099),
            database: DatabaseConfig::Path(PathBuf::from("botchat-server.sqlite3")),
            server_identity_seed: [42; 32],
        }
    }
}
