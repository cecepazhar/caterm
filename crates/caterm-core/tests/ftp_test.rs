//! FTP transfers end to end: `RemoteFileSystem` (as the app uses it) against a small FTP server
//! that runs inside the test process.
//!
//! The server is deliberately strict about RFC 959. The transfer type is ASCII until the client
//! asks for another one, so line endings are rewritten in both directions and `SIZE` is refused,
//! as ProFTPD and Pure-FTPd do. A client that forgets `TYPE I` therefore corrupts files here too.
//!
//! Every socket has a timeout and every client call runs under a deadline, so a broken client
//! fails the test instead of hanging it. FTPS is not covered.

use caterm_core::sftp::{SftpProgressPayload, cancel_transfer};
use caterm_core::store::{AuthMethod, ConnectionProtocol, HostInput, save_host};
use caterm_core::test_support::{IsolatedDataDir, isolated_data_dir};
use caterm_core::vfs::{ProgressCallback, RemoteFileSystem, get_remote_fs};
use parking_lot::{Condvar, Mutex};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const USER: &str = "tester";
const PASSWORD: &str = "s3cret";

/// Timeout of every server socket and of every wait inside the server.
const SERVER_TIMEOUT: Duration = Duration::from_secs(20);
/// Longest a client call may take. Shorter than [`SERVER_TIMEOUT`], so a client that waits for a
/// reply the server never sends is reported as hung and not rescued by the server hanging up.
const CALL_DEADLINE: Duration = Duration::from_secs(12);

const CHUNK: usize = 16 * 1024;
/// Several times the 64 KiB buffer `ftp.rs` copies with, and not a multiple of it.
const LARGE: usize = 3 * 1024 * 1024 + 12_345;
/// Too much for the socket buffers of a stalled connection, so a paused transfer stays unfinished.
const HUGE: usize = 24 * 1024 * 1024;

// ---------------------------------------------------------------------------------------------
// FTP server
// ---------------------------------------------------------------------------------------------

/// What the server does with one `STOR`, `RETR` or `LIST`.
#[derive(Clone)]
enum Plan {
    /// Works, and says so.
    Succeed,
    /// Refuses the command before any data moves.
    Refuse(&'static str),
    /// Moves half the file (`RETR`) or takes and discards all of it (`STOR`), closes the data
    /// connection in the normal way, and only then reports the failure in the final reply.
    FailAtEnd(&'static str),
    /// Like `FailAtEnd`, but the control connection closes without any final reply.
    HangUpBeforeReply,
    /// Stops after [`HUGE`] / 16 bytes until the gate opens, then continues.
    PauseAt(Arc<Gate>),
    /// Resets the data connection of a `STOR`, then keeps the control connection open in silence.
    ResetDataThenSilence,
}

/// Lets a test act while the server is in the middle of a transfer.
#[derive(Default)]
struct Gate {
    /// (server has arrived, server may go on)
    state: Mutex<(bool, bool)>,
    changed: Condvar,
}

impl Gate {
    fn arrive_and_wait(&self) {
        let mut state = self.state.lock();
        state.0 = true;
        self.changed.notify_all();
        self.changed
            .wait_while_for(&mut state, |s| !s.1, SERVER_TIMEOUT);
    }

    fn wait_for_arrival(&self) {
        let mut state = self.state.lock();
        let timeout = self
            .changed
            .wait_while_for(&mut state, |s| !s.0, SERVER_TIMEOUT);
        assert!(!timeout.timed_out(), "the transfer never got under way");
    }

    fn open(&self) {
        self.state.lock().1 = true;
        self.changed.notify_all();
    }
}

#[derive(Default)]
struct Shared {
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    dirs: Mutex<BTreeSet<String>>,
    /// Plans for the next transfers, one each; afterwards `default_plan` applies.
    next_plans: Mutex<VecDeque<Plan>>,
    default_plan: Mutex<Option<Plan>>,
    /// Answers `TYPE` but never converts anything, which is vsftpd's default.
    ignores_type: AtomicBool,
    stopping: AtomicBool,
}

struct FtpServer {
    addr: SocketAddr,
    shared: Arc<Shared>,
    acceptor: Option<JoinHandle<()>>,
}

impl FtpServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind control port");
        let addr = listener.local_addr().expect("control address");
        let shared = Arc::new(Shared::default());
        let for_thread = Arc::clone(&shared);
        let acceptor = thread::spawn(move || {
            for control in listener.incoming() {
                if for_thread.stopping.load(Ordering::SeqCst) {
                    break;
                }
                let session_state = Arc::clone(&for_thread);
                if let Ok(control) = control {
                    // An I/O error only means that the client went away.
                    thread::spawn(move || Session::run(control, session_state));
                }
            }
        });
        Self {
            addr,
            shared,
            acceptor: Some(acceptor),
        }
    }

