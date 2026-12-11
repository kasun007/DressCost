//! Syncing with other Macs on the same Wi-Fi, with no server.
//!
//! Each Mac keeps its own full copy of the data. DressCost advertises itself
//! on the local network (Bonjour, `_dresscost._tcp`), finds the other Macs of
//! its group and, whenever something changes (and every 20 seconds), swaps
//! changes with them: see [`data`] for how they are merged.
//!
//! A Mac joins a group once, with a 6-digit code shown on a Mac already in it
//! ([`wire`]); it then starts from a copy of that Mac's data. The group key
//! and the list of known Macs are kept in `sync.json` in the app data folder,
//! outside the database, so backups don't carry them.

pub mod clock;
pub mod data;
mod wire;

use crate::error::{AppError, AppResult};
use crate::Database;
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wire::{Cipher, First, Pairing};

const SERVICE: &str = "_dresscost._tcp.local.";
/// How long a pairing code works.
const PAIRING_TIME: Duration = Duration::from_secs(5 * 60);
/// Wrong codes allowed before the pairing code stops working.
const PAIRING_ATTEMPTS: u32 = 5;
/// How often to check for changes made here.
const CHECK_EVERY: Duration = Duration::from_secs(2);
/// How often to sync even when nothing changed here (to pick up a Mac that
/// missed a change, e.g. one that was asleep).
const SYNC_EVERY: Duration = Duration::from_secs(20);
const NETWORK_TIMEOUT: Duration = Duration::from_secs(30);

/// Kept in `sync.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Config {
    device_id: String,
    /// The group's key, as hex; none when this Mac doesn't sync.
    group_key: Option<String>,
    /// The other Macs of the group, by device id.
    peers: BTreeMap<String, KnownPeer>,
    /// What this Mac syncs.
    #[serde(default)]
    parts: data::Parts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct KnownPeer {
    name: String,
}

/// A Mac running DressCost on this network right now.
#[derive(Debug, Clone)]
struct Online {
    name: String,
    addresses: Vec<SocketAddr>,
    /// A short fingerprint of its group key (empty if it doesn't sync).
    group: String,
    /// Whether it is showing a pairing code.
    pairing: bool,
    fullname: String,
}

struct OpenPairing {
    code: String,
    until: Instant,
    attempts: u32,
}

struct Running {
    /// None if Bonjour couldn't start; other Macs then can't find this one.
    daemon: Option<ServiceDaemon>,
    port: u16,
}

/// Sends an event to the screens, e.g. "sync://changed".
type Emit = Box<dyn Fn(&str, Value) + Send + std::marker::Sync>;

/// The sync service, shared by the app's commands and its own threads.
pub struct Sync {
    db: Arc<Database>,
    emit: Emit,
    path: PathBuf,
    device_name: String,
    config: Mutex<Config>,
    online: Mutex<HashMap<String, Online>>,
    pairing: Mutex<Option<OpenPairing>>,
    /// When each Mac last synced, and the last error syncing with it.
    synced_at: Mutex<HashMap<String, String>>,
    errors: Mutex<HashMap<String, String>>,
    running: Mutex<Option<Running>>,
    wake: Mutex<Option<Sender<()>>>,
    /// One outgoing sync at a time.
    outgoing: Mutex<()>,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn rule(message: impl Into<String>) -> AppError {
    AppError::Rule(message.into())
}

/// This Mac's name as set in System Settings, e.g. "Kasun's MacBook Air".
fn computer_name() -> String {
    std::process::Command::new("scutil")
        .args(["--get", "ComputerName"])
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "This Mac".into())
}

fn group_tag(key_hex: &str) -> String {
    use blake2::{Blake2b512, Digest};
    let hash = Blake2b512::digest(format!("DressCost group {key_hex}").as_bytes());
    clock::hex(&hash[..8])
}

fn now_text() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

