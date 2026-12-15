//! Synchronous local IPC transport (Windows named pipe / Unix domain socket)
//! carrying newline-delimited JSON frames.

use std::{
    io::{self, BufRead, BufReader, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

#[cfg(not(windows))]
use interprocess::local_socket::GenericFilePath;
#[cfg(windows)]
use interprocess::local_socket::GenericNamespaced;
use interprocess::local_socket::{ListenerNonblockingMode, ListenerOptions, Stream, prelude::*};

use crate::{
    AppError, AppRequest, AppResponse, IPC_MAX_FRAME_BYTES, IPC_PROTOCOL_VERSION, decode_message,
    encode_message,
};

/// A request received by the desktop app from a local client.
pub struct IncomingRequest {
    /// Per-process connection identifier.
    pub connection_id: u64,
    /// Client name learned from the handshake.
    pub client_name: String,
    /// Request sent by the client.
    pub request: AppRequest,
    /// Channel used to send the response back to the client connection.
    pub respond: mpsc::SyncSender<AppResponse>,
}

fn connect_stream(endpoint: &str) -> io::Result<interprocess::local_socket::Stream> {
    #[cfg(windows)]
    {
        let raw = endpoint.strip_prefix(r"\\.\pipe\").unwrap_or(endpoint);
        let name = raw.to_ns_name::<GenericNamespaced>()?;
        Stream::connect(name)
    }
    #[cfg(not(windows))]
    {
        let name = endpoint.to_fs_name::<GenericFilePath>()?;
        Stream::connect(name)
    }
}

fn create_listener(endpoint: &str) -> io::Result<interprocess::local_socket::Listener> {
    #[cfg(windows)]
    {
        let raw = endpoint.strip_prefix(r"\\.\pipe\").unwrap_or(endpoint);
        let name = raw.to_ns_name::<GenericNamespaced>()?;
        ListenerOptions::new().name(name).create_sync()
    }
    #[cfg(not(windows))]
    {
        let name = endpoint.to_fs_name::<GenericFilePath>()?;
        ListenerOptions::new().name(name).create_sync()
    }
}

/// Client connection to the desktop app IPC endpoint.
pub struct IpcClient {
    reader: BufReader<Stream>,
}

impl IpcClient {
    /// Connects to the local endpoint.
    pub fn connect(endpoint: &str) -> io::Result<Self> {
        let stream = connect_stream(endpoint)?;
        Ok(Self {
            reader: BufReader::new(stream),
        })
    }

    /// Sends the protocol handshake with client identity.
    pub fn handshake(&mut self, client_name: &str, client_pid: u32) -> io::Result<()> {
        let response = self.request(&AppRequest::Hello {
            protocol_version: IPC_PROTOCOL_VERSION,
            client_name: client_name.to_string(),
            client_pid,
        })?;
        match response {
            AppResponse::Hello { protocol_version } if protocol_version == IPC_PROTOCOL_VERSION => {
                Ok(())
            }
            AppResponse::Error(error) => Err(io::Error::other(error.message)),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unexpected handshake response",
            )),
        }
    }

    /// Sends a request frame and waits for one response frame.
    pub fn request(&mut self, request: &AppRequest) -> io::Result<AppResponse> {
        let encoded = encode_message(request)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err.to_string()))?;
        {
            let stream = self.reader.get_mut();
            stream.write_all(&encoded)?;
            stream.flush()?;
        }
        read_frame(&mut self.reader)
    }

    /// Connects, handshakes and performs a single request.
    pub fn call(
        endpoint: &str,
        client_name: &str,
        request: &AppRequest,
    ) -> io::Result<AppResponse> {
        let mut client = Self::connect(endpoint)?;
        client.handshake(client_name, std::process::id())?;
        client.request(request)
    }
}

fn read_frame(reader: &mut BufReader<Stream>) -> io::Result<AppResponse> {
    let mut line = Vec::new();
    let bytes = reader.read_until(b'\n', &mut line)?;
    if bytes == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "IPC connection closed",
        ));
    }
    if bytes > IPC_MAX_FRAME_BYTES + 2 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "IPC frame exceeds maximum size",
        ));
    }
    decode_message::<AppResponse>(&line)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.to_string()))
}

fn write_response(stream: &mut Stream, response: &AppResponse) -> io::Result<()> {
    let encoded = encode_message(response)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.to_string()))?;
    stream.write_all(&encoded)?;
    stream.flush()
}

/// Running local IPC server owned by the desktop app.
pub struct IpcServer {
    stop: Arc<AtomicBool>,
    accept_thread: Option<JoinHandle<()>>,
}