    /// The next transfer follows `plan`; later ones succeed again.
    fn once(&self, plan: Plan) {
        self.shared.next_plans.lock().push_back(plan);
    }

    /// Every transfer follows `plan`, however often the client retries.
    fn always(&self, plan: Plan) {
        *self.shared.default_plan.lock() = Some(plan);
    }

    fn ignore_transfer_type(&self) {
        self.shared.ignores_type.store(true, Ordering::SeqCst);
    }

    fn put(&self, path: &str, content: &[u8]) {
        let mut files = self.shared.files.lock();
        files.insert(path.to_string(), content.to_vec());
    }

    fn file(&self, path: &str) -> Option<Vec<u8>> {
        self.shared.files.lock().get(path).cloned()
    }

    fn has_dir(&self, path: &str) -> bool {
        self.shared.dirs.lock().contains(path)
    }
}

impl Drop for FtpServer {
    fn drop(&mut self) {
        self.shared.stopping.store(true, Ordering::SeqCst);
        // Wakes the acceptor up; it sees `stopping` and ends.
        let _ = TcpStream::connect_timeout(&self.addr, SERVER_TIMEOUT);
        if let Some(acceptor) = self.acceptor.take() {
            let _ = acceptor.join();
        }
    }
}

fn set_timeouts(socket: &TcpStream) -> io::Result<()> {
    socket.set_read_timeout(Some(SERVER_TIMEOUT))?;
    socket.set_write_timeout(Some(SERVER_TIMEOUT))
}

/// One control connection.
struct Session {
    shared: Arc<Shared>,
    control: BufReader<TcpStream>,
    logged_in: bool,
    binary: bool,
    passive: Option<TcpListener>,
    rename_from: Option<String>,
}

impl Session {
    fn run(control: TcpStream, shared: Arc<Shared>) -> io::Result<()> {
        set_timeouts(&control)?;
        let mut session = Self {
            shared,
            control: BufReader::new(control),
            logged_in: false,
            binary: false,
            passive: None,
            rename_from: None,
        };
        session.reply("220 test server ready")?;
        loop {
            let mut line = String::new();
            if session.control.read_line(&mut line)? == 0 {
                return Ok(());
            }
            let line = line.trim_end_matches(['\r', '\n']);
            let (verb, arg) = line.split_once(' ').unwrap_or((line, ""));
            if !session.command(&verb.to_uppercase(), arg)? {
                return Ok(());
            }
        }
    }

    fn reply(&mut self, line: &str) -> io::Result<()> {
        self.control
            .get_mut()
            .write_all(format!("{line}\r\n").as_bytes())
    }

    /// Whether files move unchanged, without ASCII line-ending conversion.
    fn is_raw(&self) -> bool {
        self.binary || self.shared.ignores_type.load(Ordering::SeqCst)
    }

