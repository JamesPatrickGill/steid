use std::collections::HashMap;
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use russh::server::{Auth, Handler, Msg, Server, Session};
use russh::{Channel, ChannelId, CryptoVec};

/// Embedded SSH server for git clone.
pub struct GitSshServer {
    data_dir: PathBuf,
}

impl GitSshServer {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    pub async fn run(
        self,
        addr: SocketAddr,
        host_key: russh::keys::PrivateKey,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let config = russh::server::Config {
            keys: vec![host_key],
            ..Default::default()
        };

        let mut server = SshServer {
            data_dir: self.data_dir,
        };

        server.run_on_address(Arc::new(config), addr).await?;
        Ok(())
    }
}

struct SshServer {
    data_dir: PathBuf,
}

impl Server for SshServer {
    type Handler = GitSshHandler;

    fn new_client(&mut self, _peer_addr: Option<SocketAddr>) -> Self::Handler {
        GitSshHandler {
            data_dir: self.data_dir.clone(),
            pipes: HashMap::new(),
        }
    }
}

struct GitSshHandler {
    data_dir: PathBuf,
    /// Per-channel sender for feeding client data into the blocking gix-serve thread.
    pipes: HashMap<ChannelId, std::sync::mpsc::Sender<Vec<u8>>>,
}

fn parse_git_command(command: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = command.splitn(2, ' ').collect();
    if parts.len() != 2 {
        return None;
    }
    let service = parts[0].to_string();
    let raw_path = parts[1].trim_matches('\'').trim_matches('"');
    let repo_path = raw_path
        .trim_start_matches('/')
        .trim_end_matches(".git")
        .trim_end_matches('/')
        .to_string();
    if repo_path.is_empty() {
        return None;
    }
    Some((service, repo_path))
}

/// Blocking reader backed by an mpsc channel.
/// When the sender is dropped, read returns 0 (EOF).
struct ChannelReader {
    rx: std::sync::mpsc::Receiver<Vec<u8>>,
    buf: Vec<u8>,
    pos: usize,
}

impl ChannelReader {
    fn new(rx: std::sync::mpsc::Receiver<Vec<u8>>) -> Self {
        Self {
            rx,
            buf: Vec::new(),
            pos: 0,
        }
    }
}

impl io::Read for ChannelReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.pos < self.buf.len() {
            let n = std::cmp::min(out.len(), self.buf.len() - self.pos);
            out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
            self.pos += n;
            return Ok(n);
        }
        match self.rx.recv() {
            Ok(data) => {
                let n = std::cmp::min(out.len(), data.len());
                out[..n].copy_from_slice(&data[..n]);
                if n < data.len() {
                    self.buf = data;
                    self.pos = n;
                } else {
                    self.buf.clear();
                    self.pos = 0;
                }
                Ok(n)
            }
            Err(_) => Ok(0),
        }
    }
}

/// Writer that sends chunks to an async task via mpsc for streaming back to the SSH channel.
struct ChannelWriter {
    tx: std::sync::mpsc::SyncSender<Vec<u8>>,
}

impl Write for ChannelWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.tx
            .send(buf.to_vec())
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "channel closed"))?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn run_upload_pack(
    repo_path: PathBuf,
    reader: ChannelReader,
    writer: ChannelWriter,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let ref_store = gix_ref::file::Store::at(
        repo_path.clone(),
        gix_ref::store::init::Options {
            write_reflog: gix_ref::store::WriteReflog::Disable,
            object_hash: gix_hash::Kind::Sha1,
            precompose_unicode: false,
            prohibit_windows_device_names: false,
        },
    );

    let store = gix_odb::Store::at_opts(
        repo_path.join("objects"),
        &mut None.into_iter(),
        gix_odb::store::init::Options::default(),
    )?;
    let mut db = Arc::new(store).to_cache_arc();
    db.prevent_pack_unload();

    use gix_transport::server::blocking_io::connection::Connection;

    let mut connection = Connection::new(
        reader,
        writer,
        gix_transport::Service::UploadPack,
        repo_path.to_string_lossy().as_ref(),
        gix_transport::Protocol::V1,
        false,
    );

    gix_serve::serve::serve_upload_pack(
        &ref_store,
        db,
        &mut connection,
        gix_transport::Protocol::V1,
    )?;

    Ok(())
}

impl Handler for GitSshHandler {
    type Error = russh::Error;

    async fn auth_none(&mut self, _user: &str) -> Result<Auth, Self::Error> {
        Ok(Auth::Accept)
    }

