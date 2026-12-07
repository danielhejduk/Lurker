use std::net::SocketAddr;

use anyhow::{Ok, Result};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::net::tcp::OwnedWriteHalf;
use tokio::sync::mpsc;

pub const MAX_LINE_LEN: usize = 512;

pub async fn handle(stream: TcpStream, addr: SocketAddr) -> Result<()> {
    let (read_half, write_half) = stream.into_split();
    let (tx, rx) = mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(write_loop(write_half, rx));

    let mut reader = LineReader::new(read_half);
    while let Some(frame) = reader.next_frame().await? {
        match frame {
            Frame::Line(line) => {
                println!("[{addr}] <- {line}");

                if tx.send(line).is_err() {
                    break;
                }
            }
            Frame::TooLong => {
                eprintln!("[{addr}] dropped a line longer than {MAX_LINE_LEN} bytes");
            }
        }
    }

    drop(tx);
    writer.await??;
    Ok(())
}

async fn write_loop(
    mut socket: OwnedWriteHalf,
    mut rx: mpsc::UnboundedReceiver<String>,
) -> Result<()> {
    while let Some(line) = rx.recv().await {
        let mut buf = line.into_bytes();
        buf.extend_from_slice(b"\r\n");
        socket.write_all(&buf).await?;
    }
    socket.shutdown().await.ok();
    Ok(())
}

#[derive(Debug, PartialEq)]
pub enum Frame {
    Line(String),
    TooLong,
}

pub struct LineReader<R> {
    inner: R,
    buf: Vec<u8>,
    discarding: bool,
}

impl<R: AsyncRead + Unpin> LineReader<R> {
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            buf: Vec::with_capacity(MAX_LINE_LEN),
            discarding: false,
        }
    }

    pub async fn next_frame(&mut self) -> Result<Option<Frame>> {
        loop {
            if let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
                let mut raw: Vec<u8> = self.buf.drain(..=pos).collect();
                raw.pop();
                if raw.last() == Some(&b'\r') {
                    raw.pop();
                }

                if std::mem::take(&mut self.discarding) {
                    continue;
                }
                if raw.len() > MAX_LINE_LEN - 2 {
                    return Ok(Some(Frame::TooLong));
                }
                if raw.is_empty() {
                    continue;
                }
                return Ok(Some(Frame::Line(
                    String::from_utf8_lossy(&raw).into_owned(),
                )));
            }

            if self.buf.len() >= MAX_LINE_LEN {
                self.buf.clear();
                if !self.discarding {
                    self.discarding = true;
                    return Ok(Some(Frame::TooLong));
                }
            }

            let mut chunk = [0u8; 1024];
            let n = self.inner.read(&mut chunk).await?;
            if n == 0 {
                return Ok(None);
            }
            self.buf.extend_from_slice(&chunk[..n]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(s: &str) -> Option<Frame> {
        Some(Frame::Line(s.to_string()))
    }

    #[tokio::test]
    async fn splits_crlf_and_lf() {
        let mut r = LineReader::new(&b"NICK a\r\nUSER b\n\r\n"[..]);
        assert_eq!(r.next_frame().await.unwrap(), line("NICK a"));
        assert_eq!(r.next_frame().await.unwrap(), line("USER b"));
        assert_eq!(r.next_frame().await.unwrap(), None);
    }

    #[tokio::test]
    async fn drops_unfinished_line_at_eof() {
        let mut r = LineReader::new(&b"PING x"[..]);
        assert_eq!(r.next_frame().await.unwrap(), None);
    }

    #[tokio::test]
    async fn rejects_long_line_in_one_read() {
        let mut input = vec![b'A'; 600];
        input.extend_from_slice(b"\r\nPING\r\n");
        let mut r = LineReader::new(&input[..]);
        assert_eq!(r.next_frame().await.unwrap(), Some(Frame::TooLong));
        assert_eq!(r.next_frame().await.unwrap(), line("PING"));
        assert_eq!(r.next_frame().await.unwrap(), None);
    }

    #[tokio::test]
    async fn rejects_long_line_across_reads() {
        let mut input = vec![b'A'; 3000];
        input.extend_from_slice(b"\nPING\n");
        let mut r = LineReader::new(&input[..]);
        assert_eq!(r.next_frame().await.unwrap(), Some(Frame::TooLong));
        assert_eq!(r.next_frame().await.unwrap(), line("PING"));
        assert_eq!(r.next_frame().await.unwrap(), None);
    }

    #[tokio::test]
    async fn accepts_line_at_the_limit() {
        let mut input = vec![b'A'; MAX_LINE_LEN - 2];
        input.extend_from_slice(b"\r\n");
        let mut r = LineReader::new(&input[..]);
        assert_eq!(
            r.next_frame().await.unwrap(),
            line(&"A".repeat(MAX_LINE_LEN - 2))
        );
    }
}