impl Sync {
    /// Load the sync settings (creating this Mac's device id the first time).
    pub fn new(db: Arc<Database>, emit: Emit, data_folder: &std::path::Path) -> Arc<Sync> {
        let path = data_folder.join("sync.json");
        let mut config: Config =
            std::fs::read_to_string(&path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        let fresh = config.device_id.is_empty();
        if fresh {
            config.device_id = clock::hex(&clock::random_bytes::<16>());
        }

        let sync = Arc::new(Sync {
            db,
            emit,
            path,
            device_name: computer_name(),
            config: Mutex::new(config),
            online: Mutex::default(),
            pairing: Mutex::default(),
            synced_at: Mutex::default(),
            errors: Mutex::default(),
            running: Mutex::default(),
            wake: Mutex::default(),
            outgoing: Mutex::default(),
        });
        if fresh {
            let _ = sync.save();
        }
        sync
    }

    fn save(&self) -> AppResult<()> {
        let text = serde_json::to_string_pretty(&*locked(&self.config)).unwrap_or_default();
        std::fs::write(&self.path, text).map_err(|e| rule(format!("Could not save the sync settings: {e}")))
    }

    fn device(&self) -> Value {
        json!({ "id": locked(&self.config).device_id, "name": self.device_name })
    }

    fn cipher(&self) -> Option<Cipher> {
        let key = locked(&self.config).group_key.clone()?;
        Cipher::new(&clock::unhex(&key)?).ok()
    }

    fn parts(&self) -> data::Parts {
        locked(&self.config).parts
    }

    /// What the Mac that sent `message` syncs (everything, if it didn't say).
    fn their_parts(message: &Value) -> data::Parts {
        serde_json::from_value(message["parts"].clone()).unwrap_or_default()
    }

    fn enabled(&self) -> bool {
        locked(&self.config).group_key.is_some()
    }

    fn database<T>(&self, task: impl FnOnce(&mut rusqlite::Connection) -> AppResult<T>) -> AppResult<T> {
        self.db.with(task)
    }

    /// Start syncing if this Mac is in a group. Called when the app opens.
    pub fn start_if_enabled(self: &Arc<Self>) {
        if self.enabled() {
            if let Err(error) = self.start() {
                eprintln!("Sync didn't start: {error}");
            }
        }
    }

    /// Listen for other Macs and advertise this one. Safe to call again.
    fn start(self: &Arc<Self>) -> AppResult<()> {
        let mut running = locked(&self.running);
        if running.is_some() {
            return Ok(());
        }
        let network = |e: &dyn std::fmt::Display| rule(format!("Could not use the network: {e}"));

        let listener = TcpListener::bind("0.0.0.0:0").map_err(|e| network(&e))?;
        let port = listener.local_addr().map_err(|e| network(&e))?.port();
        let me = Arc::clone(self);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let me = Arc::clone(&me);
                std::thread::spawn(move || me.handle_incoming(stream));
            }
        });

        let daemon = match ServiceDaemon::new().and_then(|d| d.browse(SERVICE).map(|events| (d, events))) {
            Ok((daemon, events)) => {
                let me = Arc::clone(self);
                std::thread::spawn(move || {
                    while let Ok(event) = events.recv() {
                        me.on_network_event(event);
                    }
                });
                Some(daemon)
            }
            Err(error) => {
                eprintln!("Bonjour didn't start, so other Macs can't find this one: {error}");
                None
            }
        };

        let (wake, woken) = mpsc::channel();
        *locked(&self.wake) = Some(wake);
        let me = Arc::clone(self);
        std::thread::spawn(move || me.sync_loop(woken));

        *running = Some(Running { daemon, port });
        drop(running);
        self.advertise();
        Ok(())
    }

    /// Tell the network about this Mac: its name, group and whether it is
    /// showing a pairing code.
    fn advertise(&self) {
        let running = locked(&self.running);
        let Some((daemon, port)) = running.as_ref().and_then(|r| Some((r.daemon.as_ref()?, r.port))) else {
            return;
        };
        let config = locked(&self.config).clone();
        let pairing = self.pairing_open().is_some();

        let properties: HashMap<String, String> = HashMap::from([
            ("id".into(), config.device_id.clone()),
            ("name".into(), self.device_name.clone()),
            ("group".into(), config.group_key.as_deref().map(group_tag).unwrap_or_default()),
            ("pairing".into(), if pairing { "1" } else { "0" }.into()),
        ]);
        let host = format!("dresscost-{}.local.", &config.device_id[..12.min(config.device_id.len())]);
        match ServiceInfo::new(SERVICE, &config.device_id, &host, "", port, properties) {
            Ok(info) => {
                if let Err(error) = daemon.register(info.enable_addr_auto()) {
                    eprintln!("Could not advertise DressCost on the network: {error}");
                }
            }
            Err(error) => eprintln!("Could not advertise DressCost on the network: {error}"),
        }
    }

    fn on_network_event(&self, event: ServiceEvent) {
        match event {
            ServiceEvent::ServiceResolved(info) => {
                let Some(id) = info.get_property_val_str("id").map(str::to_string) else { return };
                if id == locked(&self.config).device_id {
                    return;
                }
                let addresses =
                    info.get_addresses_v4().into_iter().map(|ip| SocketAddr::from((ip, info.get_port()))).collect();
                let online = Online {
                    name: info.get_property_val_str("name").unwrap_or("Another Mac").to_string(),
                    addresses,
                    group: info.get_property_val_str("group").unwrap_or_default().to_string(),
                    pairing: info.get_property_val_str("pairing") == Some("1"),
                    fullname: info.get_fullname().to_string(),
                };
                let joined_group = self.same_group(&online);
                locked(&self.online).insert(id, online);
                if joined_group {
                    self.sync_soon();
                }
                (self.emit)("sync://status", Value::Null);
            }
            ServiceEvent::ServiceRemoved(_, fullname) => {
                locked(&self.online).retain(|_, mac| mac.fullname != fullname);
                (self.emit)("sync://status", Value::Null);
            }
            _ => {}
        }
    }

    fn same_group(&self, mac: &Online) -> bool {
        let key = locked(&self.config).group_key.clone();
        key.is_some_and(|key| !mac.group.is_empty() && mac.group == group_tag(&key))
    }

    fn sync_soon(&self) {
        if let Some(wake) = locked(&self.wake).as_ref() {
            let _ = wake.send(());
        }
    }

    /// Sync now, and again whenever something changes here.
    fn sync_loop(self: Arc<Self>, woken: mpsc::Receiver<()>) {
        let mut last_stamp = String::new();
        let mut last_round = Instant::now() - SYNC_EVERY;
        loop {
            let woke = match woken.recv_timeout(CHECK_EVERY) {
                Ok(()) => true,
                Err(RecvTimeoutError::Timeout) => false,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            if !self.enabled() {
                continue;
            }
            let stamp = self.database(|c| data::latest_stamp(c)).unwrap_or_default();
            if woke || stamp != last_stamp || last_round.elapsed() >= SYNC_EVERY {
                self.sync_all();
                last_round = Instant::now();
                last_stamp = self.database(|c| data::latest_stamp(c)).unwrap_or(stamp);
            }
        }
    }

    /// Sync with every Mac of the group that is on the network.
    fn sync_all(&self) {
        let _one_at_a_time = locked(&self.outgoing);
        let macs: Vec<(String, Online)> =
            locked(&self.online).iter().filter(|(_, mac)| self.same_group(mac)).map(|(id, m)| (id.clone(), m.clone())).collect();

        for (id, mac) in macs {
            match self.sync_with(&mac) {
                Ok(()) => {
                    locked(&self.errors).remove(&id);
                }
                Err(error) => {
                    locked(&self.errors).insert(id, error.to_string());
                }
            }
        }
        (self.emit)("sync://status", Value::Null);
    }

    fn connect(mac: &Online) -> AppResult<TcpStream> {
        for address in &mac.addresses {
            if let Ok(stream) = TcpStream::connect_timeout(address, Duration::from_secs(3)) {
                let _ = stream.set_read_timeout(Some(NETWORK_TIMEOUT));
                let _ = stream.set_write_timeout(Some(NETWORK_TIMEOUT));
                return Ok(stream);
            }
        }
        Err(rule(format!("Can't reach {}.", mac.name)))
    }

    fn sync_with(&self, mac: &Online) -> AppResult<()> {
        let cipher = self.cipher().ok_or_else(|| rule("This Mac doesn't sync."))?;
        let failed = |e: wire::WireError| rule(format!("Syncing with {} failed: {e}", mac.name));
        let mut stream = Self::connect(mac)?;

        let mine = self.parts();
        wire::send(&mut stream, &cipher, &json!({ "type": "hello", "device": self.device(), "parts": mine }))
            .map_err(failed)?;
        let reply = wire::receive(&mut stream, &cipher).map_err(failed)?;
        self.met(&reply["device"]);

        // Only what both Macs sync.
        let shared = mine.both(Self::their_parts(&reply));
        let digest = self.database(|c| data::digest(c, shared))?;
        if reply["digest"].as_str() != Some(digest.as_str()) {
            let ours = self.database(|c| data::export(c, shared))?;
            wire::send(&mut stream, &cipher, &json!({ "type": "data", "data": ours })).map_err(failed)?;
            let theirs = wire::receive(&mut stream, &cipher).map_err(failed)?;
            let changed = self.database(|c| data::merge(c, &theirs["data"], shared))?;
            if changed {
                self.changed(&mac.name);
            }
        }
        Ok(())
    }

    /// Remember a Mac of the group (from a sync), and when it last synced.
    fn met(&self, device: &Value) {
        let (Some(id), Some(name)) = (device["id"].as_str(), device["name"].as_str()) else { return };
        locked(&self.synced_at).insert(id.to_string(), now_text());
        let mut config = locked(&self.config);
        let known = config.peers.get(id).is_some_and(|peer| peer.name == name);
        if !known {
            config.peers.insert(id.to_string(), KnownPeer { name: name.to_string() });
            drop(config);
            let _ = self.save();
        }
    }

    /// Tell the screens that data came in from another Mac.
    fn changed(&self, from: &str) {
        (self.emit)("sync://changed", json!({ "from": from }));
    }

    fn handle_incoming(&self, mut stream: TcpStream) {
        let _ = stream.set_read_timeout(Some(NETWORK_TIMEOUT));
        let _ = stream.set_write_timeout(Some(NETWORK_TIMEOUT));
        let result = match wire::receive_first(&mut stream) {
            Ok(First::Plain(message)) if message["type"] == "pair" => self.host_pairing(stream, &message),
            Ok(First::Sealed(sealed)) => self.serve_sync(stream, &sealed),
            Ok(_) => Ok(()),
            Err(error) => Err(rule(error.to_string())),
        };
        if let Err(error) = result {
            eprintln!("Sync connection ended: {error}");
        }
    }

    /// The other side of [`Sync::sync_with`].
    fn serve_sync(&self, mut stream: TcpStream, sealed: &[u8]) -> AppResult<()> {
        let failed = |e: wire::WireError| rule(e.to_string());
        // A Mac of another group (or none) can't be understood: just close.
        let cipher = self.cipher().ok_or_else(|| rule("not in a group"))?;
        let hello = wire::open_first(&cipher, sealed).map_err(failed)?;
        let name = hello["device"]["name"].as_str().unwrap_or("Another Mac").to_string();
        self.met(&hello["device"]);

        let mine = self.parts();
        let shared = mine.both(Self::their_parts(&hello));
        let digest = self.database(|c| data::digest(c, shared))?;
        wire::send(&mut stream, &cipher, &json!({ "device": self.device(), "parts": mine, "digest": digest }))
            .map_err(failed)?;

        // The other Mac sends its data only if the digests differ.
        let message = match wire::receive(&mut stream, &cipher) {
            Ok(message) => message,
            Err(wire::WireError::Io(_)) => return Ok(()),
            Err(error) => return Err(failed(error)),
        };
        let (changed, mine) =
            self.database(|c| Ok((data::merge(c, &message["data"], shared)?, data::export(c, shared)?)))?;
        wire::send(&mut stream, &cipher, &json!({ "data": mine })).map_err(failed)?;
        if changed {
            self.changed(&name);
        }
        Ok(())
    }

    fn pairing_open(&self) -> Option<String> {
        let mut pairing = locked(&self.pairing);
        if pairing.as_ref().is_some_and(|p| p.until <= Instant::now() || p.attempts >= PAIRING_ATTEMPTS) {
            *pairing = None;
        }
        pairing.as_ref().map(|p| p.code.clone())
    }

    /// Show a code so another Mac can join, starting a group if there is none.
    pub fn start_pairing(self: &Arc<Self>) -> AppResult<String> {
        {
            let mut config = locked(&self.config);
            if config.group_key.is_none() {
                config.group_key = Some(clock::hex(&clock::random_bytes::<32>()));
            }
        }
        self.save()?;
        self.start()?;

        let number = u32::from_be_bytes(clock::random_bytes::<4>()) % 1_000_000;
        let code = format!("{number:06}");
        *locked(&self.pairing) = Some(OpenPairing { code: code.clone(), until: Instant::now() + PAIRING_TIME, attempts: 0 });
        self.advertise();
        Ok(code)
    }

    pub fn stop_pairing(&self) {
        *locked(&self.pairing) = None;
        self.advertise();
    }

    /// A Mac asking to join, with the code shown here.
    fn host_pairing(&self, mut stream: TcpStream, request: &Value) -> AppResult<()> {
        let failed = |e: wire::WireError| rule(e.to_string());
        let Some(code) = self.pairing_open() else {
            return wire::send_plain(&mut stream, &json!({ "type": "closed" })).map_err(failed);
        };

        let (pairing, message) = Pairing::start(&code);
        wire::send_plain(&mut stream, &json!({ "type": "pair", "device": self.device(), "spake": message }))
            .map_err(failed)?;
        let cipher = pairing.finish(request["spake"].as_str().unwrap_or_default()).map_err(failed)?;

        match wire::receive(&mut stream, &cipher) {
            Ok(confirm) if confirm["type"] == "confirm" => {}
            _ => {
                // A wrong code: count it, and stop after a few.
                if let Some(open) = locked(&self.pairing).as_mut() {
                    open.attempts += 1;
                }
                self.advertise();
                return Err(rule("a Mac tried to join with a wrong code"));
            }
        }

        let key = locked(&self.config).group_key.clone().ok_or_else(|| rule("not in a group"))?;
        // Everything: the joining Mac takes the parts it chose.
        let everything = self.database(|c| data::export(c, data::Parts::ALL))?;
        wire::send(&mut stream, &cipher, &json!({ "group_key": key, "device": self.device(), "data": everything }))
            .map_err(failed)?;

        *locked(&self.pairing) = None;
        self.met(&request["device"]);
        self.advertise();
        (self.emit)("sync://joined", json!({ "name": request["device"]["name"] }));
        Ok(())
    }

    /// Macs on this network that are showing a pairing code.
    pub fn discover(self: &Arc<Self>) -> AppResult<Vec<Value>> {
        self.start()?;
        let mut macs: Vec<Value> = locked(&self.online)
            .iter()
            .filter(|(_, mac)| mac.pairing)
            .map(|(id, mac)| json!({ "id": id, "name": mac.name }))
            .collect();
        macs.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        Ok(macs)
    }

    /// Join the group of the Mac `id`, with the code it shows. Returns its
    /// data, which replaces this Mac's; call [`Sync::joined`] once it has.
    pub fn join(self: &Arc<Self>, id: &str, code: &str) -> AppResult<Joining> {
        let code: String = code.chars().filter(char::is_ascii_digit).collect();
        if code.len() != 6 {
            return Err(rule("Enter the 6-digit code shown on the other Mac."));
        }
        let mac = locked(&self.online).get(id).cloned().ok_or_else(|| rule("That Mac is no longer on this Wi-Fi."))?;
        let wrong_code = || rule("That code didn't work. Check the code on the other Mac and try again.");
        let failed = |e: wire::WireError| rule(format!("Could not join {}: {e}", mac.name));

        let mut stream = Self::connect(&mac)?;
        let (pairing, message) = Pairing::start(&code);
        wire::send_plain(&mut stream, &json!({ "type": "pair", "device": self.device(), "spake": message }))
            .map_err(failed)?;
        let reply = match wire::receive_first(&mut stream).map_err(failed)? {
            First::Plain(reply) if reply["type"] == "pair" => reply,
            First::Plain(_) => return Err(rule(format!("{} isn't showing a code any more. Show a new one.", mac.name))),
            First::Sealed(_) => return Err(rule("Unexpected answer from the other Mac.")),
        };
        let cipher = pairing.finish(reply["spake"].as_str().unwrap_or_default()).map_err(|_| wrong_code())?;
        wire::send(&mut stream, &cipher, &json!({ "type": "confirm" })).map_err(failed)?;
        let welcome = wire::receive(&mut stream, &cipher).map_err(|_| wrong_code())?;

        let group_key = welcome["group_key"].as_str().filter(|k| k.len() == 64).ok_or_else(wrong_code)?.to_string();
        Ok(Joining {
            group_key,
            peer_id: id.to_string(),
            peer_name: mac.name,
            data: welcome["data"].clone(),
        })
    }

    /// Finish joining: this Mac's data has been replaced with the group's
    /// (the parts it syncs).
    pub fn joined(self: &Arc<Self>, joining: &Joining, parts: data::Parts) -> AppResult<()> {
        {
            let mut config = locked(&self.config);
            config.parts = parts;
            config.group_key = Some(joining.group_key.clone());
            config.peers = BTreeMap::from([(joining.peer_id.clone(), KnownPeer { name: joining.peer_name.clone() })]);
        }
        locked(&self.synced_at).insert(joining.peer_id.clone(), now_text());
        self.save()?;
        self.start()?;
        self.advertise();
        Ok(())
    }

    /// Stop syncing on this Mac. Its data stays as it is.
    pub fn leave(&self) -> AppResult<()> {
        {
            let mut config = locked(&self.config);
            config.group_key = None;
            config.peers.clear();
        }
        *locked(&self.pairing) = None;
        self.save()?;
        self.advertise();
        Ok(())
    }

    pub fn sync_now(&self) {
        self.sync_soon();
    }

    /// Choose what this Mac syncs.
    pub fn set_parts(&self, parts: data::Parts) -> AppResult<()> {
        if !parts.any() {
            return Err(rule("Choose at least one thing to sync, or stop syncing on this Mac."));
        }
        locked(&self.config).parts = parts;
        self.save()?;
        self.sync_soon();
        Ok(())
    }

    /// For Settings: whether this Mac syncs, the Macs of its group, and the
    /// pairing code if one is showing.
    pub fn status(&self) -> Value {
        let config = locked(&self.config).clone();
        let online = locked(&self.online).clone();
        let synced_at = locked(&self.synced_at).clone();
        let errors = locked(&self.errors).clone();
        let pairing = self.pairing_open();
        let seconds_left = locked(&self.pairing).as_ref().map(|p| p.until.saturating_duration_since(Instant::now()).as_secs());

        let peers: Vec<Value> = config
            .peers
            .iter()
            .map(|(id, peer)| {
                let on_network = online.get(id).is_some_and(|mac| self.same_group(mac));
                json!({
                    "id": id,
                    "name": online.get(id).map_or(peer.name.clone(), |mac| mac.name.clone()),
                    "online": on_network,
                    "last_synced_at": synced_at.get(id),
                    "error": if on_network { errors.get(id).cloned() } else { None },
                })
            })
            .collect();

        json!({
            "enabled": config.group_key.is_some(),
            "parts": config.parts,
            "device_name": self.device_name,
            "peers": peers,
            "pairing": pairing.map(|code| json!({ "code": code, "seconds_left": seconds_left })),
        })
    }
}

