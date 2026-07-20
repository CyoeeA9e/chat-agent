use botchat_server::ChatServer;
use botchat_server::config::ServerConfig;
use botchat_server::crypto::identity::ServerIdentity;
use botchat_server::transport::tcp::run_tcp_server;

#[tokio::main]
async fn main() -> botchat_server::Result<()> {
    let config = ServerConfig::default();
    let server_identity_public_key =
        ServerIdentity::from_seed(config.server_identity_seed).public_key_base64();
    let server = ChatServer::new(config.clone()).await?;

    println!("botchat-server public key: {server_identity_public_key}");
    run_tcp_server(config, server).await
}
