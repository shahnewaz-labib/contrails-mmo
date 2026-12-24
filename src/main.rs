mod ai;
mod bank;
mod deals;
mod growth;
mod guide;
mod fits;
mod insight;
mod paper;
mod places;
mod sim;
mod slots;
mod world;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sim::{Command, Game, STEPS_PER_DAY, money};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server};

const SAVE: &str = "save.json";
/// Real seconds per game day at speed 1, 2, 3.
const DAY_SECS: [f64; 3] = [3.0, 1.0, 0.35];
/// Names this version of the page, so one left open can tell it's out of date.
static BUILD: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| mark(&[include_bytes!("../web/index.html").as_slice(), include_bytes!("../web/app.js"), include_bytes!("../web/art.js"), include_bytes!("../web/land.js"), include_bytes!("../web/ink.js"), include_bytes!("../web/gl.js"), include_bytes!("../web/style.css"), include_bytes!("../web/wiki.html"), include_bytes!("../web/wiki.js"), include_bytes!("../web/wiki.css")].concat()));
fn mark(bytes: &[u8]) -> String { format!("{:016x}", bytes.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))) }

const SAVE_EVERY: Duration = Duration::from_secs(5);

/// A player in an airline. Whoever holds the key flies the planes.
#[derive(Serialize, Deserialize, Clone)]
struct Seat { key: String, agent: bool }

/// A short code that lets a second device into the same seat.
struct Pairing { code: String, seat: usize, until: Instant, tries: u32 }

/// Everything in save.json.
#[derive(Serialize, Deserialize)]
struct Saved<G> { game: G, seats: Vec<Option<Seat>>, host: Option<usize> }

struct Room {
    game: Game,
    /// One per airline. Empty seats are played by the scripted rivals.
    seats: Vec<Option<Seat>>,
    /// The player who can start a new game and free other seats.
    host: Option<usize>,
    speed: usize,
    speed_by: Option<usize>,
    before_card: usize,
    pairing: Option<Pairing>,
    /// Address for other devices, if playing on the network.
    lan: Option<String>,
    dirty: bool,
    /// Goes up whenever anyone does anything. Starts somewhere new each run.
    changes: u64,
}

type Reply = Result<Value, (u16, String)>;
fn no<T>(code: u16, why: &str) -> Result<T, (u16, String)> { Err((code, why.into())) }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    if let Some(n) = opt("--headless") { return headless(n.parse().expect("--headless needs a number of games")); }

    let port = opt("--port").unwrap_or("8787".into());
    let mut hosts = vec!["127.0.0.1".to_string()];
    let mut lan = None;
    if args.iter().any(|a| a == "--lan") {
        match lan_address() {
            Some(ip) => { lan = Some(format!("http://{ip}:{port}")); hosts.push(ip); }
            None => eprintln!("No local network found, playing on this machine only"),
        }
    }
    let mut room = Room::load();
    room.lan = lan;
    let room = Arc::new(Mutex::new(room));

    let mut workers = vec![];
    for host in hosts {
        let server = Arc::new(Server::http(format!("{host}:{port}")).expect("could not open the port"));
        println!("Playing at http://{host}:{port}");
        for _ in 0..4 {
            let (server, room) = (server.clone(), room.clone());
            workers.push(std::thread::spawn(move || for req in server.incoming_requests() { handle(req, &room); }));
        }
    }
    let ticking = room.clone();
    std::thread::spawn(move || run_clock(ticking));
    for w in workers { let _ = w.join(); }
}

/// This machine's address on the network that leads to the router.
/// Connecting a UDP socket only picks a route; nothing is sent.
fn lan_address() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(s.local_addr().ok()?.ip().to_string())
}

fn clock_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

fn random_bytes() -> [u8; 16] {
    let mut b = [0; 16];
    std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b)).expect("no system randomness");
    b
}

impl Room {
    fn new(game: Game, seats: Vec<Option<Seat>>, host: Option<usize>) -> Room {
        let mut r = Room { game, seats, host, speed: 0, speed_by: None, before_card: 1, pairing: None, lan: None, dirty: false, changes: clock_seed() };
        r.seats.resize(r.game.airlines.len(), None);
        for i in 0..r.seats.len() { r.game.set_ai(i, r.seats[i].is_none()); }
        r
    }

    fn load() -> Room {
        let Ok(bytes) = std::fs::read(SAVE) else { return Room::new(Game::new(clock_seed(), 0), vec![], None) };
        match Room::parse(&bytes) {
            Some(r) => r,
            None => {
                eprintln!("Can't read {SAVE}. Keeping it as save-unreadable.json and starting fresh.");
                let _ = std::fs::rename(SAVE, "save-unreadable.json");
                Room::new(Game::new(clock_seed(), 0), vec![], None)
            }
        }
    }

    fn parse(bytes: &[u8]) -> Option<Room> {
        if let Ok(s) = serde_json::from_slice::<Saved<Game>>(bytes) { return Some(Room::new(s.game.upgraded(), s.seats, s.host)); }
        // Saves from before there were seats hold just the game.
        serde_json::from_slice::<Game>(bytes).ok().map(|g| Room::new(g.upgraded(), vec![], None))
    }

    fn bytes(&self) -> Vec<u8> {
        serde_json::to_vec(&Saved { game: &self.game, seats: self.seats.clone(), host: self.host }).expect("the game always serialises")
    }