    /// Handles one command; `false` ends the session.
    fn command(&mut self, verb: &str, arg: &str) -> io::Result<bool> {
        if !self.logged_in && !matches!(verb, "USER" | "PASS" | "QUIT") {
            self.reply("530 Please login with USER and PASS")?;
            return Ok(true);
        }
        let shared = Arc::clone(&self.shared);
        match verb {
            "USER" if arg == USER => self.reply("331 Password required")?,
            "PASS" if arg == PASSWORD => {
                self.logged_in = true;
                self.reply("230 Logged in")?;
            }
            "USER" | "PASS" => self.reply("530 Login incorrect")?,
            "QUIT" => {
                self.reply("221 Goodbye")?;
                return Ok(false);
            }
            "TYPE" => {
                self.binary = arg == "I";
                self.reply("200 Type set")?;
            }
            "SIZE" if !self.is_raw() => self.reply("550 SIZE not allowed in ASCII mode")?,
            "SIZE" => {
                let size = shared.files.lock().get(arg).map(Vec::len);
                match size {
                    Some(size) => self.reply(&format!("213 {size}"))?,
                    None => self.reply("550 No such file")?,
                }
            }
            "PASV" => {
                let listener = TcpListener::bind("127.0.0.1:0")?;
                let port = listener.local_addr()?.port();
                self.passive = Some(listener);
                let (high, low) = (port / 256, port % 256);
                self.reply(&format!(
                    "227 Entering Passive Mode (127,0,0,1,{high},{low})"
                ))?;
            }
            "MKD" => {
                if shared.dirs.lock().insert(arg.to_string()) {
                    self.reply(&format!("257 \"{arg}\" created"))?;
                } else {
                    self.reply("550 Directory exists")?;
                }
            }
            "RMD" => {
                let removed = shared.dirs.lock().remove(arg);
                self.done_or_missing(removed)?;
            }
            "DELE" => {
                let removed = shared.files.lock().remove(arg).is_some();
                self.done_or_missing(removed)?;
            }
            "RNFR" => {
                let known =
                    shared.files.lock().contains_key(arg) || shared.dirs.lock().contains(arg);
                if known {
                    self.rename_from = Some(arg.to_string());
                    self.reply("350 Ready for RNTO")?;
                } else {
                    self.reply("550 No such file or directory")?;
                }
            }
            "RNTO" => {
                let mut renamed = false;
                if let Some(from) = self.rename_from.take() {
                    let content = shared.files.lock().remove(&from);
                    if let Some(content) = content {
                        shared.files.lock().insert(arg.to_string(), content);
                        renamed = true;
                    } else if shared.dirs.lock().remove(&from) {
                        shared.dirs.lock().insert(arg.to_string());
                        renamed = true;
                    }
                }
                self.done_or_missing(renamed)?;
            }
            "LIST" => {
                let listing = self.listing(arg);
                return self.send(listing);
            }
            "RETR" => {
                let content = shared.files.lock().get(arg).cloned();
                match content {
                    Some(content) if self.is_raw() => return self.send(content),
                    Some(content) => return self.send(to_network_ascii(&content)),
                    None => self.reply("550 No such file")?,
                }
            }
            "STOR" => return self.receive(arg),
            _ => self.reply("502 Command not implemented")?,
        }
        Ok(true)
    }

    fn done_or_missing(&mut self, done: bool) -> io::Result<()> {
        self.reply(if done {
            "250 Done"
        } else {
            "550 No such file or directory"
        })
    }

    /// `ls -l` output for the direct children of `dir`.
    fn listing(&self, dir: &str) -> Vec<u8> {
        let parent = format!("{}/", dir.trim_end_matches('/'));
        let child = |path: &str| {
            let name = path.strip_prefix(&parent)?;
            (!name.is_empty() && !name.contains('/')).then(|| name.to_string())
        };
        let mut out = String::from("total 0\r\n");
        for (path, content) in self.shared.files.lock().iter() {
            if let Some(name) = child(path) {
                let size = content.len();
                out += &format!("-rw-r--r--   1 ftp ftp {size:>12} Jan 05  2024 {name}\r\n");
            }
        }
        for path in self.shared.dirs.lock().iter() {
            if let Some(name) = child(path) {
                out += &format!("drwxr-xr-x   2 ftp ftp         4096 Jan 05  2024 {name}\r\n");
            }
        }
        out.into_bytes()
    }

    fn next_plan(&self) -> Plan {
        let next = self.shared.next_plans.lock().pop_front();
        next.or_else(|| self.shared.default_plan.lock().clone())
            .unwrap_or(Plan::Succeed)
    }