    async fn auth_publickey(
        &mut self,
        _user: &str,
        _key: &russh::keys::PublicKey,
    ) -> Result<Auth, Self::Error> {
        Ok(Auth::Accept)
    }

    async fn channel_open_session(
        &mut self,
        _channel: Channel<Msg>,
        _session: &mut Session,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }

    async fn exec_request(
        &mut self,
        channel_id: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let command = String::from_utf8_lossy(data).to_string();

        let (service, repo_path) = match parse_git_command(&command) {
            Some(parsed) => parsed,
            None => {
                let msg = format!("unsupported command: {command}\n");
                let _ = session.extended_data(channel_id, 1, CryptoVec::from_slice(msg.as_bytes()));
                let _ = session.close(channel_id);
                return Ok(());
            }
        };

        if service != "git-upload-pack" {
            let msg = format!("only git-upload-pack is supported, got: {service}\n");
            let _ = session.extended_data(channel_id, 1, CryptoVec::from_slice(msg.as_bytes()));
            let _ = session.close(channel_id);
            return Ok(());
        }

        let full_path = self.data_dir.join(format!("{repo_path}.git"));
        if !full_path.exists() {
            let msg = format!("repository not found: {repo_path}\n");
            let _ = session.extended_data(channel_id, 1, CryptoVec::from_slice(msg.as_bytes()));
            let _ = session.close(channel_id);
            return Ok(());
        }

        // Input pipe: client data() → blocking gix-serve reader
        let (input_tx, input_rx) = std::sync::mpsc::channel::<Vec<u8>>();
        self.pipes.insert(channel_id, input_tx);

        // Output pipe: blocking gix-serve writer → async task → SSH channel
        // Use sync_channel with bounded buffer for backpressure
        let (output_tx, output_rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(64);

        let reader = ChannelReader::new(input_rx);
        let writer = ChannelWriter { tx: output_tx };
        let handle = session.handle();

        // Spawn blocking gix-serve thread
        let gix_handle =
            tokio::task::spawn_blocking(move || run_upload_pack(full_path, reader, writer));

        // Spawn async task to stream output back to SSH channel
        tokio::spawn(async move {
            // Read output chunks from gix-serve and send to client
            loop {
                // Use spawn_blocking to avoid blocking the async runtime on recv()
                let rx_result = {
                    let output_rx_ref = &output_rx;
                    // We can't move output_rx into spawn_blocking repeatedly,
                    // so use try_recv in a polling loop with a small yield
                    output_rx_ref.try_recv()
                };

                match rx_result {
                    Ok(chunk) => {
                        if handle
                            .data(channel_id, CryptoVec::from_slice(&chunk))
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        tokio::task::yield_now().await;
                        continue;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        break;
                    }
                }
            }

            // Wait for gix-serve to finish
            let exit_code = match gix_handle.await {
                Ok(Ok(())) => 0,
                Ok(Err(e)) => {
                    let msg = format!("git error: {e}\n");
                    let _ = handle
                        .extended_data(channel_id, 1, CryptoVec::from_slice(msg.as_bytes()))
                        .await;
                    1
                }
                Err(e) => {
                    let msg = format!("internal error: {e}\n");
                    let _ = handle
                        .extended_data(channel_id, 1, CryptoVec::from_slice(msg.as_bytes()))
                        .await;
                    1
                }
            };

            let _ = handle.exit_status_request(channel_id, exit_code).await;
            let _ = handle.eof(channel_id).await;
            let _ = handle.close(channel_id).await;
        });

        Ok(())
    }

    async fn data(
        &mut self,
        channel_id: ChannelId,
        data: &[u8],
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        if let Some(tx) = self.pipes.get(&channel_id) {
            let _ = tx.send(data.to_vec());
        }
        Ok(())
    }

    async fn channel_eof(
        &mut self,
        channel_id: ChannelId,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        // Drop the sender → blocking reader gets EOF
        self.pipes.remove(&channel_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_upload_pack_single_quotes() {
        let (svc, path) = parse_git_command("git-upload-pack '/admin/hello.git'").unwrap();
        assert_eq!(svc, "git-upload-pack");
        assert_eq!(path, "admin/hello");
    }

    #[test]
    fn parses_upload_pack_no_quotes() {
        let (svc, path) = parse_git_command("git-upload-pack /admin/hello").unwrap();
        assert_eq!(svc, "git-upload-pack");
        assert_eq!(path, "admin/hello");
    }

    #[test]
    fn rejects_empty_path() {
        assert!(parse_git_command("git-upload-pack '/'").is_none());
    }

    #[test]
    fn rejects_no_args() {
        assert!(parse_git_command("git-upload-pack").is_none());
    }
}