    fn seat_of(&self, key: &str) -> Option<usize> {
        self.seats.iter().position(|s| s.as_ref().is_some_and(|s| s.key == key))
    }
    fn is_human(&self, i: usize) -> bool { self.seats[i].as_ref().is_some_and(|s| !s.agent) }
    fn humans(&self) -> Vec<usize> { (0..self.seats.len()).filter(|&i| self.is_human(i)).collect() }
    fn players(&self) -> Vec<Option<&'static str>> {
        self.seats.iter().map(|s| s.as_ref().map(|s| if s.agent { "agent" } else { "human" })).collect()
    }

    fn sit(&mut self, i: usize, agent: bool) -> Value {
        let key: String = random_bytes().iter().map(|b| format!("{b:02x}")).collect();
        self.seats[i] = Some(Seat { key: key.clone(), agent });
        self.game.set_ai(i, false);
        if self.host.is_none() && !agent { self.host = Some(i); }
        json!({"key": key, "airline": i})
    }

    fn stand(&mut self, i: usize) {
        self.seats[i] = None;
        self.game.set_ai(i, true);
        if self.pairing.as_ref().is_some_and(|p| p.seat == i) { self.pairing = None; }
        let left = self.humans();
        if self.host == Some(i) { self.host = left.first().copied(); }
        // Nobody watching: let the world wait.
        if left.is_empty() { self.speed = 0; }
    }

    /// `seat` is who is asking; `local` means they sit at the machine running the game.
    fn post(&mut self, path: &str, v: &Value, seat: Option<usize>, local: bool) -> Reply {
        let boss = local || (seat.is_some() && seat == self.host);
        let which = v["airline"].as_u64().map(|i| i as usize).filter(|&i| i < self.seats.len());
        self.dirty = true;
        self.changes = self.changes.wrapping_add(1);
        match path {
            "/api/join" => {
                if let Some(code) = v["code"].as_str() { return self.pair(code); }
                let Some(i) = which else { return no(400, "Pick an airline") };
                if self.seats[i].is_some() { return no(409, "Someone is already flying that airline"); }
                let reply = self.sit(i, v["agent"].as_bool().unwrap_or(false));
                let t = format!("{} has a new boss.", self.game.airlines[i].name);
                self.game.post("world", Some(i), t);
                Ok(reply)
            }
            "/api/new" => {
                if !boss && !self.humans().is_empty() { return no(403, "Only the host can start a new game"); }
                let Some(pick) = world::CARRIERS.iter().position(|c| v["carrier"] == c.code) else { return no(400, "Pick an airline") };
                // Keep the old game around in case this was a mistake.
                if self.game.steps > 0 && let Err(e) = std::fs::write("save-previous.json", self.bytes()) {
                    eprintln!("could not keep the previous game: {e}");
                }
                let game = Game::new(v["seed"].as_u64().unwrap_or_else(clock_seed), pick);
                *self = Room { lan: self.lan.take(), dirty: true, ..Room::new(game, vec![], None) };
                Ok(self.sit(0, false))
            }
            "/api/release" => {
                if !boss { return no(403, "Only the host can free a seat"); }
                let Some(i) = which else { return no(400, "Pick an airline") };
                self.stand(i);
                Ok(json!({"ok": true}))
            }
            _ => {
                let Some(me) = seat else { return no(401, "Join the game first") };
                match path {
                    "/api/leave" => self.stand(me),
                    "/api/pair" => {
                        let n = u64::from_le_bytes(random_bytes()[..8].try_into().unwrap()) % 1_000_000;
                        let code = format!("{n:06}");
                        self.pairing = Some(Pairing { code: code.clone(), seat: me, until: Instant::now() + Duration::from_secs(300), tries: 0 });
                        return Ok(json!({"code": code}));
                    }
                    "/api/smooth" => println!("drag {v}"),
                    "/api/speed" => {
                        if !self.is_human(me) && !self.humans().is_empty() { return no(403, "People set the speed in this game"); }
                        let Some(s) = v["speed"].as_u64().filter(|&s| s <= 3) else { return no(400, "Speed is 0 to 3") };
                        self.speed = s as usize;
                        self.speed_by = Some(me);
                    }
                    _ => {
                        let cmd: Command = serde_json::from_value(v.clone()).map_err(|e| (400, format!("Bad command: {e}")))?;
                        let answered = matches!(cmd, Command::Choose { .. });
                        self.game.apply(me, cmd).map_err(|e| (400, e))?;
                        // A card only stops the clock for someone playing alone.
                        if answered && self.speed == 0 && self.humans() == [me] { self.speed = self.before_card; }
                    }
                }
                Ok(json!({"ok": true}))
            }
        }
    }

    fn pair(&mut self, code: &str) -> Reply {
        let wrong = "That code isn't right, or it has expired";
        let Some(p) = &mut self.pairing else { return no(403, wrong) };
        p.tries += 1;
        if p.until < Instant::now() || p.tries > 10 { self.pairing = None; return no(403, wrong); }
        if p.code != code.trim() { return no(403, wrong); }
        let seat = p.seat;
        self.pairing = None;
        match &self.seats[seat] { Some(s) => Ok(json!({"key": s.key, "airline": seat})), None => no(403, wrong) }
    }

    /// What anyone can see before joining.
    fn lobby(&self, local: bool) -> Value {
        let g = &self.game;
        json!({
            "day": g.day(), "days": sim::GAME_DAYS, "finished": g.finished, "fresh": g.steps == 0 && self.seats.iter().all(|s| s.is_none()),
            "local": local, "can_start": local || self.humans().is_empty(),
            "airlines": g.airlines.iter().zip(self.players()).map(|(a, p)| json!({
                "name": a.name, "code": a.code(), "color": a.color, "home": world::AIRPORTS[a.home].code, "player": p,
            })).collect::<Vec<_>>(),
        })
    }

    /// Facts that never change, so clients fetch them once.
    fn world() -> Value {
        json!({
            "airports": world::AIRPORTS.iter().map(|a| json!({"code": a.code, "city": a.city, "country": a.country, "lat": a.lat, "lon": a.lon, "size": a.size})).collect::<Vec<_>>(),
            "countries": world::COUNTRIES.as_slice(),
            "carriers": world::CARRIERS.iter().map(|c| json!({"code": c.code, "name": c.name, "home": c.home, "color": c.color})).collect::<Vec<_>>(),
            "kinds": world::KINDS.iter().map(|k| { let s = k.spec(); json!({"kind": k, "name": s.name, "class": s.class, "stage": s.stage, "seats": s.seats, "range": s.range, "speed": s.speed, "price": s.price, "burn": s.burn, "upkeep": s.upkeep, "span": s.span, "best": s.best}) }).collect::<Vec<_>>(),
            "stages": growth::STAGES, "stage_hubs": growth::HUBS,
            "topics": growth::TOPICS.iter().map(|t| json!({"branch": t.branch, "name": t.name, "text": t.text, "cost": t.cost, "days": t.days})).collect::<Vec<_>>(),
            "hub_levels": growth::HUB_LEVELS.map(|l| json!({"name": l.0, "bonus": l.1, "cost": l.2})),
            "mastery": growth::MASTERY.map(|m| json!({"name": m.0, "need": m.1})),
        })
    }

    /// Names what a player would see now. Between days only the money moves, so the name stays the same.
    fn version(&self) -> String { format!("{}.{}", self.changes, self.game.day()) }

    /// Everything a player can see, or just their money if they've already `seen` the rest.
    fn state(&self, me: usize, local: bool, seen: Option<&str>) -> Value {
        let version = self.version();
        if seen == Some(&version) {
            let a = &self.game.airlines[me];
            return json!({"same": true, "cash": a.cash, "net": a.net});
        }
        let mut v = self.game.view(me);
        v["version"] = json!(version);
        v["build"] = json!(*BUILD);
        v["speed"] = json!(self.speed);
        v["speed_by"] = json!(self.speed_by);
        v["day_secs"] = json!(DAY_SECS[self.speed.max(1) - 1]);
        v["players"] = json!(self.players());
        v["host"] = json!(local || self.host == Some(me));
        v["lan"] = json!(self.lan);
        v
    }

    fn tick(&mut self) {
        let humans = self.humans();
        // Playing alone, a dilemma stops the clock. With company it just waits for an answer.
        let solo = if let [i] = humans[..] { Some(i) } else { None };
        let (wars, had_card) = (self.game.wars.len(), solo.is_some_and(|i| self.game.airlines[i].card.is_some()));
        self.game.step();
        self.dirty = true;
        let auto = if self.game.finished { Some(0) }
            else if !had_card && solo.is_some_and(|i| self.game.airlines[i].card.is_some()) { self.before_card = self.speed; Some(0) }
            else if self.game.wars.len() > wars && self.game.wars.last().is_some_and(|w| humans.contains(&w.b)) { Some(1) }
            else { None };
        if let Some(s) = auto { self.speed = s; self.speed_by = None; self.changes = self.changes.wrapping_add(1); }
    }
}

fn run_clock(room: Arc<Mutex<Room>>) {
    let (mut due, mut saved) = (Instant::now(), Instant::now());
    loop {
        let (wait, bytes) = {
            let mut r = room.lock().unwrap();
            let wait = if r.speed == 0 { 0.05 } else { r.tick(); DAY_SECS[r.speed.max(1) - 1] / STEPS_PER_DAY as f64 };
            let write = r.dirty && saved.elapsed() > SAVE_EVERY;
            if write { r.dirty = false; saved = Instant::now(); }
            (wait, write.then(|| r.bytes()))
        };
        if let Some(b) = bytes {
            let tmp = format!("{SAVE}.tmp");
            if let Err(e) = std::fs::write(&tmp, b).and_then(|_| std::fs::rename(&tmp, SAVE)) { eprintln!("autosave failed: {e}"); }
        }
        due += Duration::from_secs_f64(wait);
        let now = Instant::now();
        if due > now { std::thread::sleep(due - now); } else { due = now; }
    }
}