    /// Accepts the data connection the client opened after `PASV`.
    fn accept_data(&mut self) -> io::Result<TcpStream> {
        let listener = self
            .passive
            .take()
            .ok_or_else(|| io::Error::other("transfer without PASV"))?;
        listener.set_nonblocking(true)?;
        let deadline = Instant::now() + SERVER_TIMEOUT;
        loop {
            match listener.accept() {
                Ok((data, _)) => {
                    data.set_nonblocking(false)?;
                    set_timeouts(&data)?;
                    return Ok(data);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(2));
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Sends `content` over the data connection (`RETR`, `LIST`).
    fn send(&mut self, content: Vec<u8>) -> io::Result<bool> {
        let plan = self.next_plan();
        if let Plan::Refuse(reply) = plan {
            // The listener stays open: some clients connect only after sending the command.
            self.reply(reply)?;
            return Ok(true);
        }
        self.reply("150 Opening data connection")?;
        let mut data = self.accept_data()?;
        let to_send = match plan {
            Plan::FailAtEnd(_) | Plan::HangUpBeforeReply => content.len() / 2,
            _ => content.len(),
        };
        let mut sent = 0;
        let mut aborted = false;
        for chunk in content[..to_send].chunks(CHUNK) {
            if let Plan::PauseAt(gate) = &plan
                && sent == HUGE / 16
            {
                gate.arrive_and_wait();
            }
            if data.write_all(chunk).is_err() {
                aborted = true;
                break;
            }
            sent += chunk.len();
        }
        // A plain close: to the client the file simply ends here.
        let _ = data.shutdown(Shutdown::Write);
        drop(data);
        self.finish_transfer(&plan, aborted)
    }

    /// Stores what arrives over the data connection (`STOR`).
    fn receive(&mut self, path: &str) -> io::Result<bool> {
        let plan = self.next_plan();
        if let Plan::Refuse(reply) = plan {
            self.reply(reply)?;
            return Ok(true);
        }
        self.reply("150 Ok to send data")?;
        let mut data = self.accept_data()?;
        let mut content = Vec::new();
        let mut buffer = vec![0u8; CHUNK];
        let mut paused = false;
        let mut aborted = false;
        loop {
            if content.len() >= HUGE / 16 {
                match &plan {
                    Plan::PauseAt(gate) if !paused => {
                        paused = true;
                        gate.arrive_and_wait();
                    }
                    Plan::ResetDataThenSilence => {
                        // Closing a socket that still has unread data resets the connection.
                        drop(data);
                        return self.stay_silent();
                    }
                    _ => {}
                }
            }
            match data.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => content.extend_from_slice(&buffer[..n]),
                Err(_) => {
                    aborted = true;
                    break;
                }
            }
        }
        drop(data);
        if !matches!(plan, Plan::FailAtEnd(_) | Plan::HangUpBeforeReply) {
            if !self.is_raw() {
                content = from_network_ascii(&content);
            }
            let mut files = self.shared.files.lock();
            files.insert(path.to_string(), content);
        }
        self.finish_transfer(&plan, aborted)
    }

    fn finish_transfer(&mut self, plan: &Plan, aborted: bool) -> io::Result<bool> {
        match plan {
            Plan::HangUpBeforeReply => return Ok(false),
            Plan::FailAtEnd(reply) => self.reply(reply)?,
            _ if aborted => self.reply("426 Connection closed; transfer aborted")?,
            _ => self.reply("226 Transfer complete")?,
        }
        Ok(true)
    }

    /// Keeps the control connection open without a word until the test ends.
    fn stay_silent(&self) -> io::Result<bool> {
        let deadline = Instant::now() + SERVER_TIMEOUT;
        while Instant::now() < deadline && !self.shared.stopping.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(20));
        }
        Ok(false)
    }
}

/// What a Unix server sends for `RETR` in ASCII mode: every LF as CRLF.
fn to_network_ascii(content: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(content.len());
    for &byte in content {
        if byte == b'\n' {
            out.push(b'\r');
        }
        out.push(byte);
    }
    out
}

