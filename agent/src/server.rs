use crate::store::{Peer, Store};
use crate::{VERSION, files, system, terminal};
use socket2::{Domain, Protocol, Socket, Type};
use std::io;
use std::net::{Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use workstation_link::channel::Secure;
use workstation_link::identity::Identity;
use workstation_link::message::{Hello, Reply, Request, Welcome};
use workstation_link::{PORT, discovery, hex, pairing};

const MAX_CONNECTIONS: usize = 24;

pub struct Agent {
    pub store: Store,
    pub sessions: terminal::Sessions,
    identity: Identity,
    name: String,
    connections: AtomicUsize,
}

pub fn problem(code: &str, detail: impl ToString) -> Reply {
    Reply::Problem { code: code.into(), detail: detail.to_string() }
}

pub fn run(store: Store) -> io::Result<()> {
    if nix::unistd::geteuid().is_root() {
        return Err(io::Error::other("The agent doesn't run as root. It is started by its service."));
    }
    store.prepare()?;
    let identity = store.identity()?;
    let port = std::env::var("WORKSTATION_AGENT_PORT").ok().and_then(|text| text.parse().ok()).unwrap_or(PORT);
    let socket = Socket::new(Domain::IPV6, Type::STREAM, Some(Protocol::TCP))?;
    socket.set_only_v6(false)?;
    socket.set_reuse_address(true)?;
    socket.bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)).into())?;
    socket.listen(16)?;
    let listener: TcpListener = socket.into();
    let name = system::host_name();
    let agent = Arc::new(Agent { store, sessions: Default::default(), identity, name, connections: AtomicUsize::new(0) });

    let answering = agent.clone();
    std::thread::spawn(move || {
        let result = discovery::listen(port).and_then(|socket| discovery::serve(&socket, &answering.identity.id(), &answering.name, VERSION));
        // The service starts the agent again, with a new socket.
        eprintln!("discovery stopped: {result:?}");
        std::process::exit(1);
    });
    let sweeping = agent.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(30));
        sweeping.sessions.end_forgotten();
    });
    println!("workstation-agent {VERSION} listens on port {port}");
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        // The firewall already refuses others. This holds without one, too.
        let local = stream.peer_addr().is_ok_and(|from| discovery::is_local(from.ip()));
        if !local || agent.connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            if local {
                agent.connections.fetch_sub(1, Ordering::SeqCst);
            }
            continue;
        }
        let agent = agent.clone();
        std::thread::spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| agent.serve(stream)));
            agent.connections.fetch_sub(1, Ordering::SeqCst);
        });
    }
    Ok(())
}

impl Agent {
    fn serve(&self, stream: TcpStream) -> io::Result<()> {
        let mut link = Secure::accept(stream, &self.identity)?;
        let id = hex(&link.remote);
        let mut known = self.store.peer(&id);
        let normal = link.receiver.limit;
        if known.is_none() {
            link.receiver.limit = 4096;
        }
        let hello: Hello = link.receive()?;
        link.send(&Welcome { name: self.name.clone(), version: VERSION.into(), paired: known.is_some() })?;
        // The app asks something every few seconds while it is connected.
        link.receiver.set_timeout(Some(Duration::from_secs(if known.is_some() { 30 } else { 10 })))?;
        let mut cpu = system::Cpu::default();
        loop {
            let request: Request = link.receive()?;
            if matches!(request, Request::Pair) {
                return self.pair(&mut link, &id, &hello.name);
            }
            // Looked up each time, so a computer that was removed loses access at once.
            known = self.store.peer(&id);
            let Some(peer) = &known else {
                link.send(&problem("not-paired", ""))?;
                return Ok(());
            };
            link.receiver.limit = normal;
            match request {
                Request::Pair => unreachable!(),
                Request::Stats => link.send(&Reply::Stats(cpu.stats()))?,
                Request::Info => link.send(&Reply::Info(system::info()))?,
                Request::List { path } => link.send(&files::list(&path))?,
                Request::MakeFolder { path } => {
                    let reply = files::make_folder(&path);
                    self.record(peer, &format!("made the folder {path}"), &reply);
                    link.send(&reply)?;
                }
                Request::Get { path, offset } => {
                    self.store.note(&peer.name, &format!("downloaded {path}"));
                    files::send(&mut link, &path, offset)?;
                }
                Request::Put { path, size, sha256, replace } => {
                    let reply = files::receive(&mut link, &path, size, &sha256, replace)?;
                    self.record(peer, &format!("uploaded {path}"), &reply);
                    link.send(&reply)?;
                    link.receiver.set_timeout(Some(Duration::from_secs(30)))?;
                }
                Request::Terminal { session, rows, cols } => {
                    let new = session.is_none();
                    match self.sessions.open(session, rows, cols) {
                        Ok(session) => {
                            if new {
                                self.store.note(&peer.name, "opened a terminal");
                            }
                            return terminal::connect(link, session, || self.store.peer(&id).is_some());
                        }
                        Err(reply) => link.send(&reply)?,
                    }
                }
                Request::EndTerminal { session } => {
                    self.sessions.end(&session);
                    link.send(&Reply::Done)?;
                }
                Request::History => link.send(&Reply::History { lines: self.store.history() })?,
                Request::RestartAgent => {
                    self.store.note(&peer.name, "restarted the agent");
                    link.send(&Reply::Done)?;
                    std::thread::sleep(Duration::from_millis(300));
                    // The service starts it again.
                    std::process::exit(0);
                }
                Request::Reboot => {
                    self.store.note(&peer.name, "restarted this computer");
                    link.send(&system::reboot())?;
                }
                Request::Unpair => {
                    self.store.note(&peer.name, "removed its own pairing");
                    let reply = self.store.remove_peer(&id).map_or_else(|e| problem("failed", e), |()| Reply::Done);
                    link.send(&reply)?;
                    return Ok(());
                }
            }
        }
    }

    fn record(&self, peer: &Peer, text: &str, reply: &Reply) {
        if matches!(reply, Reply::Done) {
            self.store.note(&peer.name, text);
        }
    }

    fn pair(&self, link: &mut Secure, id: &str, name: &str) -> io::Result<()> {
        let Some(code) = self.store.use_try()? else {
            return link.send(&problem("no-code", ""));
        };
        link.send(&Reply::Done)?;
        let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
        let result = pairing::answer(link, &code, &self.identity.public, || self.store.add_peer(Peer { id: id.into(), name: name.clone() }));
        self.store.note(&name, if result.is_ok() { "paired with this device" } else { "tried to pair with a wrong code" });
        result
    }
}