fn handle(mut req: Request, room: &Mutex<Room>) {
    let url = req.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let arg = |k: &str| query.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| p.1);
    let header = |k: &'static str| req.headers().iter().find(|h| h.field.equiv(k)).map(|h| h.value.as_str().to_string()).unwrap_or_default();
    let key = header("Authorization").strip_prefix("Bearer ").unwrap_or("").to_string();
    // Checking the Host name too stops a web page from posing as this machine.
    let host = header("Host");
    let local = req.remote_addr().is_some_and(|a| a.ip().is_loopback())
        && matches!(host.rsplit_once(':').map_or(host.as_str(), |h| h.0), "localhost" | "127.0.0.1");
    let kept = header("If-None-Match");
    // Requiring JSON makes browsers block other sites from posting here.
    let is_json = header("Content-Type").starts_with("application/json");
    let file = |body: &'static [u8], mime: &str| (200, body.to_vec(), mime.to_string());
    let send = |r: Reply| {
        let (code, v) = match r { Ok(v) => (200, v), Err((code, e)) => (code, json!({"error": e})) };
        (code, v.to_string().into_bytes(), "application/json".to_string())
    };

    let (code, body, mime) = match (req.method().clone(), path) {
        (Method::Get, "/") => file(include_bytes!("../web/index.html"), "text/html; charset=utf-8"),
        (Method::Get, "/app.js") => file(include_bytes!("../web/app.js"), "text/javascript; charset=utf-8"),
        (Method::Get, "/art.js") => file(include_bytes!("../web/art.js"), "text/javascript; charset=utf-8"),
        (Method::Get, "/land.js") => file(include_bytes!("../web/land.js"), "text/javascript; charset=utf-8"),
        (Method::Get, "/ink.js") => file(include_bytes!("../web/ink.js"), "text/javascript; charset=utf-8"),
        (Method::Get, "/gl.js") => file(include_bytes!("../web/gl.js"), "text/javascript; charset=utf-8"),
        (Method::Get, "/style.css") => file(include_bytes!("../web/style.css"), "text/css; charset=utf-8"),
        (Method::Get, "/wiki") => file(include_bytes!("../web/wiki.html"), "text/html; charset=utf-8"),
        (Method::Get, "/wiki.js") => file(include_bytes!("../web/wiki.js"), "text/javascript; charset=utf-8"),
        (Method::Get, "/wiki.css") => file(include_bytes!("../web/wiki.css"), "text/css; charset=utf-8"),
        (Method::Get, "/figtree.woff2") => file(include_bytes!("../web/figtree.woff2"), "font/woff2"),
        (Method::Get, "/borders.json") => file(include_bytes!("../web/borders.json"), "application/json"),
        (Method::Get, "/countries.json") => file(include_bytes!("../web/countries.json"), "application/json"),
        (Method::Get, "/api/world") => send(Ok(Room::world())),
        // The wiki needs no seat: it knows the rules, not the game.
        (Method::Get, "/api/rules") => send(Ok(guide::rules())),
        (Method::Get, "/api/busiest") => send(arg("from").and_then(world::airport).map(guide::busiest).ok_or((400, "Say which airport".to_string()))),
        (Method::Get, "/api/calc") => send(match (arg("a").and_then(world::airport), arg("b").and_then(world::airport)) {
            (Some(a), Some(b)) if a != b => {
                let number = |k: &str, or: f64, lo: f64, hi: f64| arg(k).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(or).clamp(lo, hi);
                let service = arg("service").and_then(|s| serde_json::from_value(json!(s)).ok()).unwrap_or_default();
                Ok(guide::calculate(a, b, number("size", 0.0, 0.0, 150.0), number("fare", 1.0, 0.5, 1.6), service))
            }
            _ => no(400, "Need two different airports"),
        }),
        (Method::Get, "/api/lobby") => send(Ok(room.lock().unwrap().lobby(local))),
        (Method::Get, "/api/state" | "/api/quote" | "/api/ideas" | "/api/fits" | "/api/slots" | "/api/history" | "/api/deal" | "/api/paper") => {
            let r = room.lock().unwrap();
            send(match (r.seat_of(&key), path) {
                (None, _) => no(401, "Join the game first"),
                (Some(me), "/api/state") => Ok(r.state(me, local, arg("seen"))),
                (Some(_), "/api/history") => Ok(json!({"day": r.game.day(), "worth": r.game.airlines.iter().map(|a| &a.worth).collect::<Vec<_>>()})),
                (Some(_), "/api/paper") => {
                    let papers = &r.game.papers;
                    let want = arg("no").and_then(|n| n.parse::<usize>().ok());
                    match papers.iter().rev().find(|p| want.is_none_or(|n| p.no == n)) {
                        Some(p) => { let mut v = json!(p); v["first"] = json!(papers[0].no); v["last"] = json!(papers[papers.len() - 1].no); Ok(v) }
                        None => no(404, "No such issue"),
                    }
                }
                (Some(me), "/api/deal") => match (arg("with").and_then(|w| w.parse::<usize>().ok()), arg("deal").and_then(|d| serde_json::from_value(json!(d)).ok())) {
                    (Some(with), Some(deal)) if with != me && with < r.game.airlines.len() => Ok(r.game.deal_view(me, with, deal)),
                    _ => no(400, "Say who with and which deal"),
                },
                (Some(me), "/api/slots") => arg("airport").and_then(world::airport).map(|ap| r.game.slots_view(me, ap)).ok_or((400, "Say which airport".to_string())),
                (Some(me), "/api/ideas") => Ok(r.game.ideas(me)),
                (Some(me), "/api/fits") => arg("plane").and_then(|p| p.parse().ok()).and_then(|p| r.game.fits(me, p)).ok_or((404, "That isn't your plane".to_string())),
                (Some(me), _) => match (arg("a").and_then(world::airport), arg("b").and_then(world::airport)) {
                    (Some(a), Some(b)) if a != b => {
                        let service = arg("service").and_then(|s| serde_json::from_value(json!(s)).ok());
                        let plan = arg("fare").and_then(|f| f.parse::<f64>().ok()).filter(|f| f.is_finite()).map(|f| sim::Plan { fare: f.clamp(0.5, 1.6), service: service.unwrap_or_default() });
                        Ok(r.game.quote(me, a, b, arg("cargo") == Some("1"), plan))
                    }
                    _ => no(400, "Need two different airports"),
                },
            })
        }
        (Method::Post, "/api/join" | "/api/leave" | "/api/release" | "/api/pair" | "/api/new" | "/api/speed" | "/api/smooth" | "/api/cmd") => {
            let mut text = String::new();
            let read = std::io::Read::read_to_string(&mut std::io::Read::take(req.as_reader(), 65536), &mut text);
            send(match serde_json::from_str::<Value>(&text) {
                _ if !is_json => no(400, "Send application/json"),
                Ok(v) if read.is_ok() => { let mut r = room.lock().unwrap(); let seat = r.seat_of(&key); r.post(path, &v, seat, local) }
                _ => no(400, "Unreadable request"),
            })
        }
        _ => send(no(404, "Not found")),
    };
    let head = Header::from_bytes("Content-Type", mime).unwrap();
    if path.starts_with("/api/") || code != 200 {
        let fresh = Header::from_bytes("Cache-Control", "no-store").unwrap();
        let _ = req.respond(Response::from_data(body).with_status_code(code).with_header(head).with_header(fresh));
        return;
    }
    // Browsers keep the page's files and ask each time whether they've changed.
    let mark = format!("\"{}\"", mark(&body));
    let (code, body) = if kept == mark { (304, vec![]) } else { (200, body) };
    let check = Header::from_bytes("Cache-Control", "no-cache").unwrap();
    let tag = Header::from_bytes("ETag", mark).unwrap();
    let _ = req.respond(Response::from_data(body).with_status_code(code).with_header(head).with_header(check).with_header(tag));
}