/// What a Unix server stores for `STOR` in ASCII mode: every CRLF as LF.
fn from_network_ascii(content: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(content.len());
    for &byte in content {
        if byte == b'\n' && out.last() == Some(&b'\r') {
            out.pop();
        }
        out.push(byte);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Client side
// ---------------------------------------------------------------------------------------------

struct Env {
    fs: Arc<dyn RemoteFileSystem>,
    server: FtpServer,
    // Last, so that the vault stays available until the server is gone.
    data: IsolatedDataDir,
}

impl Env {
    /// A server, plus an FTP host for it saved in a throwaway vault.
    fn new(label: &str) -> Self {
        let data = isolated_data_dir(label);
        caterm_core::vault::unlock_vault("testpass123456").expect("unlock test vault");
        let server = FtpServer::start();
        let host = save_host(HostInput {
            id: None,
            label: "in-process FTP".into(),
            address: "127.0.0.1".into(),
            port: server.addr.port(),
            username: USER.into(),
            auth_method: AuthMethod::Password,
            tags: Vec::new(),
            os: None,
            protocol: Some(ConnectionProtocol::Ftp),
            options: None,
            secret: Some(PASSWORD.into()),
        })
        .expect("save FTP host");
        let fs = Arc::from(get_remote_fs(&host.id).expect("FTP backend"));
        Self { fs, server, data }
    }

    fn local(&self, name: &str) -> PathBuf {
        self.data.path.join(name)
    }

    fn local_with(&self, name: &str, content: &[u8]) -> PathBuf {
        let path = self.local(name);
        std::fs::write(&path, content).expect("write local file");
        path
    }

    /// Starts `call` on its own thread, as the app does.
    fn start<T: Send + 'static>(
        &self,
        what: &'static str,
        call: impl FnOnce(&dyn RemoteFileSystem) -> Result<T, caterm_core::CatermError> + Send + 'static,
    ) -> Pending<T> {
        let fs = Arc::clone(&self.fs);
        let (tx, result) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(call(fs.as_ref()).map_err(|e| e.to_string()));
        });
        Pending { what, result }
    }

    fn call<T: Send + 'static>(
        &self,
        what: &'static str,
        call: impl FnOnce(&dyn RemoteFileSystem) -> Result<T, caterm_core::CatermError> + Send + 'static,
    ) -> Result<T, String> {
        self.start(what, call).wait()
    }

    fn start_upload(&self, local: PathBuf, remote: &'static str, id: &'static str) -> Transfer {
        let progress = Progress::default();
        let callback = progress.callback();
        let local = local.to_string_lossy().into_owned();
        let pending = self.start("upload", move |fs| fs.upload(&local, remote, id, callback));
        Transfer { pending, progress }
    }

    fn start_download(&self, remote: &'static str, local: PathBuf, id: &'static str) -> Transfer {
        let progress = Progress::default();
        let callback = progress.callback();
        let local = local.to_string_lossy().into_owned();
        let pending = self.start("download", move |fs| {
            fs.download(remote, &local, id, callback)
        });
        Transfer { pending, progress }
    }
}

struct Pending<T> {
    what: &'static str,
    result: mpsc::Receiver<Result<T, String>>,
}

impl<T> Pending<T> {
    /// The result, or a panic if the call takes longer than [`CALL_DEADLINE`].
    fn wait(self) -> Result<T, String> {
        match self.result.recv_timeout(CALL_DEADLINE) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => {
                panic!("{} hung for {CALL_DEADLINE:?}", self.what)
            }
            Err(RecvTimeoutError::Disconnected) => panic!("{} panicked", self.what),
        }
    }
}

struct Transfer {
    pending: Pending<()>,
    progress: Progress,
}

impl Transfer {
    fn wait(self) -> (Result<(), String>, Vec<SftpProgressPayload>) {
        let result = self.pending.wait();
        let events = self.progress.0.lock().clone();
        (result, events)
    }
}

#[derive(Default)]
struct Progress(Arc<Mutex<Vec<SftpProgressPayload>>>);

impl Progress {
    fn callback(&self) -> ProgressCallback {
        let events = Arc::clone(&self.0);
        Arc::new(Mutex::new(move |event| events.lock().push(event)))
    }
}

/// Repeatable non-text bytes. The start holds every byte an ASCII-mode transfer would touch.
fn binary(len: usize) -> Vec<u8> {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut out = b"\n\r\n\r\r\n\0\xff\xfe\x1a".to_vec();
    while out.len() < len {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        out.extend_from_slice(&state.to_le_bytes());
    }
    out.truncate(len);
    out
}

/// `assert_eq!` would print megabytes on failure.
#[track_caller]
fn assert_same_bytes(actual: &[u8], expected: &[u8], what: &str) {
    let first_difference = actual.iter().zip(expected).position(|(a, b)| a != b);
    assert!(
        actual == expected,
        "{what}: got {} bytes, expected {}; first difference at {first_difference:?}",
        actual.len(),
        expected.len(),
    );
}

