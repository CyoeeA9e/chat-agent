use tokio::net::TcpListener;

use crate::config::ServerConfig;
use crate::error::Result;
use crate::server::ChatServer;
use crate::transport::session::handle_connection;

pub async fn run_tcp_server(config: ServerConfig, server: ChatServer) -> Result<()> {
    let listener = TcpListener::bind(config.listen_addr).await?;

    println!("botchat-server listening on {}", config.listen_addr);

    loop {
        let (stream, peer_addr) = listener.accept().await?;
        let server = server.clone();

        tokio::spawn(async move {
            if let Err(error) = handle_connection(stream, server).await {
                eprintln!("connection {peer_addr} closed with error: {error}");
            }
        });
    }
}
