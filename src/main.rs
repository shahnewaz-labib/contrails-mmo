mod ai;
mod sim;
mod world;

use serde::Deserialize;
use serde_json::{Value, json};
use sim::{Command, Game, STEPS_PER_DAY, money};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server};

const SAVE: &str = "save.json";
/// Real seconds per game day at speed 1, 2, 3.
const DAY_SECS: [f64; 3] = [3.0, 1.0, 0.35];

struct Room { game: Game, speed: usize, before_card: usize, agents: Vec<usize> }

/// Body of POST /api/cmd. `airline` defaults to the human's seat.
#[derive(Deserialize)]
struct Order {
    #[serde(default)]
    airline: usize,
    #[serde(flatten)]
    cmd: Command,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    if let Some(n) = opt("--headless") { return headless(n.parse().expect("--headless needs a number of games")); }

    let port = opt("--port").unwrap_or("8787".into());
    // Seats driven over the API instead of by the scripted rivals.
    let agents: Vec<usize> = opt("--agents").map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
    let mut game = std::fs::read(SAVE).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| Game::new(clock_seed(), 0));
    seat(&mut game, &agents);
    let room = Arc::new(Mutex::new(Room { game, speed: 0, before_card: 1, agents }));

    let ticking = room.clone();
    std::thread::spawn(move || run_clock(ticking));

    let mut hosts = vec!["127.0.0.1".to_string()];
    if args.iter().any(|a| a == "--lan") {
        match lan_address() { Some(ip) => hosts.push(ip), None => eprintln!("No local network found, playing on this machine only") }
    }
    let mut workers = vec![];
    for host in hosts {
        let server = Arc::new(Server::http(format!("{host}:{port}")).expect("could not open the port"));
        println!("Playing at http://{host}:{port}");
        for _ in 0..4 {
            let (server, room) = (server.clone(), room.clone());
            workers.push(std::thread::spawn(move || for req in server.incoming_requests() { handle(req, &room); }));
        }
    }
    for w in workers { let _ = w.join(); }
}

/// This machine's address on the network that leads to the router.
/// Connecting a UDP socket only picks a route; nothing is sent.
fn lan_address() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(s.local_addr().ok()?.ip().to_string())
}

fn seat(game: &mut Game, agents: &[usize]) {
    for (i, a) in game.airlines.iter_mut().enumerate() { a.ai = i > 0 && !agents.contains(&i); }
}

fn clock_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

fn run_clock(room: Arc<Mutex<Room>>) {
    let mut due = Instant::now();
    loop {
        let wait = {
            let mut r = room.lock().unwrap();
            if r.speed == 0 { 0.05 } else {
                let (wars, had_card) = (r.game.wars.len(), r.game.airlines[0].card.is_some());
                r.game.step();
                // Big moments: stop for a dilemma, slow down for a new war on you.
                if !had_card && r.game.airlines[0].card.is_some() { r.before_card = r.speed; r.speed = 0; }
                else if r.game.wars.len() > wars && r.game.wars.last().is_some_and(|w| w.b == 0) { r.speed = 1; }
                if r.game.finished { r.speed = 0; }
                if r.game.steps % (10 * STEPS_PER_DAY as u64) == 0 || r.game.finished { save(&r.game); }
                DAY_SECS[r.speed.max(1) - 1] / STEPS_PER_DAY as f64
            }
        };
        due += Duration::from_secs_f64(wait);
        let now = Instant::now();
        if due > now { std::thread::sleep(due - now); } else { due = now; }
    }
}

fn save(game: &Game) {
    let tmp = format!("{SAVE}.tmp");
    let done = serde_json::to_vec(game).map_err(std::io::Error::other)
        .and_then(|b| std::fs::write(&tmp, b)).and_then(|_| std::fs::rename(&tmp, SAVE));
    if let Err(e) = done { eprintln!("autosave failed: {e}"); }
}

fn handle(mut req: Request, room: &Mutex<Room>) {
    let url = req.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let arg = |k: &str| query.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| p.1);
    let seat = arg("airline").and_then(|s| s.parse().ok()).unwrap_or(0usize);
    let file = |body: &'static [u8], mime: &str| (200, body.to_vec(), mime.to_string());
    let send = |code: u16, v: Value| (code, v.to_string().into_bytes(), "application/json".to_string());

    let (code, body, mime) = match (req.method().clone(), path) {
        (Method::Get, "/") => file(include_bytes!("../web/index.html"), "text/html; charset=utf-8"),
        (Method::Get, "/app.js") => file(include_bytes!("../web/app.js"), "text/javascript; charset=utf-8"),
        (Method::Get, "/style.css") => file(include_bytes!("../web/style.css"), "text/css; charset=utf-8"),
        (Method::Get, "/borders.json") => file(include_bytes!("../web/borders.json"), "application/json"),
        (Method::Get, "/land.json") => file(include_bytes!("../web/land.json"), "application/json"),
        (Method::Get, "/api/state") => {
            let r = room.lock().unwrap();
            if seat >= r.game.airlines.len() { send(404, json!({"error": "No such airline"})) } else {
                let mut v = r.game.view(seat);
                v["speed"] = json!(r.speed);
                v["day_secs"] = json!(DAY_SECS[r.speed.max(1) - 1]);
                send(200, v)
            }
        }
        (Method::Get, "/api/quote") => {
            let r = room.lock().unwrap();
            match (arg("a").and_then(world::airport), arg("b").and_then(world::airport)) {
                (Some(a), Some(b)) if a != b && seat < r.game.airlines.len() => send(200, r.game.quote(seat, a, b)),
                _ => send(400, json!({"error": "Need two different airports"})),
            }
        }
        (Method::Post, "/api/cmd" | "/api/speed" | "/api/new") => {
            // Requiring JSON makes browsers block other sites from posting here.
            let is_json = req.headers().iter().any(|h| h.field.equiv("Content-Type") && h.value.as_str().starts_with("application/json"));
            let mut text = String::new();
            let read = std::io::Read::read_to_string(&mut std::io::Read::take(req.as_reader(), 65536), &mut text);
            let result = if !is_json { Err("Send application/json".to_string()) }
                else if read.is_err() { Err("Unreadable request".to_string()) }
                else { post(path, &text, &mut room.lock().unwrap()) };
            match result { Ok(()) => send(200, json!({"ok": true})), Err(e) => send(400, json!({"error": e})) }
        }
        _ => send(404, json!({"error": "Not found"})),
    };
    let head = Header::from_bytes("Content-Type", mime).unwrap();
    let fresh = Header::from_bytes("Cache-Control", "no-store").unwrap();
    let _ = req.respond(Response::from_data(body).with_status_code(code).with_header(head).with_header(fresh));
}