#[track_caller]
fn assert_progress_reaches(events: &[SftpProgressPayload], id: &str, total: usize) {
    let last = events.last().expect("no progress was reported");
    assert_eq!(last.bytes_transferred, total as u64, "final progress");
    let mut previous = 0;
    for event in events {
        assert_eq!(event.transfer_id, id);
        assert_eq!(event.total_bytes, total as u64, "total size");
        assert!(event.bytes_transferred > previous, "progress went back");
        previous = event.bytes_transferred;
    }
}

#[track_caller]
fn assert_error_contains<T>(result: Result<T, String>, expected: &str, what: &str) {
    match result {
        Ok(_) => panic!("{what}: reported success, expected an error with {expected:?}"),
        Err(e) => assert!(e.contains(expected), "{what}: unexpected error {e:?}"),
    }
}

// ---------------------------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------------------------

#[test]
fn large_binary_file_survives_upload_and_download() {
    let env = Env::new("ftp_round_trip");
    let content = binary(LARGE);
    let source = env.local_with("source.bin", &content);

    let (result, events) = env.start_upload(source, "/big.bin", "up").wait();
    result.expect("upload");
    let stored = env.server.file("/big.bin").expect("file on the server");
    assert_same_bytes(&stored, &content, "uploaded file");
    assert_progress_reaches(&events, "up", LARGE);

    let entry = env.call("stat", |fs| fs.stat("/big.bin")).expect("stat");
    assert_eq!((entry.name.as_str(), entry.size), ("big.bin", LARGE as u64));

    let target = env.local("target.bin");
    let (result, events) = env
        .start_download("/big.bin", target.clone(), "down")
        .wait();
    result.expect("download");
    let received = std::fs::read(target).expect("read downloaded file");
    assert_same_bytes(&received, &content, "downloaded file");
    assert_progress_reaches(&events, "down", LARGE);
}

/// `write_file` / `read_file` back the remote editor and do not share code with upload/download.
fn check_write_file_and_read_file(env: &Env) {
    for content in [b"unix\nwindows\r\nmac\rend".to_vec(), binary(200_000)] {
        let to_write = content.clone();
        env.call("write_file", move |fs| fs.write_file("/note", &to_write))
            .expect("write_file");
        let stored = env.server.file("/note").expect("file on the server");
        assert_same_bytes(&stored, &content, "written file");

        let read = env.call("read_file", |fs| fs.read_file("/note"));
        assert_same_bytes(&read.expect("read_file"), &content, "file read back");
    }
}

#[test]
fn write_file_and_read_file_keep_every_byte() {
    check_write_file_and_read_file(&Env::new("ftp_read_write"));
}

/// suppaftp 13 itself turns LF into CRLF in `put_file` unless the client has asked for `TYPE I`,
/// so a server that never converts anything does not protect the file.
#[test]
fn write_file_and_read_file_keep_every_byte_when_the_server_ignores_type() {
    let env = Env::new("ftp_read_write_raw");
    env.server.ignore_transfer_type();
    check_write_file_and_read_file(&env);
}

#[test]
fn empty_file_survives_every_kind_of_transfer() {
    let env = Env::new("ftp_empty");
    let source = env.local_with("empty", b"");
    env.start_upload(source, "/uploaded", "up")
        .wait()
        .0
        .expect("upload");
    assert_eq!(env.server.file("/uploaded"), Some(Vec::new()));

    env.call("write_file", |fs| fs.write_file("/written", b""))
        .expect("write_file");
    assert_eq!(env.server.file("/written"), Some(Vec::new()));

    let target = env.local_with("target", b"previous content");
    env.start_download("/uploaded", target.clone(), "down")
        .wait()
        .0
        .expect("download");
    assert_eq!(std::fs::read(target).expect("read target"), b"");

    let read = env.call("read_file", |fs| fs.read_file("/uploaded"));
    assert_eq!(read.expect("read_file"), b"");
}