impl IpcServer {
    /// Starts a background accept loop that forwards requests to `events`.
    pub fn spawn(endpoint: String, events: mpsc::Sender<IncomingRequest>) -> io::Result<Self> {
        let listener = create_listener(&endpoint)?;
        listener.set_nonblocking(ListenerNonblockingMode::Accept)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        let accept_thread = thread::Builder::new()
            .name("agentvault-ipc-accept".to_string())
            .spawn(move || {
                let mut next_connection = 1u64;
                while !stop_thread.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok(stream) => {
                            let connection_id = next_connection;
                            next_connection = next_connection.wrapping_add(1);
                            let events = events.clone();
                            let _ = thread::Builder::new()
                                .name(format!("agentvault-ipc-{connection_id}"))
                                .spawn(move || {
                                    handle_connection(connection_id, stream, events);
                                });
                        }
                        Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(20));
                        }
                        Err(_) => {
                            thread::sleep(Duration::from_millis(50));
                        }
                    }
                }
            })
            .map_err(|err| io::Error::other(err.to_string()))?;

        Ok(Self {
            stop,
            accept_thread: Some(accept_thread),
        })
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.accept_thread.take() {
            let _ = handle.join();
        }
    }
}

fn handle_connection(connection_id: u64, stream: Stream, events: mpsc::Sender<IncomingRequest>) {
    let mut reader = BufReader::new(stream);
    let mut client_name = "Cliente local".to_string();
    let mut line = Vec::new();
    loop {
        line.clear();
        let bytes = match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(bytes) => bytes,
        };
        if bytes > IPC_MAX_FRAME_BYTES + 2 {
            break;
        }
        let request: AppRequest = match decode_message(&line) {
            Ok(request) => request,
            Err(err) => {
                let response = AppResponse::Error(AppError {
                    code: "invalid_request".to_string(),
                    message: err.to_string(),
                });
                if write_response(reader.get_mut(), &response).is_err() {
                    break;
                }
                continue;
            }
        };

        match request {
            AppRequest::Hello {
                protocol_version,
                client_name: name,
                client_pid: _,
            } => {
                if protocol_version != IPC_PROTOCOL_VERSION {
                    let response = AppResponse::Error(AppError {
                        code: "protocol_mismatch".to_string(),
                        message: format!(
                            "protocol version {protocol_version} is not supported (expected {IPC_PROTOCOL_VERSION})"
                        ),
                    });
                    let _ = write_response(reader.get_mut(), &response);
                    break;
                }
                client_name = if name.trim().is_empty() {
                    "Agente local".to_string()
                } else {
                    name.trim().chars().take(80).collect()
                };
                let response = AppResponse::Hello {
                    protocol_version: IPC_PROTOCOL_VERSION,
                };
                if write_response(reader.get_mut(), &response).is_err() {
                    break;
                }
            }
            request => {
                let (respond, response_rx) = mpsc::sync_channel(1);
                let incoming = IncomingRequest {
                    connection_id,
                    client_name: client_name.clone(),
                    request,
                    respond,
                };
                if events.send(incoming).is_err() {
                    break;
                }
                match response_rx.recv() {
                    Ok(response) => {
                        if write_response(reader.get_mut(), &response).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }
    }
}

/// Shared server handle that can be replaced when the desktop app restarts.
pub type SharedServer = Arc<Mutex<Option<IpcServer>>>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn unique_endpoint() -> String {
        let id = uuid::Uuid::new_v4();
        #[cfg(windows)]
        {
            format!(r"\\.\pipe\agentvault-test-{id}")
        }
        #[cfg(not(windows))]
        {
            std::env::temp_dir()
                .join(format!("agentvault-test-{id}.sock"))
                .to_string_lossy()
                .into_owned()
        }
    }

    #[test]
    fn client_server_handshake_and_request_roundtrip() {
        let endpoint = unique_endpoint();
        let (tx, rx) = mpsc::channel::<IncomingRequest>();
        let server = IpcServer::spawn(endpoint.clone(), tx).expect("server");

        let endpoint_for_thread = endpoint.clone();
        let client = thread::spawn(move || {
            let mut client = IpcClient::connect(&endpoint_for_thread).expect("connect");
            client.handshake("test-agent", 123).expect("handshake");
            client.request(&AppRequest::Status).expect("status")
        });

        let incoming = rx
            .recv_timeout(Duration::from_secs(3))
            .expect("incoming request");
        assert_eq!(incoming.client_name, "test-agent");
        assert_eq!(incoming.request, AppRequest::Status);
        incoming
            .respond
            .send(AppResponse::Error(AppError {
                code: "test".to_string(),
                message: "ok".to_string(),
            }))
            .unwrap();

        let response = client.join().unwrap();
        assert!(matches!(response, AppResponse::Error(_)));
        drop(server);
    }

    #[test]
    fn protocol_mismatch_is_rejected() {
        let endpoint = unique_endpoint();
        let (tx, _rx) = mpsc::channel::<IncomingRequest>();
        let server = IpcServer::spawn(endpoint.clone(), tx).expect("server");
        let mut client = IpcClient::connect(&endpoint).expect("connect");
        let response = client
            .request(&AppRequest::Hello {
                protocol_version: 999,
                client_name: "legacy".to_string(),
                client_pid: 1,
            })
            .expect("response");
        match response {
            AppResponse::Error(error) => assert_eq!(error.code, "protocol_mismatch"),
            other => panic!("unexpected response: {other:?}"),
        }
        drop(server);
    }
}