/// What joining a group brings back: its key and data.
pub struct Joining {
    group_key: String,
    peer_id: String,
    pub peer_name: String,
    pub data: Value,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::save_workspace;

    /// A Mac with its own database and sync settings in a temp folder.
    fn mac(name: &str) -> Arc<Sync> {
        let folder = std::env::temp_dir().join(format!("dresscost-sync-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let connection = crate::db::open(&folder.join("dresscost.sqlite")).unwrap();
        let db = Arc::new(Database(Mutex::new(connection)));
        Sync::new(db, Box::new(|_, _| {}), &folder)
    }

    /// How another Mac sees `of` on the network (here, on this computer).
    fn seen(of: &Sync) -> Online {
        let port = locked(&of.running).as_ref().map(|r| r.port).expect("listening");
        Online {
            name: of.device_name.clone(),
            addresses: vec![SocketAddr::from(([127, 0, 0, 1], port))],
            group: locked(&of.config).group_key.as_deref().map(group_tag).unwrap_or_default(),
            pairing: of.pairing_open().is_some(),
            fullname: String::new(),
        }
    }

    fn id(of: &Sync) -> String {
        locked(&of.config).device_id.clone()
    }

    fn workspaces(of: &Sync) -> Vec<String> {
        of.database(|c| {
            let mut s = c.prepare("SELECT name FROM workspaces ORDER BY name")?;
            let names = s.query_map([], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
            Ok(names)
        })
        .unwrap()
    }

    #[test]
    fn pairs_with_a_code_then_syncs_both_ways_over_the_network() {
        let (m1, intel) = (mac("m1"), mac("intel"));
        m1.database(|c| save_workspace(c, None, &json!({ "name": "Art the Vivre" }))).unwrap();
        intel.database(|c| save_workspace(c, None, &json!({ "name": "Replaced" }))).unwrap();

        let code = m1.start_pairing().unwrap();
        locked(&intel.online).insert(id(&m1), seen(&m1));

        // A wrong code gets nothing.
        let wrong = if code == "000000" { "111111" } else { "000000" };
        assert!(intel.join(&id(&m1), wrong).is_err());
        assert!(!intel.enabled());

        let joining = intel.join(&id(&m1), &code).unwrap();
        intel.database(|c| data::replace(c, &joining.data, data::Parts::ALL)).unwrap();
        intel.joined(&joining, data::Parts::ALL).unwrap();
        assert_eq!(workspaces(&intel), ["Art the Vivre"]);
        assert!(m1.pairing_open().is_none(), "a code works once");

        // A change on the M1 reaches the Intel Mac…
        m1.database(|c| save_workspace(c, None, &json!({ "name": "Bespoke" }))).unwrap();
        intel.sync_with(&seen(&m1)).unwrap();
        assert_eq!(workspaces(&intel), ["Art the Vivre", "Bespoke"]);

        // …and one on the Intel Mac reaches the M1.
        intel.database(|c| save_workspace(c, None, &json!({ "name": "Galle shop" }))).unwrap();
        intel.sync_with(&seen(&m1)).unwrap();
        assert_eq!(workspaces(&m1), ["Art the Vivre", "Bespoke", "Galle shop"]);

        // Each remembers the other.
        assert_eq!(m1.status()["peers"][0]["id"], id(&intel));
        assert_eq!(intel.status()["peers"][0]["id"], id(&m1));
    }

    #[test]
    fn a_mac_outside_the_group_cant_sync() {
        let (m1, stranger) = (mac("m1-alone"), mac("stranger"));
        m1.start_pairing().unwrap();
        m1.stop_pairing();
        stranger.start_pairing().unwrap(); // a group of its own

        let mut target = seen(&m1);
        target.group = locked(&stranger.config).group_key.as_deref().map(group_tag).unwrap();
        assert!(stranger.sync_with(&target).is_err());
    }
}