#[test]
fn directories_can_be_listed_created_renamed_and_deleted() {
    let env = Env::new("ftp_directories");
    env.server.put("/top.txt", b"12345");
    env.server.put("/docs/b.txt", b"1234567");
    env.server.put("/docs/with space.bin", b"");

    env.call("mkdir", |fs| fs.mkdir("/docs")).expect("mkdir");
    env.call("mkdir", |fs| fs.mkdir("/docs/zoo"))
        .expect("nested mkdir");
    assert!(env.server.has_dir("/docs/zoo"));

    let summary = |path: &'static str| {
        let entries = env.call("list_dir", move |fs| fs.list_dir(path));
        let entries = entries.expect("list_dir");
        entries
            .into_iter()
            .map(|e| {
                // 2024-01-05T00:00:00Z, the date the server puts on every entry.
                assert_eq!(e.mtime, 1_704_412_800, "mtime of {}", e.path);
                (e.path, e.is_dir, e.size)
            })
            .collect::<Vec<_>>()
    };
    let entry = |path: &str, is_dir: bool, size: u64| (path.to_string(), is_dir, size);
    // Directories first, then files, each by name.
    assert_eq!(
        summary("/docs"),
        [
            entry("/docs/zoo", true, 4096),
            entry("/docs/b.txt", false, 7),
            entry("/docs/with space.bin", false, 0),
        ]
    );
    assert_eq!(
        summary("."),
        [entry("/docs", true, 4096), entry("/top.txt", false, 5)]
    );

    env.call("rename", |fs| fs.rename("/docs/b.txt", "/docs/c.txt"))
        .expect("rename");
    assert_eq!(env.server.file("/docs/b.txt"), None);
    assert_eq!(env.server.file("/docs/c.txt"), Some(b"1234567".to_vec()));

    env.call("delete", |fs| fs.delete("/docs/c.txt", false, false))
        .expect("delete file");
    assert_eq!(env.server.file("/docs/c.txt"), None);
    env.call("delete", |fs| fs.delete("/docs/zoo", true, false))
        .expect("delete directory");
    assert!(!env.server.has_dir("/docs/zoo"));

    let missing = env.call("delete", |fs| fs.delete("/docs/c.txt", false, false));
    assert_error_contains(missing, "550", "deleting a missing file");
    let missing = env.call("rename", |fs| fs.rename("/nope", "/other"));
    assert_error_contains(missing, "550", "renaming a missing file");
}

#[test]
fn cancelled_upload_stops_midway_and_the_next_one_works() {
    let env = Env::new("ftp_cancel_upload");
    let source = env.local_with("huge.bin", &binary(HUGE));
    let gate = Arc::new(Gate::default());
    env.server.once(Plan::PauseAt(Arc::clone(&gate)));

    let upload = env.start_upload(source, "/huge.bin", "same-id");
    gate.wait_for_arrival();
    cancel_transfer("same-id").expect("cancel");
    gate.open();
    let (result, events) = upload.wait();
    assert_error_contains(result, "Transfer cancelled by user", "cancelled upload");
    assert!(
        events.iter().all(|e| e.bytes_transferred < HUGE as u64),
        "the upload had finished before it was cancelled"
    );

    // Same id on purpose: the cancel request must not outlive the transfer it was meant for.
    let content = binary(LARGE);
    let source = env.local_with("next.bin", &content);
    let (result, _) = env.start_upload(source, "/next.bin", "same-id").wait();
    result.expect("upload after a cancelled one");
    let stored = env.server.file("/next.bin").expect("file on the server");
    assert_same_bytes(&stored, &content, "upload after a cancelled one");
}

#[test]
fn cancelled_download_stops_midway_and_the_next_one_works() {
    let env = Env::new("ftp_cancel_download");
    env.server.put("/huge.bin", &binary(HUGE));
    let gate = Arc::new(Gate::default());
    env.server.once(Plan::PauseAt(Arc::clone(&gate)));

    let target = env.local("huge.bin");
    let download = env.start_download("/huge.bin", target.clone(), "same-id");
    gate.wait_for_arrival();
    cancel_transfer("same-id").expect("cancel");
    gate.open();
    let (result, _) = download.wait();
    assert_error_contains(result, "Transfer cancelled by user", "cancelled download");
    let received = std::fs::metadata(target).map(|m| m.len()).unwrap_or(0);
    assert!(
        received < HUGE as u64,
        "the download had finished before it was cancelled"
    );

    let content = binary(LARGE);
    env.server.put("/next.bin", &content);
    let target = env.local("next.bin");
    let (result, _) = env
        .start_download("/next.bin", target.clone(), "same-id")
        .wait();
    result.expect("download after a cancelled one");
    let received = std::fs::read(target).expect("read downloaded file");
    assert_same_bytes(&received, &content, "download after a cancelled one");
}

