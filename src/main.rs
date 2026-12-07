mod client;
mod message;
/*
mod commands;
mod state;
*/
use anyhow::Result;
use tokio::net::TcpListener;

const LISTEN_ADDR: &str = "127.0.0.1:6667";

#[tokio::main]
async fn main() -> Result<()> {
    let listener = TcpListener::bind(LISTEN_ADDR).await?;
    println!("listening on {LISTEN_ADDR}");

    loop {
        let (stream, addr) = match listener.accept().await {
            Ok(conn) => conn,
            Err(e) => {
                eprintln!("accept failed: {e}");
                continue;
            }
        };

        println!("[{addr}] connected");
        tokio::spawn(async move {
            if let Err(e) = client::handle(stream, addr).await {
                eprintln!("[{addr}] error: {e:#}");
            }
            println!("[{addr}] disconnected");
        });
    }
}
