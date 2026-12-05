use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::config::APP_DIR_NAME;
use crate::join_link::{
    HANDOFF_CONNECT_TIMEOUT_MILLIS, HANDOFF_GREETING, HANDOFF_MAX_MESSAGE_BYTES,
    HANDOFF_READ_TIMEOUT_MILLIS, HANDOFF_REPLY, JOIN_LINK_PREFIX, JoinLink, LISTENER_POLL_MILLIS,
    PORT_FILE_MAX_BYTES, PORT_FILE_NAME, parse_join_link,
};

pub struct JoinListener {
    port_file: PathBuf,
    port: u16,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    links: Receiver<JoinLink>,
}

impl JoinListener {
    pub fn start(port_file: &Path) -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        if let Some(parent) = port_file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(port_file, port.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let (sender, links) = channel();
        let thread = std::thread::spawn({
            let stop = Arc::clone(&stop);
            move || accept_until_stopped(&listener, &stop, &sender)
        });
        Ok(Self {
            port_file: port_file.to_owned(),
            port,
            stop,
            thread: Some(thread),
            links,
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn next_link(&self) -> Option<JoinLink> {
        self.links.try_recv().ok()
    }
}

impl Drop for JoinListener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let still_ours = read_port(&self.port_file) == Some(self.port);
        if still_ours {
            let _ = std::fs::remove_file(&self.port_file);
        }
    }
}

pub fn port_file_path() -> Option<PathBuf> {
    dirs::runtime_dir()
        .or_else(dirs::cache_dir)
        .map(|dir| dir.join(APP_DIR_NAME).join(PORT_FILE_NAME))
}

pub fn hand_off(port_file: &Path, link: &JoinLink) -> bool {
    let Some(port) = read_port(port_file) else {
        return false;
    };
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let Ok(mut stream) = TcpStream::connect_timeout(
        &address,
        Duration::from_millis(HANDOFF_CONNECT_TIMEOUT_MILLIS),
    ) else {
        return false;
    };
    let timeout = Some(Duration::from_millis(HANDOFF_READ_TIMEOUT_MILLIS));
    if stream.set_read_timeout(timeout).is_err() || stream.set_write_timeout(timeout).is_err() {
        return false;
    }
    if stream
        .write_all(format!("{HANDOFF_GREETING}{}\n", link_path(link)).as_bytes())
        .is_err()
    {
        return false;
    }
    let mut reply = [0_u8; HANDOFF_REPLY.len()];
    stream.read_exact(&mut reply).is_ok() && reply == *HANDOFF_REPLY
}

fn read_port(port_file: &Path) -> Option<u16> {
    let file = std::fs::File::open(port_file).ok()?;
    let mut text = String::new();
    file.take(PORT_FILE_MAX_BYTES)
        .read_to_string(&mut text)
        .ok()?;
    text.trim().parse::<u16>().ok().filter(|port| *port != 0)
}

fn accept_until_stopped(listener: &TcpListener, stop: &AtomicBool, sender: &Sender<JoinLink>) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(link) = answer_join_message(stream) {
                    let _ = sender.send(link);
                }
            }
            Err(_) => std::thread::sleep(Duration::from_millis(LISTENER_POLL_MILLIS)),
        }
    }
}

fn answer_join_message(mut stream: TcpStream) -> Option<JoinLink> {
    stream.set_nonblocking(false).ok()?;
    let timeout = Some(Duration::from_millis(HANDOFF_READ_TIMEOUT_MILLIS));
    stream.set_read_timeout(timeout).ok()?;
    stream.set_write_timeout(timeout).ok()?;
    let mut line = Vec::new();
    let limit = HANDOFF_MAX_MESSAGE_BYTES as u64 + 1;
    BufReader::new((&stream).take(limit))
        .read_until(b'\n', &mut line)
        .ok()?;
    let text = std::str::from_utf8(&line).ok()?;
    let path = text
        .strip_suffix('\n')?
        .strip_prefix(HANDOFF_GREETING)?
        .trim();
    let plain = path
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'/');
    if path.is_empty() || !plain {
        return None;
    }
    let link = parse_join_link(&format!("{JOIN_LINK_PREFIX}{path}")).ok()?;
    stream.write_all(HANDOFF_REPLY).ok()?;
    Some(link)
}

fn link_path(link: &JoinLink) -> String {
    match link.game_id {
        Some(game) => format!("{game}/{}", link.ticket),
        None => link.ticket.clone(),
    }
}