/// Play whole games with every seat scripted, to check the balance.
fn headless(games: u64) {
    let read = std::env::args().any(|a| a == "--papers");
    for seed in 1..=games {
        let mut g = Game::new(seed, 0);
        g.airlines[0].ai = true;
        let mut seen = std::collections::BTreeMap::<String, u32>::new();
        let mut last = 0;
        while !g.finished {
            g.step();
            for n in g.news.iter().filter(|n| n.id > last) { if n.text.contains("hands over") || n.text.contains("their fare war is over") { *seen.entry("squeezed".into()).or_default() += 1; } if n.text.contains("It wants a slot") { *seen.entry("squeeze".into()).or_default() += 1; } *seen.entry(n.kind.clone()).or_default() += 1; }
            last = g.news.last().map_or(last, |n| n.id);
            if let Some(p) = g.papers.last().filter(|p| read && p.day == g.day() && g.steps % STEPS_PER_DAY as u64 == 0) {
                println!("\n=== {seed}/{} day {} | {}", p.no, p.day, p.advert);
                for s in &p.stories { println!("  [{}] {} -- {}", s.icon, s.head, s.text); }
                println!("  quote {:?} | {:?}\n  letters {:?}", p.quote, p.numbers, p.letters);
            }
            if g.steps % (180 * STEPS_PER_DAY as u64) == 0 {
                let full = (0..world::AIRPORTS.len()).filter(|&i| g.used_slots(i) >= g.slots[i]).count();
                let hot = g.routes.iter().filter(|r| g.routes.iter().any(|s| s.rivals(r))).count();
                println!("  day {}: {full} full airports, {hot} of {} routes contested", g.day(), g.routes.len());
            }
            if g.steps % (365 * STEPS_PER_DAY as u64) == 0 {
                println!("seed {seed} year {}", g.day() / 365);
                for i in 0..g.airlines.len() {
                    let a = &g.airlines[i];
                    let mine: Vec<_> = g.routes.iter().filter(|r| r.airline == i).collect();
                    println!("  {:16} stage {} hubs {} lab {:2} wings {:2} value {:>8} cash {:>8} debt {:>7} net/d {:>7} routes {:2} planes {:2} rep {:2.0} trust {:2.0} load {:.2} short {:2} size {:.1}",
                        a.name, a.stage, a.hubs.len(), a.done.len(), a.wings, money(g.value(i)), money(a.cash), money(a.debt), money(a.net), mine.len(),
                        g.planes.iter().filter(|p| p.airline == i).count(), a.rep, a.trust,
                        mine.iter().map(|r| r.load).sum::<f64>() / mine.len().max(1) as f64,
                        mine.iter().filter(|r| world::distance(r.a, r.b) < 1200.0).count(), a.size);
                }
            }
        }
        for deal in [sim::Deal::Codeshare, sim::Deal::NonCompete] {
            let list: Vec<_> = g.pacts.iter().filter(|p| p.deal == deal).collect();
            println!("  {} {}: {}", list.len(), deal.name(), list.iter().map(|p| format!("{}-{} {}", g.airlines[p.a].code(), g.airlines[p.b].code(), money(p.pay))).collect::<Vec<_>>().join(", "));
        }
        println!("  partners' travellers {:.0} of {:.0} a day", g.routes.iter().map(|r| r.shared).sum::<f64>() / 2.0, g.routes.iter().map(|r| r.pax + r.linked).sum::<f64>());
        println!("  events {seen:?}, full airports {}", (0..world::AIRPORTS.len()).filter(|&i| g.used_slots(i) >= g.slots[i]).count());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Deal;

    fn played(seed: u64, days: u32) -> Game {
        let mut g = Game::new(seed, 0);
        g.airlines[0].ai = true;
        for _ in 0..days * STEPS_PER_DAY { g.step(); }
        g
    }
    /// A new game with everyone past the turboprop stage.
    fn grown() -> Game {
        let mut g = Game::new(1, 0);
        for a in &mut g.airlines { a.stage = 2; }
        g
    }
    fn open(a: &str, b: &str) -> Command { Command::OpenRoute { a: a.into(), b: b.into(), kind: world::Kind::A320, borrow: false, fare: None, service: growth::Service::Comfort } }

    /// Every command is listed on the wiki's API page.
    #[test]
    fn the_wiki_lists_every_command() {
        let (sim, wiki) = (include_str!("sim.rs"), include_str!("../web/wiki.js"));
        let list = sim.split("pub enum Command {").nth(1).unwrap().split("\n}").next().unwrap();
        let mut seen = 0;
        for line in list.lines().map(str::trim).filter(|l| l.starts_with(char::is_uppercase)) {
            let name: String = line.chars().take_while(|c| c.is_alphanumeric()).collect();
            let snake: String = name.chars().enumerate().flat_map(|(i, c)| if c.is_uppercase() && i > 0 { vec!['_', c.to_ascii_lowercase()] } else { vec![c.to_ascii_lowercase()] }).collect();
            assert!(wiki.contains(&format!("['{snake}', ")), "the wiki doesn't mention {snake}");
            seen += 1;
        }
        assert!(seen > 25);
    }

    /// The calculator is the game's own economy: it agrees with the quote a new airline gets.
    #[test]
    fn the_calculator_matches_the_game() {
        let g = Game::new(5, 0);
        let (a, b) = (world::airport("DAC").unwrap(), world::airport("CCU").unwrap());
        let real = g.estimates(0, a, b, false, None);
        let v = guide::calculate(a, b, 0.0, 1.0, growth::Service::Comfort);
        for (i, k) in world::KINDS.iter().enumerate().filter(|(_, k)| !k.cargo()) {
            assert!((v["kinds"][i]["profit"].as_f64().unwrap() - real[i].profit).abs() < 1.0, "{}", k.spec().name);
        }
        assert!(guide::rules()["goals"][5].as_array().unwrap().is_empty());
    }

    #[test]
    fn unchanged_state_is_not_sent_twice() {
        let mut r = Room::new(Game::new(5, 0), vec![], None);
        let v = r.version();
        assert_eq!(r.state(0, false, Some(&v))["same"], true);
        assert!(r.state(0, false, None)["routes"].is_array());
        let _ = r.post("/api/speed", &json!({"speed": 1}), Some(0), true);
        assert!(r.state(0, false, Some(&v))["routes"].is_array());
        let v = r.version();
        for _ in 0..STEPS_PER_DAY { r.game.step(); }
        assert!(r.state(0, false, Some(&v))["routes"].is_array());
    }

    #[test]
    fn same_seed_same_game() {
        let (a, b) = (played(7, 400), played(7, 400));
        assert_eq!(serde_json::to_string(&a).unwrap(), serde_json::to_string(&b).unwrap());
    }

    #[test]
    fn world_stays_consistent() {
        for seed in 1..=5 {
            let mut g = Game::new(seed, 0);
            g.airlines[0].ai = true;
            while !g.finished {
                g.step();
                for ap in 0..world::AIRPORTS.len() { assert!(g.used_slots(ap) <= g.slots[ap], "airport {ap} oversold on day {}", g.day()); }
                for p in &g.planes { if let Some(id) = p.route { assert!(g.routes.iter().any(|r| r.id == id && r.airline == p.airline)); } }
                for a in &g.airlines { assert!(a.cash.is_finite() && (0.0..=100.0).contains(&a.rep)); }
            }
        }
    }

    /// Nobody scripted, so only the test acts.
    #[test]
    fn a_paper_comes_out_every_month() {
        let g = played(3, 95);
        assert_eq!(g.papers.iter().map(|p| p.day).collect::<Vec<_>>(), [30, 60, 90]);
        for p in &g.papers {
            assert!((2..=4).contains(&p.stories.len()) && p.letters.len() == g.airlines.len() && p.table[0].rank == 1);
            assert!(p.stories.iter().all(|s| !s.head.contains("a rival") && !s.text.is_empty()), "{:?}", p.stories.iter().map(|s| &s.head).collect::<Vec<_>>());
        }
        // Only news from after the last issue waits for the next, and nothing private does.
        assert!(g.desk.iter().all(|n| n.day >= 90 && n.only.is_none()));
        // A game saved before there was a paper prints from its recent news.
        let mut old = played(3, 115);
        (old.papers, old.desk) = (vec![], vec![]);
        for _ in 0..5 * STEPS_PER_DAY { old.step(); }
        assert_eq!((old.papers.len(), old.papers[0].no), (1, 4));
    }

    #[test]
    fn losing_routes_say_why() {
        let g = played(4, 200);
        let mut seen = 0;
        for me in 0..g.airlines.len() {
            for r in g.view(me)["routes"].as_array().unwrap().iter().filter(|r| r["airline"] == me) {
                // Only routes in the red, and always with a reason.
                assert_eq!(r["why"].is_object(), r["profit"].as_f64().unwrap() < 0.0);
                if r["why"].is_object() { seen += 1; assert!((1..=3).contains(&r["why"]["reasons"].as_array().unwrap().len()) && r["why"]["tips"].as_array().unwrap().len() <= 2); }
            }
        }
        assert!(seen > 0);
        // Rivals' routes give nothing away.
        assert!(g.view(0)["routes"].as_array().unwrap().iter().all(|r| r["airline"] == 0 || r["why"].is_null()));
    }

    #[test]
    fn a_cheap_full_route_is_told_to_charge_more() {
        let mut g = quiet();
        g.apply(0, open("DAC", "DXB")).unwrap();
        let id = g.routes.last().unwrap().id;
        g.apply(0, Command::SetFare { route: id, fare: 0.5 }).unwrap();
        for _ in 0..14 * STEPS_PER_DAY { g.step(); }
        let r = g.routes.iter().find(|r| r.id == id).unwrap();
        let why = g.insight(&g.lookup(), r);
        assert!(why["reasons"].to_string().contains("You charge") && why["tips"][0].as_str().unwrap().starts_with("Raise the fare"), "{why}");
    }

    #[test]
    fn debt_gets_dearer_and_falls_due() {
        let mut g = quiet();
        assert!((bank::rate(0.0, 1e7) - 0.08).abs() < 1e-9 && (bank::rate(1e7, 1e7) - 0.25).abs() < 1e-9 && bank::rate(5e6, 1e7) < 0.13);
        g.apply(0, Command::Borrow { amount: 10e6 }).unwrap();
        let more = g.credit(0) + 1e6;
        assert!(g.apply(0, Command::Borrow { amount: more }).is_err());
        for _ in 0..30 * STEPS_PER_DAY { g.step(); }
        assert!((g.airlines[0].debt - 9.8e6).abs() < 1.0);
    }

    #[test]
    fn the_bank_calls_then_takes_planes() {
        let mut g = quiet();
        g.airlines[0].cash = 200e6;
        for _ in 0..6 { g.apply(0, Command::BuyPlanes { kind: world::Kind::Atr72, count: 1, borrow: false }).unwrap(); }
        g.apply(0, open("DAC", "CCU")).unwrap();
        let debt = g.limit(0) * 1.1;
        (g.airlines[0].debt, g.airlines[0].cash) = (debt, 20e6);
        let planes = |g: &Game| g.planes.iter().filter(|p| p.airline == 0).count();
        let had = planes(&g);
        for _ in 0..STEPS_PER_DAY { g.step(); }
        assert!(g.airlines[0].called.is_some() && g.credit(0) == 0.0);
        // Paying up in time ends it.
        let mut paid: Game = serde_json::from_value(serde_json::to_value(&g).unwrap()).unwrap();
        let over = paid.over(0);
        paid.apply(0, Command::Repay { amount: over + 1.0 }).unwrap();
        for _ in 0..31 * STEPS_PER_DAY { paid.step(); }
        assert!(paid.airlines[0].called.is_none() && planes(&paid) == had);
        for _ in 0..31 * STEPS_PER_DAY { g.step(); }
        assert!(planes(&g) < had && planes(&g) >= had / 2 && g.airlines[0].debt < debt * 0.95);
        // Parked planes go before working ones.
        assert!(g.routes.iter().any(|r| r.airline == 0));
    }

    #[test]
    fn bankruptcy_hurts_and_leaves_a_way_back() {
        let mut g = played(2, 60);
        g.airlines[0].ai = false;
        (g.airlines[0].cash, g.airlines[0].debt) = (-50e6, 40e6);
        let (worth, rep) = (g.value(0) , g.airlines[0].rep);
        g.airlines[0].red_days = 29;
        for _ in 0..STEPS_PER_DAY { g.step(); }
        let a = &g.airlines[0];
        assert!(a.busts == 1 && a.cash > 4e6 && a.rep < rep - 15.0 && g.credit(0) == 0.0 && a.debt <= g.limit(0) * 0.91, "{} {}", a.debt, worth);
        assert!(g.apply(0, Command::Borrow { amount: 1e6 }).unwrap_err().contains("bankruptcy"));
    }

    fn quiet() -> Game { let mut g = grown(); for a in &mut g.airlines { a.ai = false; } g }
    fn offer(from: usize, to: usize, deal: Deal, pay: f64, stay: (deals::Stay, deals::Stay)) -> sim::Offer { sim::Offer { id: 1, from, to, deal, expires: 99, pay, stay, counter: false } }

    #[test]
    fn non_compete_blocks_until_broken() {
        let mut g = quiet();
        g.apply(1, open("DXB", "DAC")).unwrap();
        let (dac, dxb) = (world::airport("DAC").unwrap(), world::airport("DXB").unwrap());
        g.sign(offer(0, 1, Deal::NonCompete, 0.0, (deals::Stay { routes: vec![(dac.min(dxb), dac.max(dxb))], hub: Some(dxb) }, Default::default())));
        assert!(g.apply(0, open("DAC", "DXB")).unwrap_err().contains("non-compete"));
        assert_eq!(g.barred_hub(0, dxb), Some(1));
        assert_eq!(g.barred_hub(1, dxb), None);
        let trust = g.airlines[0].trust;
        g.apply(0, Command::BreakDeal { with: 1, deal: Deal::NonCompete }).unwrap();
        assert!(g.airlines[0].trust < trust);
        g.apply(0, open("DAC", "DXB")).unwrap();
        g.apply(0, Command::DeclareWar { on: 1, demand: None }).unwrap();
        g.apply(1, Command::Concede { to: 0 }).unwrap();
        assert!(g.routes.iter().all(|r| r.airline == 0) && g.truce(0, 1));
    }

    /// Dubai's airline holds a slot at Singapore, which is full. Biman flies to both ends of nothing yet.
    fn slot_game() -> (Game, usize) {
        let mut g = quiet();
        for a in &mut g.airlines { a.cash = 500e6; }
        g.apply(1, open("DXB", "SIN")).unwrap();
        let sin = world::airport("SIN").unwrap();
        g.slots[sin] = 1;
        (g, sin)
    }

    #[test]
    fn a_slot_can_be_bought() {
        let (mut g, sin) = slot_game();
        assert!(g.apply(0, open("DAC", "SIN")).unwrap_err().contains("no free slots"));
        g.apply(0, Command::AskSlot { from: 1, airport: "SIN".into(), pay: 5e6 }).unwrap();
        assert!(g.apply(0, Command::AskSlot { from: 1, airport: "SIN".into(), pay: 6e6 }).is_err(), "one offer at a time");
        let id = g.slot_asks[0].id;
        assert!(g.apply(0, Command::AnswerSlot { ask: id, accept: true }).is_err(), "only the owner can say yes");
        g.apply(1, Command::PriceSlot { ask: id, pay: 30e6 }).unwrap();
        let (id, cash) = (g.slot_asks[0].id, (g.airlines[0].cash, g.airlines[1].cash));
        assert!(g.apply(0, Command::PriceSlot { ask: id, pay: 1.0 }).is_err(), "the owner's price is final");
        g.apply(0, Command::AnswerSlot { ask: id, accept: true }).unwrap();
        assert_eq!((g.airlines[0].cash, g.airlines[1].cash), (cash.0 - 30e6, cash.1 + 30e6));
        assert!(!g.routes.iter().any(|r| r.airline == 1) && g.auctions.is_empty() && g.used_slots(sin) == 1);
        g.apply(0, open("DAC", "SIN")).unwrap();
        assert!(g.held.is_empty() && g.used_slots(sin) == 1);
    }

    #[test]
    fn a_refusal_stands_and_a_broke_buyer_gets_nothing() {
        let (mut g, _) = slot_game();
        assert!(g.apply(0, Command::AskSlot { from: 1, airport: "SIN".into(), pay: f64::NAN }).is_err());
        assert!(g.apply(0, Command::AskSlot { from: 1, airport: "DXB".into(), pay: 1e6 }).is_err(), "hubs have no slots to sell");
        g.apply(0, Command::AskSlot { from: 1, airport: "SIN".into(), pay: 400e6 }).unwrap();
        let id = g.slot_asks[0].id;
        g.airlines[0].cash = 1e6;
        assert!(g.apply(1, Command::AnswerSlot { ask: id, accept: true }).is_err());
        assert!(g.routes.iter().any(|r| r.airline == 1), "nothing moves unless it's paid for");
        g.apply(1, Command::AnswerSlot { ask: id, accept: false }).unwrap();
        g.airlines[0].cash = 500e6;
        assert!(g.apply(0, Command::AskSlot { from: 1, airport: "SIN".into(), pay: 400e6 }).unwrap_err().contains("just said no"));
        for _ in 0..30 * STEPS_PER_DAY { g.step(); }
        g.apply(0, Command::AskSlot { from: 1, airport: "SIN".into(), pay: 10e6 }).unwrap();
    }

    #[test]
    fn a_squeeze_hurts_both_and_never_forces() {
        let (mut g, sin) = slot_game();
        for _ in 0..12 * STEPS_PER_DAY { g.step(); }
        let demand = || Command::DeclareWar { on: 1, demand: Some("SIN".into()) };
        assert!(g.apply(0, demand()).unwrap_err().contains("both ends"));
        // Fly to both ends of their route, and connections through Dhaka undercut it.
        g.slots[sin] = 2;
        g.apply(0, open("DAC", "SIN")).unwrap();
        g.apply(0, open("DAC", "DXB")).unwrap();
        for _ in 0..12 * STEPS_PER_DAY { g.step(); }
        let (them, us, hit) = g.squeeze_cost(0, 1);
        assert!(them > 1e3 && us > 0.0 && us < them && hit.len() == 1, "{them} {us} {hit:?}");
        let calm = g.clone();
        g.apply(0, demand()).unwrap();
        let fare = |g: &Game| { let r = g.routes.iter().find(|r| r.airline == 1).unwrap(); g.fare_now(&g.lookup(), r) };
        assert!(fare(&calm) > 0.9 && fare(&g) < 0.7);
        let mut peace = calm.clone();
        for _ in 0..5 * STEPS_PER_DAY { g.step(); peace.step(); }
        for i in [0, 1] { assert!(g.airlines[i].cash < peace.airlines[i].cash, "both pay for it"); }
        // Giving in hands over the slot.
        let mut lost = g.clone();
        lost.apply(1, Command::Concede { to: 0 }).unwrap();
        assert!(lost.held.iter().any(|h| (h.airline, h.airport) == (0, sin)) && !lost.routes.iter().any(|r| r.airline == 1) && lost.truce(0, 1));
        // Selling ends it too.
        let mut sold = g.clone();
        sold.apply(1, Command::SellSlot { to: 0, airport: "SIN".into(), pay: 20e6 }).unwrap();
        let ask = sold.slot_asks[0].id;
        sold.apply(0, Command::AnswerSlot { ask, accept: true }).unwrap();
        assert!(sold.wars.is_empty() && sold.held.len() == 1);
        // Sitting it out costs money, but the slot stays.
        for _ in 0..90 * STEPS_PER_DAY { g.step(); }
        assert!(g.wars.is_empty() && g.held.is_empty() && fare(&g) > 0.9 && g.routes.iter().any(|r| r.airline == 1));
    }

    #[test]
    fn offers_are_answered_countered_and_signed() {
        let mut g = quiet();
        // Nothing to share yet: they have no routes.
        assert!(g.apply(0, Command::Propose { to: 1, deal: Deal::Codeshare, pay: 0.0 }).is_err());
        g.offers.push(offer(1, 0, Deal::Codeshare, 0.0, Default::default()));
        assert!(g.apply(2, Command::Respond { offer: 1, accept: true }).is_err());
        assert!(g.apply(0, Command::Counter { offer: 1, pay: f64::NAN, free: false }).is_err());
        g.apply(0, Command::Counter { offer: 1, pay: 8e3, free: false }).unwrap();
        let o = g.offers[0].clone();
        assert!((o.from, o.to, o.pay, o.counter) == (0, 1, -8e3, true));
        assert!(g.apply(1, Command::Counter { offer: o.id, pay: 0.0, free: false }).is_err());
        g.apply(1, Command::Respond { offer: o.id, accept: true }).unwrap();
        // The money moves, and stops when the deal runs out without costing anyone trust.
        let (a, b) = (g.airlines[0].cash, g.airlines[1].cash);
        for _ in 0..STEPS_PER_DAY { g.step(); }
        assert!(((g.airlines[0].cash - a) - (g.airlines[1].cash - b) - 16e3).abs() < 2e3);
        for _ in 0..deals::TERM * STEPS_PER_DAY { g.step(); }
        assert!(g.pacts.is_empty() && g.airlines[0].trust >= 50.0);
    }

    #[test]
    fn partners_are_limited_and_fill_each_others_seats() {
        let mut g = quiet();
        for i in 1..=deals::PARTNERS { g.sign(offer(0, i, Deal::Codeshare, 0.0, Default::default())); }
        assert!(g.check_deal(0, 5, Deal::Codeshare).unwrap_err().contains("limit"));
        let mut g = played(3, 500);
        g.pacts.clear();
        let look = g.lookup();
        let (x, y) = (0..9).flat_map(|x| (0..x).map(move |y| (y, x))).max_by(|&(a, b), &(c, d)| { let v = |p, q| g.flows(&look, p, q, &mut g.spare()).iter().map(|f| f.people).sum::<f64>(); v(a, b).total_cmp(&v(c, d)) }).unwrap();
        let w = g.worth(&look, x, y, Deal::Codeshare);
        assert!(w.gain.0 > 0.0 && w.gain.1 > 0.0 && w.meet.is_some());
        g.sign(offer(x, y, Deal::Codeshare, 0.0, Default::default()));
        g.connect(); g.share_travellers();
        assert!(g.routes.iter().any(|r| r.airline == x && r.shared > 0.0) && g.routes.iter().any(|r| r.airline == y && r.shared > 0.0));
        assert!(g.routes.iter().all(|r| r.via <= (r.seats - r.pax).max(0.0) + 1e-6));
    }

    #[test]
    fn outbid_money_comes_back() {
        let mut g = Game::new(1, 0);
        let ap = world::airport("CGP").unwrap();
        g.auctions.push(sim::Auction { airport: ap, bid: 1e6, leader: None, ends: 5 });
        let cash = g.airlines[0].cash;
        g.apply(0, Command::Bid { airport: "CGP".into(), amount: 1e6 }).unwrap();
        assert!(g.apply(1, Command::Bid { airport: "CGP".into(), amount: 1.05e6 }).is_err());
        g.apply(1, Command::Bid { airport: "CGP".into(), amount: 2e6 }).unwrap();
        assert_eq!(g.airlines[0].cash, cash);
    }

    fn join(r: &mut Room, airline: usize) -> String {
        r.post("/api/join", &json!({"airline": airline}), None, false).unwrap()["key"].as_str().unwrap().to_string()
    }

    #[test]
    fn seats_are_private_and_return_to_the_script() {
        let mut r = Room::new(Game::new(1, 0), vec![], None);
        assert!(r.game.airlines.iter().all(|a| a.ai));
        let (a, b) = (join(&mut r, 0), join(&mut r, 2));
        assert_ne!(a, b);
        assert_eq!((r.seat_of(&a), r.seat_of(&b), r.seat_of(""), r.host), (Some(0), Some(2), None, Some(0)));
        assert_eq!(r.post("/api/join", &json!({"airline": 0}), None, false).unwrap_err().0, 409);
        assert_eq!(r.post("/api/cmd", &json!({"type": "set_upkeep", "level": "lean"}), None, false).unwrap_err().0, 401);
        // Naming another airline in the body changes nothing.
        r.post("/api/cmd", &json!({"type": "set_upkeep", "level": "lean", "airline": 0}), Some(2), false).unwrap();
        assert!(r.game.airlines[0].upkeep == sim::Upkeep::Standard && r.game.airlines[2].upkeep == sim::Upkeep::Lean);
        // Only the host, or the machine running the game, may reset or free seats.
        assert_eq!(r.post("/api/new", &json!({"carrier": "EK"}), Some(2), false).unwrap_err().0, 403);
        assert_eq!(r.post("/api/release", &json!({"airline": 0}), Some(2), false).unwrap_err().0, 403);
        r.post("/api/leave", &json!({}), Some(0), false).unwrap();
        assert!(r.game.airlines[0].ai && r.host == Some(2) && r.seat_of(&a).is_none());
    }

    #[test]
    fn pairing_code_works_once() {
        let mut r = Room::new(Game::new(1, 0), vec![], None);
        let key = join(&mut r, 1);
        let code = r.post("/api/pair", &json!({}), Some(1), false).unwrap()["code"].clone();
        assert!(r.post("/api/join", &json!({"code": "nope"}), None, false).is_err());
        assert_eq!(r.post("/api/join", &json!({"code": code}), None, false).unwrap()["key"], key);
        assert!(r.post("/api/join", &json!({"code": code}), None, false).is_err());
    }

    #[test]
    fn saves_keep_seats_and_old_saves_still_load() {
        let mut r = Room::new(played(3, 50), vec![], None);
        let key = join(&mut r, 3);
        let back = Room::parse(&r.bytes()).unwrap();
        assert!(back.seat_of(&key) == Some(3) && !back.game.airlines[3].ai && back.game.steps == r.game.steps);
        let old = Room::parse(&serde_json::to_vec(&played(3, 50)).unwrap()).unwrap();
        assert!(old.game.day() == 50 && old.humans().is_empty());
    }

    #[test]
    fn cards_stop_the_clock_only_when_alone() {
        for (company, speed) in [(false, 0), (true, 3)] {
            let mut r = Room::new(grown(), vec![], None);
            join(&mut r, 0);
            if company { join(&mut r, 1); }
            r.game.apply(0, open("DAC", "DXB")).unwrap();
            r.speed = 3;
            while r.game.airlines[0].card.is_none() { r.tick(); assert!(r.game.day() < 60); }
            assert_eq!(r.speed, speed);
        }
    }

    #[test]
    fn ideas_can_be_bought_as_quoted() {
        let mut g = played(5, 200);
        for who in 0..world::SEATS {
            let ideas = g.ideas(who);
            let Some(i) = ideas.as_array().unwrap().first() else { continue };
            let (cash, debt) = (g.airlines[who].cash, g.airlines[who].debt);
            let kind = serde_json::from_value(i["kind"].clone()).unwrap();
            let cmd = match i["route"].as_u64() {
                Some(r) => Command::AddPlane { route: r as u32, kind, borrow: true },
                None => {
                    let code = |k: &str| world::AIRPORTS[i[k].as_u64().unwrap() as usize].code.to_string();
                    Command::OpenRoute { a: code("a"), b: code("b"), kind, borrow: true, fare: None, service: growth::Service::Comfort }
                }
            };
            g.apply(who, cmd).unwrap();
            let a = &g.airlines[who];
            assert!((a.debt - debt - i["loan"].as_f64().unwrap()).abs() < 1.0);
            assert!((cash + a.debt - debt - i["cost"].as_f64().unwrap() - a.cash).abs() < 1.0 && a.cash > -1.0);
        }
    }

    #[test]
    fn a_parked_plane_is_shown_where_it_can_go() {
        let mut g = played(5, 200);
        let (mut opened, mut joined) = (0, 0);
        for who in 0..world::SEATS {
            let Some(id) = g.planes.iter().find(|p| p.airline == who && !p.kind.cargo()).map(|p| p.id) else { continue };
            let k = g.planes.iter().position(|p| p.id == id).unwrap();
            g.planes[k].route = None;
            g.airlines[who].cash += 50e6;
            let f = g.fits(who, id).unwrap();
            assert_eq!(f["hubs"].as_array().unwrap().len(), g.airlines[who].hubs.len());
            let list = f["routes"].as_array().unwrap();
            assert!(list.windows(2).all(|w| w[0]["profit"].as_f64() >= w[1]["profit"].as_f64()));
            for h in f["hubs"].as_array().unwrap() {
                assert_eq!(h["pays"].as_bool().unwrap(), list.iter().any(|r| r["a"] == h["hub"] || r["b"] == h["hub"]));
            }
            for i in list {
                let mut g = g.clone();
                let (cash, planes) = (g.airlines[who].cash, g.planes.len());
                let code = |k: &str| world::AIRPORTS[i[k].as_u64().unwrap() as usize].code.to_string();
                match i["route"].as_u64() {
                    Some(r) => { joined += 1; g.apply(who, Command::Assign { plane: id, route: Some(r as u32) }).unwrap(); }
                    None => { opened += 1; g.apply(who, Command::OpenRoute { a: code("a"), b: code("b"), kind: g.planes[k].kind, borrow: false, fare: None, service: growth::Service::Comfort }).unwrap(); }
                }
                assert!((cash - i["cost"].as_f64().unwrap() - g.airlines[who].cash).abs() < 1.0);
                assert_eq!(g.planes.len(), planes);
            }
            assert!(g.fits((who + 1) % world::SEATS, id).is_none());
        }
        assert!(opened > 0 && joined > 0, "{opened} {joined}");
    }

    #[test]
    fn every_airline_can_get_started() {
        for pick in 0..world::CARRIERS.len() {
            let g = Game::new(1, pick);
            let ideas = g.ideas(0);
            assert!(ideas.as_array().unwrap().len() >= 2, "{} has nowhere to fly: {ideas}", world::CARRIERS[pick].name);
        }
    }

    #[test]
    fn hubs_research_and_career_have_gates() {
        let mut g = Game::new(1, 0);
        assert!(g.apply(0, open("DAC", "DXB")).is_err(), "jets are locked for a startup");
        assert!(g.apply(0, Command::OpenHub { airport: "CCU".into() }).is_err());
        assert!(g.apply(0, Command::Research { topic: 1 }).is_err());
        assert!(g.apply(0, Command::Research { topic: 99 }).is_err());
        g.apply(0, Command::Research { topic: 0 }).unwrap();
        assert!(g.apply(0, Command::Research { topic: 3 }).is_err(), "one at a time");
        for _ in 0..16 * STEPS_PER_DAY { g.step(); }
        assert!(g.has(0, 0) && g.airlines[0].lab.is_none());
        g.airlines[0].stage = 3;
        g.airlines[0].cash = 1e9;
        assert!(g.apply(0, open("DEL", "DXB")).is_err(), "routes start from hubs");
        g.apply(0, open("DAC", "DXB")).unwrap();
        g.apply(0, Command::OpenHub { airport: "DXB".into() }).unwrap();
        g.apply(0, open("DEL", "DXB")).unwrap();
        g.apply(0, Command::UpgradeHub { airport: "DXB".into() }).unwrap();
        assert!(g.bonus(0, world::airport("DXB").unwrap(), 0, false, 0.0) > 1.03);
    }

    #[test]
    fn travellers_connect_through_a_hub() {
        let mut g = grown();
        g.airlines[0].cash = 1e9;
        for a in ["CCU", "BKK"] { g.apply(0, open("DAC", a)).unwrap(); }
        // Empty the cabins so there is room for people changing planes.
        for r in &mut g.routes { r.fare = 1.6; }
        for _ in 0..12 * STEPS_PER_DAY { g.step(); }
        let mine: Vec<_> = g.routes.iter().filter(|r| r.airline == 0).collect();
        assert!(mine.iter().all(|r| r.linked > 0.0 && r.pax + r.linked <= r.seats + 1e-6));
    }

    #[test]
    fn freight_and_upgrades() {
        let mut g = grown();
        g.airlines[0].stage = 3;
        g.airlines[0].cash = 1e9;
        let cargo = |g: &mut Game| g.apply(0, Command::OpenRoute { a: "DAC".into(), b: "DXB".into(), kind: world::Kind::B73f, borrow: false, fare: None, service: Default::default() });
        g.apply(0, open("DAC", "DXB")).unwrap();
        assert!(cargo(&mut g).is_ok(), "freight and passengers can share a pair");
        assert!(cargo(&mut g).is_err());
        let (p, f) = (g.routes[0].id, g.routes[1].id);
        assert!(g.apply(0, Command::AddPlane { route: p, kind: world::Kind::B73f, borrow: false }).is_err());
        let ids: Vec<u32> = g.planes.iter().filter(|x| x.airline == 0 && x.route == Some(p)).map(|x| x.id).collect();
        let cash = g.airlines[0].cash;
        g.apply(0, Command::Upgrade { planes: ids.clone(), what: growth::Upgrade::Dense }).unwrap();
        assert!(g.airlines[0].cash < cash && g.planes.iter().find(|x| x.id == ids[0]).unwrap().seats() == 207.0);
        assert!(g.apply(1, Command::Upgrade { planes: ids, what: growth::Upgrade::Fuel }).is_err(), "not their plane");
        while g.airlines[0].contracts.is_empty() { g.step(); assert!(g.day() < 60); }
        let id = g.airlines[0].contracts[0].id;
        g.apply(0, Command::Contract { id, accept: true }).unwrap();
        assert!(g.apply(0, Command::Contract { id, accept: true }).is_err());
        assert!(g.routes.iter().find(|r| r.id == f).unwrap().pax > 0.0);
    }

    #[test]
    fn worth_is_noted_once_a_day() {
        let mut g = Game::new(5, 0);
        while g.day() < 40 { g.step(); }
        for (i, a) in g.airlines.iter().enumerate() {
            assert_eq!(a.worth.len(), 41);
            assert!((a.worth[40] as f64 * 1e5 - g.value(i)).abs() < 1e5);
        }
        assert_eq!(g.view(0)["airlines"][1]["trend"].as_array().unwrap().len(), 31);
    }

    #[test]
    fn small_routes_pay_little_head_office() {
        let mut g = Game::new(1, 0);
        for i in 1..g.airlines.len() { g.airlines[i].ai = false; }
        g.airlines[0].cash = 900e6;
        g.airlines[0].stage = 5;
        for b in ["DXB", "SIN", "BKK", "DEL", "HKG", "RUH"] { g.apply(0, open("DAC", b)).unwrap(); }
        let (a, b) = (world::airport("DAC").unwrap(), world::airport("KTM").unwrap());
        let of = |g: &Game, k: world::Kind| g.quote(0, a, b, false, None)["kinds"].as_array().unwrap().iter().find(|q| q["kind"] == json!(k)).unwrap().clone();
        let (small, big) = (of(&g, world::Kind::Atr42), of(&g, world::Kind::A320));
        assert!(small["profit"].as_f64().unwrap() > 0.0, "a turboprop can make a living");
        assert!(small["office"].as_f64().unwrap() * 4.0 < big["office"].as_f64().unwrap());
        // What was quoted is what gets billed.
        for _ in 0..16 * 8 { g.step(); }
        let before: f64 = g.routes.iter().filter(|r| r.airline == 0).map(|r| r.office).sum();
        let quoted = of(&g, world::Kind::Atr42)["office"].as_f64().unwrap();
        g.apply(0, Command::OpenRoute { a: "DAC".into(), b: "KTM".into(), kind: world::Kind::Atr42, borrow: false, fare: None, service: Default::default() }).unwrap();
        for _ in 0..12 * 8 { g.step(); }
        let after: f64 = g.routes.iter().filter(|r| r.airline == 0).map(|r| r.office).sum();
        assert!((after - before - quoted).abs() < 0.02 * before, "{before} + {quoted} != {after}");
    }

    #[test]
    fn games_from_before_careers_still_load() {
        let mut v = serde_json::to_value(played(3, 200)).unwrap();
        // Strip everything this version added.
        for a in v["airlines"].as_array_mut().unwrap() { for k in ["stage", "hubs", "flown", "done", "lab", "contracts", "next_contract", "month", "wings", "visited", "plane_no"] { a.as_object_mut().unwrap().remove(k); } }
        for r in v["routes"].as_array_mut().unwrap() { for k in ["cargo", "service", "auto", "carried", "medal", "seats", "via", "via_pay", "linked"] { r.as_object_mut().unwrap().remove(k); } }
        for p in v["planes"].as_array_mut().unwrap() { for k in ["no", "fuel", "tanks", "cabin", "flights", "earned"] { p.as_object_mut().unwrap().remove(k); } }
        let mut r = Room::parse(v.to_string().as_bytes()).unwrap();
        for a in &r.game.airlines { assert_eq!(a.hubs[0].airport, a.home); }
        for _ in 0..100 { r.game.step(); }
        r.game.view(0);
    }
}