fn post(path: &str, text: &str, r: &mut Room) -> Result<(), String> {
    let bad = |e: serde_json::Error| format!("Bad request: {e}");
    match path {
        "/api/cmd" => {
            let o: Order = serde_json::from_str(text).map_err(bad)?;
            let answered = o.airline == 0 && matches!(o.cmd, Command::Choose { .. });
            r.game.apply(o.airline, o.cmd)?;
            if answered && r.speed == 0 { r.speed = r.before_card; }
        }
        "/api/speed" => {
            let v: Value = serde_json::from_str(text).map_err(bad)?;
            r.speed = v["speed"].as_u64().filter(|&s| s <= 3).ok_or("Speed is 0 to 3")? as usize;
        }
        _ => {
            let v: Value = serde_json::from_str(text).map_err(bad)?;
            let pick = world::CARRIERS.iter().position(|c| v["carrier"] == c.code).ok_or("Pick an airline")?;
            let seed = v["seed"].as_u64().unwrap_or_else(clock_seed);
            r.game = Game::new(seed, pick);
            let agents = r.agents.clone();
            seat(&mut r.game, &agents);
            r.speed = 0;
        }
    }
    Ok(())
}

/// Play whole games with every seat scripted, to check the balance.
fn headless(games: u64) {
    for seed in 1..=games {
        let mut g = Game::new(seed, 0);
        g.airlines[0].ai = true;
        let mut seen = std::collections::BTreeMap::<String, u32>::new();
        let mut last = 0;
        while !g.finished {
            g.step();
            for n in g.news.iter().filter(|n| n.id > last) { *seen.entry(n.kind.clone()).or_default() += 1; }
            last = g.news.last().map_or(last, |n| n.id);
            if g.steps % (365 * STEPS_PER_DAY as u64) == 0 {
                println!("seed {seed} year {}", g.day() / 365);
                for i in 0..g.airlines.len() {
                    let a = &g.airlines[i];
                    let mine: Vec<_> = g.routes.iter().filter(|r| r.airline == i).collect();
                    println!("  {:16} value {:>8} cash {:>8} debt {:>7} net/d {:>7} routes {:2} planes {:2} rep {:2.0} trust {:2.0} load {:.2}",
                        a.name, money(g.value(i)), money(a.cash), money(a.debt), money(a.net), mine.len(),
                        g.planes.iter().filter(|p| p.airline == i).count(), a.rep, a.trust,
                        mine.iter().map(|r| r.load).sum::<f64>() / mine.len().max(1) as f64);
                }
            }
        }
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
    fn open(a: &str, b: &str) -> Command { Command::OpenRoute { a: a.into(), b: b.into(), kind: world::Kind::A320 } }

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

    #[test]
    fn non_compete_blocks_until_broken() {
        let mut g = Game::new(1, 0);
        g.apply(1, open("DXB", "DAC")).unwrap();
        g.apply(0, Command::Propose { to: 1, deal: Deal::NonCompete }).unwrap();
        let offer = g.offers[0].id;
        assert!(g.apply(2, Command::Respond { offer, accept: true }).is_err());
        g.apply(1, Command::Respond { offer, accept: true }).unwrap();
        assert!(g.apply(0, open("DAC", "DXB")).is_err());
        let trust = g.airlines[0].trust;
        g.apply(0, Command::BreakDeal { with: 1, deal: Deal::NonCompete }).unwrap();
        assert!(g.airlines[0].trust < trust);
        g.apply(0, open("DAC", "DXB")).unwrap();
        g.apply(0, Command::DeclareWar { on: 1 }).unwrap();
        g.apply(1, Command::Concede { to: 0 }).unwrap();
        assert!(g.routes.iter().all(|r| r.airline == 0) && g.truce(0, 1));
    }

    #[test]
    fn outbid_money_comes_back() {
        let mut g = Game::new(1, 0);
        let ap = 0;
        g.auctions.push(sim::Auction { airport: ap, bid: 1e6, leader: None, ends: 5 });
        let cash = g.airlines[0].cash;
        g.apply(0, Command::Bid { airport: "DAC".into(), amount: 1e6 }).unwrap();
        assert!(g.apply(1, Command::Bid { airport: "DAC".into(), amount: 1.05e6 }).is_err());
        g.apply(1, Command::Bid { airport: "DAC".into(), amount: 2e6 }).unwrap();
        assert_eq!(g.airlines[0].cash, cash);
    }
}