/// The data connection closes normally in all of these, so the final reply is the only sign that
/// the file is incomplete. Reporting success here would be silent data loss.
#[test]
fn error_in_the_final_reply_is_an_error() {
    let env = Env::new("ftp_final_reply");
    let content = binary(LARGE);
    let source = env.local_with("source.bin", &content);
    env.server.put("/file.bin", &content);

    for reply in [
        "451 Local error in processing",
        "552 Exceeded storage allocation",
        "426 Connection closed; transfer aborted",
    ] {
        let code = &reply[..3];
        env.server.always(Plan::FailAtEnd(reply));

        let (result, _) = env.start_upload(source.clone(), "/up.bin", "up").wait();
        assert_error_contains(result, code, "upload");
        let (result, _) = env
            .start_download("/file.bin", env.local("down.bin"), "down")
            .wait();
        assert_error_contains(result, code, "download");

        let to_write = content.clone();
        let result = env.call("write_file", move |fs| fs.write_file("/up.bin", &to_write));
        assert_error_contains(result, code, "write_file");
        let result = env.call("read_file", |fs| fs.read_file("/file.bin"));
        assert_error_contains(result, code, "read_file");
        let result = env.call("list_dir", |fs| fs.list_dir("/"));
        assert_error_contains(result, code, "list_dir");
    }

    env.server.always(Plan::Succeed);
    let (result, _) = env.start_upload(source, "/up.bin", "up").wait();
    result.expect("upload once the server works again");
    let stored = env.server.file("/up.bin").expect("file on the server");
    assert_same_bytes(&stored, &content, "upload once the server works again");
}

#[test]
fn missing_final_reply_is_an_error() {
    let env = Env::new("ftp_no_final_reply");
    let content = binary(LARGE);
    let source = env.local_with("source.bin", &content);
    env.server.put("/file.bin", &content);
    env.server.always(Plan::HangUpBeforeReply);

    let (result, _) = env.start_upload(source, "/up.bin", "up").wait();
    assert_error_contains(result, "finalize PUT", "upload");
    let (result, _) = env
        .start_download("/file.bin", env.local("down.bin"), "down")
        .wait();
    assert_error_contains(result, "finalize RETR", "download");
}

#[test]
fn refused_transfer_is_an_error() {
    let env = Env::new("ftp_refused");
    let source = env.local_with("source.bin", b"content");
    env.server.once(Plan::Refuse("553 File name not allowed"));
    let (result, _) = env.start_upload(source, "/up.bin", "up").wait();
    assert_error_contains(result, "553", "upload");

    let (result, _) = env
        .start_download("/missing.bin", env.local("down.bin"), "down")
        .wait();
    assert_error_contains(result, "550", "download of a missing file");
}

/// `write_file` retries by itself. The retry must send the whole file, not what the failed
/// attempt left unread.
#[test]
fn write_file_sends_the_whole_file_again_when_it_retries() {
    let env = Env::new("ftp_write_retry");
    env.server
        .once(Plan::FailAtEnd("451 Local error in processing"));
    let content = binary(200_000);
    let to_write = content.clone();
    env.call("write_file", move |fs| fs.write_file("/note", &to_write))
        .expect("write_file succeeds on the second attempt");
    let stored = env.server.file("/note").expect("file on the server");
    assert_same_bytes(&stored, &content, "file after a retry");
}

/// suppaftp reads the server's reply when a broken transfer is dropped. That must not turn a
/// failed upload into one that never returns.
#[test]
fn broken_data_connection_is_an_error_even_if_the_server_goes_silent() {
    let env = Env::new("ftp_silent_server");
    let source = env.local_with("huge.bin", &binary(HUGE));
    env.server.once(Plan::ResetDataThenSilence);
    let (result, _) = env.start_upload(source, "/huge.bin", "up").wait();
    assert_error_contains(result, "FTP write failed", "upload");
}
