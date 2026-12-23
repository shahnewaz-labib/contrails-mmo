//! The rules engine. Everyone (human, scripted rival, future LLM agent) acts
//! only through `Game::apply`, and the world only moves through `Game::step`.
//! Same seed + same commands = same game.
use crate::world::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const STEPS_PER_DAY: u32 = 8;
pub const GAME_DAYS: u32 = 1095;
const OUTSIDE: f64 = 0.55; // pull of "not flying" on each city pair
const WAR_FARE: f64 = 0.65;
const HEAT_SHARE: f64 = 0.5;
const BAN: f64 = -60.0;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Deal { Codeshare, NonCompete }

impl Deal {
    pub fn name(self) -> &'static str {
        match self { Deal::Codeshare => "codeshare", Deal::NonCompete => "non-compete" }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Upkeep { Lean, Standard, Premium }

impl Upkeep {
    fn cost(self) -> f64 { match self { Upkeep::Lean => 0.7, Upkeep::Standard => 1.0, Upkeep::Premium => 1.25 } }
    fn target(self) -> f64 { match self { Upkeep::Lean => 20.0, Upkeep::Standard => 72.0, Upkeep::Premium => 92.0 } }
}

/// The whole player API.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// With `borrow`, the bank covers whatever you're short.
    OpenRoute { a: String, b: String, kind: Kind, #[serde(default)] borrow: bool },
    CloseRoute { route: u32 },
    AddPlane { route: u32, kind: Kind, #[serde(default)] borrow: bool },
    RemovePlane { route: u32 },
    SellPlane { kind: Kind },
    /// Fare as a multiple of the standard fare, 0.5 to 1.6.
    SetFare { route: u32, fare: f64 },
    /// Standing order: keep matching the cheapest rival, never below 70%.
    SetMatch { route: u32, on: bool },
    SetUpkeep { level: Upkeep },
    Borrow { amount: f64 },
    Repay { amount: f64 },
    Propose { to: usize, deal: Deal },
    Respond { offer: u32, accept: bool },
    BreakDeal { with: usize, deal: Deal },
    DeclareWar { on: usize },
    Concede { to: usize },
    Bid { airport: String, amount: f64 },
    Lobby { country: usize },
    /// Answer the current dilemma card: option 0 or 1.
    Choose { option: usize },
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Card {
    pub id: usize,
    pub title: String,
    pub text: String,
    pub options: [String; 2],
    pub hints: [String; 2],
    pub expires: u32,
    plane: u32,
    country: usize,
    rival: usize,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Airline {
    pub name: String,
    pub color: String,
    pub home: usize,
    pub ai: bool,
    pub aggression: f64,
    pub loyalty: f64,
    pub cash: f64,
    pub debt: f64,
    pub rep: f64,
    pub trust: f64,
    pub upkeep: Upkeep,
    pub opinion: Vec<f64>,
    pub heat: Vec<f64>,
    pub relation: Vec<f64>,
    pub net: f64,
    pub red_days: u32,
    pub card: Option<Card>,
    pub next_card: u32,
    pub lobby_ready: Vec<u32>,
    pub cheap_fuel_until: u32,
    pub think_at: u32,
}

impl Airline {
    pub fn code(&self) -> &'static str { CARRIERS.iter().find(|c| c.name == self.name).map_or("??", |c| c.code) }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Plane {
    pub id: u32,
    pub airline: usize,
    pub kind: Kind,
    pub cond: f64,
    pub route: Option<u32>,
    /// Day the plane is available (delivery or repairs).
    pub ready: u32,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Route {
    pub id: u32,
    pub airline: usize,
    pub a: usize,
    pub b: usize,
    pub fare: f64,
    pub matching: bool,
    pub opened: u32,
    pub trips: f64,
    pub pax: f64,
    pub load: f64,
    pub profit: f64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Pact { pub a: usize, pub b: usize, pub deal: Deal }

#[derive(Serialize, Deserialize, Clone)]
pub struct War { pub a: usize, pub b: usize, pub ends: u32 }

#[derive(Serialize, Deserialize, Clone)]
pub struct Offer { pub id: u32, pub from: usize, pub to: usize, pub deal: Deal, pub expires: u32 }

#[derive(Serialize, Deserialize, Clone)]
pub struct Auction { pub airport: usize, pub bid: f64, pub leader: Option<usize>, pub ends: u32 }

/// A slot won at auction but not used yet.
#[derive(Serialize, Deserialize, Clone)]
pub struct Held { pub airport: usize, pub airline: usize, pub expires: u32 }

#[derive(Serialize, Deserialize, Clone)]
pub struct News { pub id: u32, pub day: u32, pub kind: String, pub who: Option<usize>, pub text: String }

#[derive(Serialize, Deserialize, Clone)]
pub struct Logged { pub step: u64, pub airline: usize, pub cmd: Command }

/// A seat passing between the scripted rival and a player, for replays.
#[derive(Serialize, Deserialize, Clone)]
pub struct Handover { pub step: u64, pub airline: usize, pub ai: bool }

#[derive(Serialize, Deserialize, Clone)]
pub struct Game {
    pub seed: u64,
    rng: u64,
    pub steps: u64,
    next_id: u32,
    pub airlines: Vec<Airline>,
    pub planes: Vec<Plane>,
    pub routes: Vec<Route>,
    pub pacts: Vec<Pact>,
    pub wars: Vec<War>,
    pub truces: Vec<War>,
    pub offers: Vec<Offer>,
    pub auctions: Vec<Auction>,
    pub held: Vec<Held>,
    pub slots: Vec<u32>,
    /// Day each airport reopens.
    pub closed: Vec<u32>,
    /// Day each airport's festival demand ends.
    pub festive: Vec<u32>,
    pub fuel: f64,
    pub news: Vec<News>,
    pub log: Vec<Logged>,
    #[serde(default)]
    pub handovers: Vec<Handover>,
    pub finished: bool,
}

type Res<T = ()> = Result<T, String>;

fn fare_pull(fare: f64) -> f64 { (-2.6 * (fare - 1.0)).exp() }

pub fn money(v: f64) -> String {
    let s = if v < 0.0 { "-" } else { "" };
    let v = v.abs();
    if v >= 1e9 { format!("{s}${:.2}B", v / 1e9) }
    else if v >= 1e6 { format!("{s}${:.1}M", v / 1e6) }
    else { format!("{s}${:.0}k", v / 1e3) }
}

impl Game {
    /// Start a game as `CARRIERS[pick]`, in seat 0.
    pub fn new(seed: u64, pick: usize) -> Game {
        let rest = CAST.iter().filter_map(|c| CARRIERS.iter().find(|x| x.code == *c)).filter(|c| c.code != CARRIERS[pick].code);
        let cast: Vec<&Carrier> = std::iter::once(&CARRIERS[pick]).chain(rest).take(SEATS).collect();
        let airlines = cast.iter().enumerate().map(|(i, c)| {
            let home = airport(c.home).unwrap();
            let mut opinion = vec![0.0; COUNTRIES.len()];
            opinion[AIRPORTS[home].country] = 40.0;
            Airline {
                name: c.name.into(), color: c.color.into(), home, ai: i > 0,
                aggression: 0.5, loyalty: 0.5, cash: 40e6, debt: 0.0, rep: 55.0, trust: 60.0,
                upkeep: Upkeep::Standard, opinion, heat: vec![0.0; COUNTRIES.len()], relation: vec![0.0; SEATS],
                net: 0.0, red_days: 0, card: None, next_card: 18 + 5 * i as u32,
                lobby_ready: vec![0; COUNTRIES.len()], cheap_fuel_until: 0, think_at: 2 + i as u32,
            }
        }).collect();
        let mut g = Game {
            seed, rng: seed ^ 0x9E37_79B9_7F4A_7C15, steps: 0, next_id: 1, airlines,
            planes: vec![], routes: vec![], pacts: vec![], wars: vec![], truces: vec![], offers: vec![],
            auctions: vec![], held: vec![], slots: AIRPORTS.iter().map(|a| a.slots).collect(),
            closed: vec![0; AIRPORTS.len()], festive: vec![0; AIRPORTS.len()], fuel: 1.0,
            news: vec![], log: vec![], handovers: vec![], finished: false,
        };
        // Rivals get a fresh personality every game.
        for i in 0..g.airlines.len() {
            let (aggression, loyalty, thrift) = (0.2 + 0.7 * g.rand(), 0.1 + 0.85 * g.rand(), g.rand());
            if i == 0 { continue; }
            let a = &mut g.airlines[i];
            (a.aggression, a.loyalty) = (aggression, loyalty);
            a.upkeep = if thrift < 0.25 { Upkeep::Lean } else if thrift < 0.75 { Upkeep::Standard } else { Upkeep::Premium };
        }
        // Two planes each, ready to fly the moment a route opens.
        for airline in 0..g.airlines.len() {
            for kind in [Kind::Atr72, Kind::A320] {
                let id = g.id();
                g.planes.push(Plane { id, airline, kind, cond: 80.0, route: None, ready: 0 });
            }
        }
        g.post("world", None, format!("{} airlines. {} airports. Three years. Go.", g.airlines.len(), AIRPORTS.len()));
        g
    }

    /// Make room for countries and airports added since this game was saved.
    pub fn upgraded(mut self) -> Game {
        for a in &mut self.airlines {
            a.opinion.resize(COUNTRIES.len(), 0.0);
            a.heat.resize(COUNTRIES.len(), 0.0);
            a.lobby_ready.resize(COUNTRIES.len(), 0);
        }
        for ap in &AIRPORTS[self.slots.len()..] { self.slots.push(ap.slots); }
        self.closed.resize(AIRPORTS.len(), 0);
        self.festive.resize(AIRPORTS.len(), 0);
        self
    }

    // ---- helpers ----------------------------------------------------------

    pub fn day(&self) -> u32 { (self.steps / STEPS_PER_DAY as u64) as u32 }

    /// Uniform in 0..1 (splitmix64).
    pub fn rand(&mut self) -> f64 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn pick(&mut self, n: usize) -> usize { ((self.rand() * n as f64) as usize).min(n - 1) }

    fn id(&mut self) -> u32 { self.next_id += 1; self.next_id }

    pub fn post(&mut self, kind: &str, who: Option<usize>, text: String) {
        let (id, day) = (self.id(), self.day());
        self.news.push(News { id, day, kind: kind.into(), who, text });
        if self.news.len() > 80 { self.news.remove(0); }
    }

    pub fn set_ai(&mut self, airline: usize, ai: bool) {
        if self.airlines[airline].ai == ai { return; }
        self.airlines[airline].ai = ai;
        self.handovers.push(Handover { step: self.steps, airline, ai });
    }

    pub fn has_pact(&self, x: usize, y: usize, deal: Deal) -> bool {
        self.pacts.iter().any(|p| p.deal == deal && ((p.a, p.b) == (x, y) || (p.a, p.b) == (y, x)))
    }
    fn between(list: &[War], x: usize, y: usize) -> bool {
        list.iter().any(|w| (w.a, w.b) == (x, y) || (w.a, w.b) == (y, x))
    }
    pub fn at_war(&self, x: usize, y: usize) -> bool { Self::between(&self.wars, x, y) }
    pub fn truce(&self, x: usize, y: usize) -> bool { Self::between(&self.truces, x, y) }

    pub fn relate(&mut self, x: usize, y: usize, d: f64) {
        for (p, q) in [(x, y), (y, x)] {
            let r = &mut self.airlines[p].relation[q];
            *r = (*r + d).clamp(-100.0, 100.0);
        }
    }
    fn bump(v: &mut f64, d: f64, lo: f64) { *v = (*v + d).clamp(lo, 100.0); }

    pub fn used_slots(&self, ap: usize) -> u32 {
        (self.routes.iter().filter(|r| r.a == ap || r.b == ap).count()
            + self.held.iter().filter(|h| h.airport == ap).count()
            + self.auctions.iter().filter(|a| a.airport == ap).count()) as u32
    }
    /// Airlines sharing at least one city pair with `x`.
    pub fn shared_pairs(&self, x: usize, y: usize) -> Vec<(usize, usize)> {
        self.routes.iter().filter(|r| r.airline == x)
            .filter(|r| self.routes.iter().any(|s| s.airline == y && s.a == r.a && s.b == r.b))
            .map(|r| (r.a, r.b)).collect()
    }

    pub fn slot_fee(&self, who: usize, ap: usize) -> f64 {
        let p = &AIRPORTS[ap];
        let crowd = self.used_slots(ap) as f64 / self.slots[ap] as f64;
        p.size * 150e3 * (1.0 + 1.5 * crowd) * (1.0 - self.airlines[who].opinion[p.country] / 200.0)
    }

    pub fn credit(&self, who: usize) -> f64 {
        let fleet: f64 = self.planes.iter().filter(|p| p.airline == who).map(|p| p.kind.spec().price).sum();
        (20e6 + 0.5 * fleet - self.airlines[who].debt).max(0.0)
    }

    pub fn resale(p: &Plane) -> f64 { p.kind.spec().price * (0.35 + 0.4 * p.cond / 100.0) }

    pub fn value(&self, who: usize) -> f64 {
        let a = &self.airlines[who];
        a.cash - a.debt
            + self.planes.iter().filter(|p| p.airline == who).map(Self::resale).sum::<f64>()
            + self.routes.iter().filter(|r| r.airline == who).map(|r| r.profit.max(0.0) * 180.0).sum::<f64>()
    }

    // ---- economy ----------------------------------------------------------

    pub fn pool(&self, a: usize, b: usize) -> f64 {
        let d = self.day();
        if self.closed[a] > d || self.closed[b] > d { return 0.0; }
        let fest = if self.festive[a] > d || self.festive[b] > d { 1.6 } else { 1.0 };
        demand(a, b) * fest * (1.0 + 0.15 * d as f64 / 365.0)
    }

    /// How strongly an airline attracts passengers on a city pair, per root trip at the standard fare.
    fn appeal(&self, who: usize, a: usize, b: usize) -> f64 {
        let (mut own, mut friends) = (0.0f64, 0.0f64);
        for r in &self.routes {
            let touches = (r.a == a || r.b == a || r.a == b || r.b == b) && (r.a, r.b) != (a, b);
            if !touches { continue; }
            if r.airline == who { own += 1.0; } else if self.has_pact(who, r.airline, Deal::Codeshare) { friends += 1.0; }
        }
        (0.4 + self.airlines[who].rep / 100.0) * (1.0 + 0.04 * own.min(6.0) + 0.08 * friends.min(4.0))
    }
    fn pull(&self, who: usize, a: usize, b: usize, trips: f64, fare: f64) -> f64 {
        self.appeal(who, a, b) * trips.sqrt() * fare_pull(fare)
    }

    fn fare_now(&self, r: &Route) -> f64 {
        let war = self.routes.iter().any(|s| s.a == r.a && s.b == r.b && s.airline != r.airline && self.at_war(s.airline, r.airline));
        if war { r.fare.min(WAR_FARE) } else { r.fare }
    }

    fn fuel_for(&self, who: usize) -> f64 {
        self.fuel * if self.airlines[who].cheap_fuel_until > self.day() { 0.65 } else { 1.0 }
    }

    /// Daily cost of one plane flying a distance, including crew and parts.
    fn plane_cost(&self, who: usize, kind: Kind, km: f64) -> f64 {
        let s = kind.spec();
        kind.trips(km) * 2.0 * km * s.burn * self.fuel_for(who) + s.upkeep * self.airlines[who].upkeep.cost()
    }

    /// Expected extra profit per day from putting one more plane on a pair, for each of `KINDS`.
    pub fn estimates(&self, who: usize, a: usize, b: usize) -> [f64; KINDS.len()] {
        let (a, b) = (a.min(b), a.max(b));
        let km = distance(a, b);
        let mine = self.routes.iter().find(|r| r.airline == who && r.a == a && r.b == b);
        let (mut trips, mut seats, fare) = (0.0, 0.0, mine.map_or(1.0, |r| r.fare));
        if let Some(r) = mine {
            for p in self.planes.iter().filter(|p| p.route == Some(r.id)) {
                trips += p.kind.trips(km);
                seats += p.kind.trips(km) * 2.0 * p.kind.spec().seats;
            }
        }
        let rivals: f64 = self.routes.iter().filter(|r| r.a == a && r.b == b && r.airline != who)
            .map(|r| self.pull(r.airline, a, b, r.trips.max(1.0), self.fare_now(r))).sum();
        let (appeal, pool) = (self.appeal(who, a, b) * fare_pull(fare), self.pool(a, b));
        let pax = |t: f64, s: f64| {
            let p = appeal * t.sqrt();
            (pool * p / (p + rivals + OUTSIDE)).min(s)
        };
        let office = if mine.is_none() {
            let n = self.routes.iter().filter(|r| r.airline == who).count() as f64;
            (n + 1.0) * self.overhead(who, 1) - n * self.overhead(who, 0)
        } else { 0.0 };
        let now = pax(trips, seats);
        KINDS.map(|k| {
            let more = pax(trips + k.trips(km), seats + k.trips(km) * 2.0 * k.spec().seats) - now;
            more * (ref_fare(km) * fare - 18.0) - self.plane_cost(who, k, km) - office
        })
    }

    /// Office cost per route per day, given the network size plus `extra` routes.
    fn overhead(&self, who: usize, extra: usize) -> f64 {
        4e3 + 2.2e3 * (self.routes.iter().filter(|r| r.airline == who).count() + extra) as f64
    }

    fn economy(&mut self, dt: f64) {
        let day = self.day();
        let n = self.airlines.len();
        let mut income = vec![0.0; n];
        let mut seats = vec![0.0; self.routes.len()];
        // Head office grows faster than the network: big airlines are clumsy.
        let mut cost: Vec<f64> = self.routes.iter().map(|r| self.overhead(r.airline, 0)).collect();
        let index: BTreeMap<u32, usize> = self.routes.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
        for r in &mut self.routes { r.trips = 0.0; }
        for p in &self.planes {
            let idle = p.kind.spec().upkeep * 0.4;
            match p.route.and_then(|id| index.get(&id)) {
                Some(&i) if p.ready <= day => {
                    let km = distance(self.routes[i].a, self.routes[i].b);
                    if self.pool(self.routes[i].a, self.routes[i].b) == 0.0 { cost[i] += idle; continue; }
                    self.routes[i].trips += p.kind.trips(km);
                    seats[i] += p.kind.trips(km) * 2.0 * p.kind.spec().seats;
                    cost[i] += self.plane_cost(p.airline, p.kind, km);
                }
                Some(&i) => cost[i] += idle,
                None => income[p.airline] -= idle,
            }
        }
        let mut pairs: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for (i, r) in self.routes.iter().enumerate() { pairs.entry((r.a, r.b)).or_default().push(i); }
        for ((a, b), list) in pairs {
            let pool = self.pool(a, b);
            let fares: Vec<f64> = list.iter().map(|&i| self.fare_now(&self.routes[i])).collect();
            let pulls: Vec<f64> = list.iter().zip(&fares).map(|(&i, &f)| {
                let r = &self.routes[i];
                if r.trips > 0.0 { self.pull(r.airline, a, b, r.trips, f) } else { 0.0 }
            }).collect();
            let total: f64 = pulls.iter().sum::<f64>() + OUTSIDE;
            let mut pax: Vec<f64> = list.iter().zip(&pulls).map(|(&i, p)| (pool * p / total).min(seats[i])).collect();
            // Passengers turned away from full planes try the others once.
            let spill: f64 = pulls.iter().zip(&pax).map(|(p, x)| pool * p / total - x).sum();
            let open: f64 = (0..list.len()).filter(|&k| pax[k] < seats[list[k]]).map(|k| pulls[k]).sum::<f64>() + OUTSIDE;
            for k in 0..list.len() {
                let s = seats[list[k]];
                if pax[k] < s { pax[k] = (pax[k] + spill * pulls[k] / open).min(s); }
            }
            let fare0 = ref_fare(distance(a, b));
            for (k, &i) in list.iter().enumerate() {
                let profit = pax[k] * (fare0 * fares[k] - 18.0) - cost[i];
                let r = &mut self.routes[i];
                r.pax = pax[k];
                r.load = if seats[i] > 0.0 { pax[k] / seats[i] } else { 0.0 };
                r.profit += (profit - r.profit) * (dt * 0.2).min(1.0);
                income[r.airline] += profit;
            }
        }
        for (i, a) in self.airlines.iter_mut().enumerate() {
            let net = income[i] - a.debt * 0.10 / 365.0;
            a.cash += net * dt;
            a.net += (net - a.net) * (dt * 0.5).min(1.0);
        }
    }

    // ---- time -------------------------------------------------------------

    pub fn step(&mut self) {
        if self.finished { return; }
        self.steps += 1;
        self.economy(1.0 / STEPS_PER_DAY as f64);
        if self.steps % STEPS_PER_DAY as u64 == 0 { self.daily(); }
    }

    fn daily(&mut self) {
        let day = self.day();
        // Fuel drifts around 1.0.
        self.fuel = (self.fuel + (1.0 - self.fuel) * 0.006 + (self.rand() - 0.5) * 0.03).clamp(0.55, 2.4);

        // Standing orders: match the cheapest rival, floor at 70%.
        for i in 0..self.routes.len() {
            let r = &self.routes[i];
            if !r.matching { continue; }
            let low = self.routes.iter().filter(|s| s.airline != r.airline && s.a == r.a && s.b == r.b)
                .map(|s| self.fare_now(s)).fold(f64::INFINITY, f64::min);
            if low.is_finite() { self.routes[i].fare = low.clamp(0.7, 1.6); }
        }

        self.wear_and_incidents();
        self.politics();

        for i in 0..self.airlines.len() {
            let ids: Vec<f64> = self.planes.iter().filter(|p| p.airline == i).map(|p| p.cond).collect();
            let a = &mut self.airlines[i];
            let cond = if ids.is_empty() { 70.0 } else { ids.iter().sum::<f64>() / ids.len() as f64 };
            a.rep += (20.0 + 0.45 * cond + 0.12 * a.trust - a.rep) * 0.012;
            a.trust = (a.trust + 0.05).min(100.0);
            a.red_days = if a.cash < 0.0 { a.red_days + 1 } else { 0 };
            for r in &mut a.relation { *r *= 0.996; }
            if a.red_days >= 30 { self.restructure(i); }
        }

        for w in self.wars.clone().iter().filter(|w| w.ends <= day) {
            let t = format!("{} and {} call off their fare war. Nobody won.", self.airlines[w.a].name, self.airlines[w.b].name);
            self.end_war(w.a, w.b);
            self.post("war", Some(w.a), t);
        }
        self.truces.retain(|t| t.ends > day);
        self.offers.retain(|o| o.expires > day);
        self.held.retain(|h| h.expires > day);
        self.close_auctions();
        self.world_events();
        self.cards();
        crate::ai::run(self);

        if day >= GAME_DAYS {
            self.finished = true;
            let best = (0..self.airlines.len()).max_by(|&x, &y| self.value(x).total_cmp(&self.value(y))).unwrap();
            let t = format!("Three years are up. {} rules the skies at {}.", self.airlines[best].name, money(self.value(best)));
            self.post("world", Some(best), t);
        }
    }

    fn wear_and_incidents(&mut self) {
        let day = self.day();
        let mut lost = vec![];
        for i in 0..self.planes.len() {
            let target = self.airlines[self.planes[i].airline].upkeep.target();
            self.planes[i].cond += (target - self.planes[i].cond) * 0.006;
            if self.planes[i].route.is_none() || self.planes[i].ready > day { continue; }
            let risk = 0.00003 + 0.0025 * ((60.0 - self.planes[i].cond).max(0.0) / 60.0).powi(2);
            if self.rand() >= risk { continue; }
            let p = self.planes[i].clone();
            let Some(r) = self.routes.iter().find(|r| Some(r.id) == p.route).cloned() else { continue };
            let major = self.rand() < 0.2;
            let (rep, op) = if major { (-25.0, -20.0) } else { (-9.0, -6.0) };
            let a = &mut self.airlines[p.airline];
            Self::bump(&mut a.rep, rep, 0.0);
            for ap in [r.a, r.b] { Self::bump(&mut a.opinion[AIRPORTS[ap].country], op, -100.0); }
            let (name, spec) = (a.name.clone(), p.kind.spec().name);
            let pair = format!("{}–{}", AIRPORTS[r.a].code, AIRPORTS[r.b].code);
            if major {
                a.cash -= 5e6;
                lost.push(p.id);
                self.post("incident", Some(p.airline), format!("{name} {spec} written off after a runway overrun on {pair}. Everyone got out. Regulators are furious."));
            } else {
                self.planes[i].ready = day + 10;
                self.planes[i].cond = p.cond.max(55.0);
                self.post("incident", Some(p.airline), format!("{name} {spec} makes an emergency landing on {pair}. Grounded for 10 days."));
            }
        }
        self.planes.retain(|p| !lost.contains(&p.id));
    }

    fn politics(&mut self) {
        let n = COUNTRIES.len();
        let mut total = vec![0.0; n];
        let mut routes = vec![0; n];
        let mut mine = vec![vec![0.0; n]; self.airlines.len()];
        for r in &self.routes {
            let (x, y) = (AIRPORTS[r.a].country, AIRPORTS[r.b].country);
            for c in if x == y { vec![x] } else { vec![x, y] } {
                total[c] += r.pax;
                routes[c] += 1;
                mine[r.airline][c] += r.pax;
            }
        }
        for i in 0..self.airlines.len() {
            let home = AIRPORTS[self.airlines[i].home].country;
            for c in 0..n {
                let share = if total[c] > 0.0 { mine[i][c] / total[c] } else { 0.0 };
                let a = &mut self.airlines[i];
                // Good service slowly wins a country over; neglect fades to neutral.
                let goal = if c == home { 30.0 } else { 0.0 } + if share > 0.0 { (a.rep - 45.0) * 0.8 } else { 0.0 };
                a.opinion[c] += (goal - a.opinion[c]) * 0.008;
                let d = if routes[c] >= 5 && share > HEAT_SHARE { (share - HEAT_SHARE) * 3.0 } else { -0.4 };
                Self::bump(&mut a.heat[c], d, 0.0);
                if a.heat[c] >= 100.0 { self.antitrust(i, c); }
            }
        }
    }

    fn antitrust(&mut self, i: usize, c: usize) {
        let fine = (self.airlines[i].cash * 0.1).max(3e6);
        self.airlines[i].cash -= fine;
        self.airlines[i].heat[c] = 35.0;
        Self::bump(&mut self.airlines[i].opinion[c], -10.0, -100.0);
        let ids: Vec<u32> = self.routes.iter()
            .filter(|r| r.airline == i && (AIRPORTS[r.a].country == c || AIRPORTS[r.b].country == c)).map(|r| r.id).collect();
        let mut tail = String::new();
        if !ids.is_empty() {
            let id = ids[self.pick(ids.len())];
            let r = self.routes.iter().find(|r| r.id == id).unwrap();
            tail = format!(" and strips its {}–{} slots", AIRPORTS[r.a].code, AIRPORTS[r.b].code);
            self.drop_route(id);
        }
        let t = format!("{} breaks up a monopoly: fines {} {}{tail}.", COUNTRIES[c], self.airlines[i].name, money(fine));
        self.post("politics", Some(i), t);
    }

    fn restructure(&mut self, i: usize) {
        let mut ids: Vec<(u32, f64)> = self.routes.iter().filter(|r| r.airline == i).map(|r| (r.id, r.profit)).collect();
        ids.sort_by(|x, y| x.1.total_cmp(&y.1));
        for (id, _) in ids.iter().take(ids.len().div_ceil(2)) { self.drop_route(*id); }
        let idle: Vec<Plane> = self.planes.iter().filter(|p| p.airline == i && p.route.is_none()).cloned().collect();
        let raised: f64 = idle.iter().map(|p| Self::resale(p) * 0.7).sum();
        self.planes.retain(|p| p.airline != i || p.route.is_some());
        let a = &mut self.airlines[i];
        a.cash += raised;
        if a.cash < 8e6 { a.debt += 8e6 - a.cash; a.cash = 8e6; }
        // Creditors write off part of the debt so there is a way back.
        a.debt *= 0.6;
        a.red_days = 0;
        Self::bump(&mut a.rep, -15.0, 0.0);
        let t = format!("{} files for bankruptcy protection. Planes sold, routes gone, still flying.", a.name);
        self.post("world", Some(i), t);
    }

    /// Close a route. Planes go idle; a slot freed at a full airport is auctioned.
    fn drop_route(&mut self, id: u32) {
        let Some(k) = self.routes.iter().position(|r| r.id == id) else { return };
        let full: Vec<usize> = [self.routes[k].a, self.routes[k].b].into_iter().filter(|&ap| self.used_slots(ap) >= self.slots[ap]).collect();
        self.routes.remove(k);
        for p in &mut self.planes { if p.route == Some(id) { p.route = None; } }
        for ap in full { self.open_auction(ap); }
    }

    fn open_auction(&mut self, ap: usize) {
        if self.auctions.iter().any(|a| a.airport == ap) { return; }
        let ends = self.day() + 8;
        self.auctions.push(Auction { airport: ap, bid: AIRPORTS[ap].size * 250e3, leader: None, ends });
        self.post("auction", None, format!("A slot opens at packed {}. Bidding closes in 8 days.", AIRPORTS[ap].code));
    }

    fn close_auctions(&mut self) {
        let day = self.day();
        for a in self.auctions.clone().into_iter().filter(|a| a.ends <= day) {
            if let Some(w) = a.leader {
                // The bid was paid when it was placed.
                self.held.push(Held { airport: a.airport, airline: w, expires: day + 60 });
                let t = format!("{} wins the {} slot for {}.", self.airlines[w].name, AIRPORTS[a.airport].code, money(a.bid));
                self.post("auction", Some(w), t);
            }
        }
        self.auctions.retain(|a| a.ends > day);
        // Packed airports slowly expand, one auctioned slot at a time.
        if day % 45 == 0 {
            let full: Vec<usize> = (0..AIRPORTS.len()).filter(|&i| self.used_slots(i) >= self.slots[i] && !self.auctions.iter().any(|a| a.airport == i)).collect();
            if !full.is_empty() {
                let ap = full[self.pick(full.len())];
                self.slots[ap] += 1;
                self.open_auction(ap);
            }
        }
    }

    fn world_events(&mut self) {
        let day = self.day();
        if day < 25 || self.rand() > 1.0 / 32.0 { return; }
        // Things happen where somebody flies.
        let mut busy: Vec<usize> = self.routes.iter().flat_map(|r| [r.a, r.b]).collect();
        busy.sort();
        busy.dedup();
        if busy.is_empty() { return; }
        let ap = busy[self.pick(busy.len())];
        let city = AIRPORTS[ap].code;
        match self.pick(4) {
            0 => {
                self.fuel = (self.fuel * 1.45).min(2.4);
                self.post("world", None, "Tanker trouble in the Strait of Hormuz. Fuel prices jump 45%.".into());
            }
            1 => {
                self.fuel = (self.fuel * 0.72).max(0.55);
                self.post("world", None, "Oil producers can't agree on quotas. Fuel gets cheap.".into());
            }
            2 => {
                self.closed[ap] = day + 7;
                self.post("world", None, format!("Severe storms shut {city} for a week. Nothing in or out."));
            }
            _ => {
                self.festive[ap] = day + 25;
                self.post("world", None, format!("Festival season in {city}. Demand up 60% for 25 days."));
            }
        }
    }

    // ---- dilemma cards ----------------------------------------------------

    fn cards(&mut self) {
        let day = self.day();
        for i in 0..self.airlines.len() {
            if let Some(c) = &self.airlines[i].card {
                if c.expires <= day { let _ = self.choose(i, 1); }
                continue;
            }
            if self.airlines[i].next_card > day { continue; }
            self.airlines[i].next_card = day + 28 + self.pick(20) as u32;
            let flying: Vec<u32> = self.planes.iter().filter(|p| p.airline == i && p.route.is_some() && p.ready <= day).map(|p| p.id).collect();
            if flying.is_empty() { continue; }
            let plane = flying[self.pick(flying.len())];
            let rid = self.planes.iter().find(|p| p.id == plane).unwrap().route;
            let r = self.routes.iter().find(|r| Some(r.id) == rid).unwrap().clone();
            let country = AIRPORTS[if self.rand() < 0.5 { r.a } else { r.b }].country;
            let mut rival = self.pick(self.airlines.len() - 1);
            if rival >= i { rival += 1; }
            let (pair, land, foe) = (format!("{}–{}", AIRPORTS[r.a].code, AIRPORTS[r.b].code), COUNTRIES[country], self.airlines[rival].name.clone());
            let id = self.pick(8);
            let (title, text, options, hints) = match id {
                0 => ("The mechanic's call", format!("Your chief mechanic wants a plane on {pair} grounded for a week. Every seat is sold for the holiday weekend."),
                    ["Ground it", "Fly it"], ["Lose a week of flights, +3 reputation", "+$600k, but the plane gets much worse"]),
                1 => ("Crew room revolt", "Your cabin crews want a raise, and they've already printed the placards.".into(),
                    ["Pay up", "Call their bluff"], ["-$2.0M, +5 reputation", "Half the time they walk: -12 reputation"]),
                2 => ("The minister's nephew", format!("A minister in {land} has a nephew who would make a wonderful regional director. He has never had a job."),
                    ["Hire him", "Decline politely"], ["+15 opinion there, -5 reputation", "-12 opinion there"]),
                3 => ("A brown envelope", format!("Someone left {foe}'s internal safety audit on your desk. It's ugly."),
                    ["Leak it to the press", "Send it back"], ["Their reputation -14. They'll know. -5 trust", "They owe you: relations +25"]),
                4 => ("Cheap fuel, no questions", "A trader offers 60 days of fuel at 35% off for $2.5M up front. Cash. Tonight.".into(),
                    ["Take the deal", "Walk away"], ["60% it's real, 40% he vanishes", "He sells it to a rival instead"]),
                5 => ("Stranded workers", format!("A labour agency collapsed, stranding hundreds of workers in {land}. They're asking you to fly them home."),
                    ["Fly them free", "Full fare"], ["-$1.5M, +8 reputation, +10 opinion there", "+$1.0M, -8 reputation"]),
                6 => ("It's on video", format!("A passenger was hauled off your {pair} flight. Eleven million views and climbing."),
                    ["Apologise and pay", "Deny everything"], ["-$1.0M, -2 reputation", "Half the time it blows up: -14 reputation"]),
                _ => ("Presidential charter", format!("The government of {land} needs a plane. Yours. For ten days. For free."),
                    ["Roll out the carpet", "It's in maintenance"], ["Lose a plane for 10 days, +18 opinion there", "-10 opinion there"]),
            };
            self.airlines[i].card = Some(Card {
                id, title: title.into(), text, options: options.map(String::from), hints: hints.map(String::from),
                expires: day + 10, plane, country, rival,
            });
        }
    }

    fn choose(&mut self, i: usize, option: usize) -> Res {
        if option > 1 { return Err("Pick option 0 or 1".into()); }
        let c = self.airlines[i].card.take().ok_or("No decision waiting")?;
        let day = self.day();
        let luck = self.rand();
        let name = self.airlines[i].name.clone();
        let mut said = None;
        let (mut cash, mut rep, mut op) = (0.0, 0.0, 0.0);
        match (c.id, option) {
            (0, 0) => { rep = 3.0; if let Some(p) = self.planes.iter_mut().find(|p| p.id == c.plane) { p.ready = day + 7; } }
            (0, _) => { cash = 6e5; if let Some(p) = self.planes.iter_mut().find(|p| p.id == c.plane) { p.cond = (p.cond - 40.0).max(5.0); } }
            (1, 0) => { cash = -2e6; rep = 5.0; }
            (1, _) => if luck < 0.5 { rep = -12.0; said = Some(format!("{name} crews walk out. Passengers camp in the terminals.")); }
                else { said = Some(format!("{name} faces down its cabin crews. This time.")); },
            (2, 0) => { op = 15.0; rep = -5.0; }
            (2, _) => op = -12.0,
            (3, 0) => {
                Self::bump(&mut self.airlines[c.rival].rep, -14.0, 0.0);
                Self::bump(&mut self.airlines[i].trust, -5.0, 0.0);
                self.relate(i, c.rival, -35.0);
                said = Some(format!("Leaked audit shames {}. They're pointing at {name}.", self.airlines[c.rival].name));
            }
            (3, _) => self.relate(i, c.rival, 25.0),
            (4, 0) => {
                cash = -2.5e6;
                if luck < 0.6 { self.airlines[i].cheap_fuel_until = day + 60; said = Some(format!("{name} is burning suspiciously cheap fuel.")); }
                else { said = Some(format!("{name} paid a fuel trader who doesn't seem to exist.")); }
            }
            (4, _) => self.airlines[c.rival].cheap_fuel_until = day + 60,
            (5, 0) => { cash = -1.5e6; rep = 8.0; op = 10.0; said = Some(format!("{name} flies stranded workers home for free.")); }
            (5, _) => { cash = 1e6; rep = -8.0; }
            (6, 0) => { cash = -1e6; rep = -2.0; }
            (6, _) => if luck < 0.5 { rep = -14.0; said = Some(format!("{name}'s denial lasted an hour. There was a second video.")); }
                else { said = Some(format!("The {name} video story fizzles out.")); },
            (_, 0) => { op = 18.0; if let Some(p) = self.planes.iter_mut().find(|p| p.id == c.plane) { p.ready = day + 10; } }
            _ => op = -10.0,
        }
        let a = &mut self.airlines[i];
        a.cash += cash;
        Self::bump(&mut a.rep, rep, 0.0);
        Self::bump(&mut a.opinion[c.country], op, -100.0);
        if let Some(t) = said { self.post("card", Some(i), t); }
        Ok(())
    }

    // ---- commands ---------------------------------------------------------

    /// Can `who` start flying this pair? Returns the total slot fee.
    pub fn check_open(&self, who: usize, a: usize, b: usize) -> Res<f64> {
        let (a, b) = (a.min(b), a.max(b));
        if a == b { return Err("Pick two different airports".into()); }
        if self.routes.iter().any(|r| r.airline == who && r.a == a && r.b == b) { return Err("You already fly this".into()); }
        for r in self.routes.iter().filter(|r| r.a == a && r.b == b && r.airline != who) {
            if self.has_pact(who, r.airline, Deal::NonCompete) {
                return Err(format!("Your non-compete with {} covers this route. Break it first", self.airlines[r.airline].name));
            }
        }
        let mut fee = 0.0;
        for ap in [a, b] {
            let c = AIRPORTS[ap].country;
            if self.airlines[who].opinion[c] <= BAN { return Err(format!("{} has banned you from new routes", COUNTRIES[c])); }
            if self.held.iter().any(|h| h.airport == ap && h.airline == who) { continue; }
            if self.used_slots(ap) >= self.slots[ap] { return Err(format!("{} has no free slots", AIRPORTS[ap].code)); }
            fee += self.slot_fee(who, ap);
        }
        Ok(fee)
    }

    fn own_route(&self, who: usize, id: u32) -> Res<usize> {
        self.routes.iter().position(|r| r.id == id && r.airline == who).ok_or("That isn't your route".into())
    }

    /// Put an idle plane on a route, or buy one if none is idle.
    fn station(&mut self, who: usize, route: u32, kind: Kind) {
        if let Some(p) = self.planes.iter_mut().find(|p| p.airline == who && p.kind == kind && p.route.is_none()) {
            p.route = Some(route);
            return;
        }
        self.airlines[who].cash -= kind.spec().price;
        let (id, ready) = (self.id(), self.day() + 6);
        self.planes.push(Plane { id, airline: who, kind, cond: 95.0, route: Some(route), ready });
    }
    pub fn plane_price(&self, who: usize, kind: Kind) -> f64 {
        if self.planes.iter().any(|p| p.airline == who && p.kind == kind && p.route.is_none()) { 0.0 } else { kind.spec().price }
    }
    fn afford(&self, who: usize, cost: f64) -> Res {
        if cost > self.airlines[who].cash { Err(format!("You're {} short", money(cost - self.airlines[who].cash))) } else { Ok(()) }
    }
    /// The loan that covers `cost` with $1M to spare: 0 if none is needed, None if the bank refuses.
    fn loan_for(&self, who: usize, cost: f64) -> Option<f64> {
        let (short, credit) = (cost - self.airlines[who].cash, self.credit(who));
        if short <= 0.0 { Some(0.0) } else if short > credit { None } else { Some((short + 1e6).min(credit)) }
    }
    fn fund(&mut self, who: usize, cost: f64, borrow: bool) -> Res {
        if !borrow { return self.afford(who, cost); }
        let loan = self.loan_for(who, cost).ok_or("The bank won't lend you that much")?;
        self.airlines[who].cash += loan;
        self.airlines[who].debt += loan;
        Ok(())
    }
    fn in_range(kind: Kind, a: usize, b: usize) -> Res {
        if distance(a, b) > kind.spec().range { Err(format!("The {} can't fly that far", kind.spec().name)) } else { Ok(()) }
    }
    fn rival(&self, who: usize, other: usize) -> Res {
        if other == who || other >= self.airlines.len() { Err("No such rival".into()) } else { Ok(()) }
    }

    pub fn apply(&mut self, who: usize, cmd: Command) -> Res {
        if who >= self.airlines.len() { return Err("No such airline".into()); }
        if self.finished { return Err("The game is over".into()); }
        self.execute(who, &cmd)?;
        self.log.push(Logged { step: self.steps, airline: who, cmd });
        Ok(())
    }

    fn execute(&mut self, who: usize, cmd: &Command) -> Res {
        let day = self.day();
        match *cmd {
            Command::OpenRoute { ref a, ref b, kind, borrow } => {
                let find = |c: &str| airport(c).ok_or(format!("Unknown airport {c}"));
                let (a, b) = (find(a)?, find(b)?);
                let (a, b) = (a.min(b), a.max(b));
                let fee = self.check_open(who, a, b)?;
                Self::in_range(kind, a, b)?;
                self.fund(who, fee + self.plane_price(who, kind), borrow)?;
                self.airlines[who].cash -= fee;
                for ap in [a, b] {
                    if let Some(k) = self.held.iter().position(|h| h.airport == ap && h.airline == who) { self.held.remove(k); }
                }
                let rivals: Vec<usize> = self.routes.iter().filter(|r| r.a == a && r.b == b).map(|r| r.airline).collect();
                let id = self.id();
                self.routes.push(Route { id, airline: who, a, b, fare: 1.0, matching: false, opened: day, trips: 0.0, pax: 0.0, load: 0.0, profit: 0.0 });
                self.station(who, id, kind);
                for &r in &rivals { self.relate(who, r, -12.0); }
                let mut t = format!("{} opens {}–{}", self.airlines[who].name, AIRPORTS[a].code, AIRPORTS[b].code);
                if let Some(&r) = rivals.first() { t += &format!(", straight into {}'s territory", self.airlines[r].name); }
                self.post("route", Some(who), t + ".");
            }
            Command::CloseRoute { route } => { self.own_route(who, route)?; self.drop_route(route); }
            Command::AddPlane { route, kind, borrow } => {
                let r = &self.routes[self.own_route(who, route)?];
                Self::in_range(kind, r.a, r.b)?;
                self.fund(who, self.plane_price(who, kind), borrow)?;
                self.station(who, route, kind);
            }
            Command::RemovePlane { route } => {
                self.own_route(who, route)?;
                if self.planes.iter().filter(|p| p.route == Some(route)).count() < 2 { return Err("Last plane: close the route instead".into()); }
                self.planes.iter_mut().rev().find(|p| p.route == Some(route)).unwrap().route = None;
            }
            Command::SellPlane { kind } => {
                let k = self.planes.iter().position(|p| p.airline == who && p.kind == kind && p.route.is_none() && p.ready <= day)
                    .ok_or("No idle plane of that type")?;
                let p = self.planes.remove(k);
                self.airlines[who].cash += Self::resale(&p);
            }
            Command::SetFare { route, fare } => {
                let k = self.own_route(who, route)?;
                self.routes[k].fare = fare.clamp(0.5, 1.6);
                self.routes[k].matching = false;
            }
            Command::SetMatch { route, on } => { let k = self.own_route(who, route)?; self.routes[k].matching = on; }
            Command::SetUpkeep { level } => self.airlines[who].upkeep = level,
            Command::Borrow { amount } => {
                if amount <= 0.0 { return Err("Amount must be positive".into()); }
                if amount > self.credit(who) + 1.0 { return Err(format!("The bank will lend you {} more", money(self.credit(who)))); }
                self.airlines[who].cash += amount;
                self.airlines[who].debt += amount;
            }
            Command::Repay { amount } => {
                if amount <= 0.0 { return Err("Amount must be positive".into()); }
                let x = amount.min(self.airlines[who].debt);
                self.afford(who, x)?;
                self.airlines[who].cash -= x;
                self.airlines[who].debt -= x;
            }
            Command::Propose { to, deal } => {
                self.rival(who, to)?;
                if self.has_pact(who, to, deal) { return Err("You already have that deal".into()); }
                if self.at_war(who, to) { return Err("You're in a fare war".into()); }
                if self.offers.iter().any(|o| o.from == who && o.to == to && o.deal == deal) { return Err("They're still thinking about it".into()); }
                let id = self.id();
                self.offers.push(Offer { id, from: who, to, deal, expires: day + 15 });
            }
            Command::Respond { offer, accept } => {
                let k = self.offers.iter().position(|o| o.id == offer && o.to == who).ok_or("That offer is gone")?;
                let o = self.offers.remove(k);
                let (f, t) = (self.airlines[o.from].name.clone(), self.airlines[who].name.clone());
                if accept {
                    if self.at_war(who, o.from) { return Err("You're in a fare war".into()); }
                    if !self.has_pact(who, o.from, o.deal) { self.pacts.push(Pact { a: o.from, b: who, deal: o.deal }); }
                    self.offers.retain(|x| !(x.deal == o.deal && x.from == who && x.to == o.from));
                    self.relate(who, o.from, 15.0);
                    self.post("deal", Some(o.from), format!("{f} and {t} sign a {}.", o.deal.name()));
                } else {
                    self.relate(who, o.from, -4.0);
                    self.post("deal", Some(who), format!("{t} turns down {f}'s {} offer.", o.deal.name()));
                }
            }
            Command::BreakDeal { with, deal } => {
                self.rival(who, with)?;
                if !self.has_pact(who, with, deal) { return Err("You have no such deal".into()); }
                self.betray(who, with, Some(deal));
            }
            Command::DeclareWar { on } => {
                self.rival(who, on)?;
                if self.at_war(who, on) { return Err("You're already at war".into()); }
                if self.truce(who, on) { return Err("There's a truce in force".into()); }
                let Some(&(a, b)) = self.shared_pairs(who, on).first() else { return Err("You need to share a route to fight over".into()) };
                if self.pacts.iter().any(|p| (p.a, p.b) == (who, on) || (p.a, p.b) == (on, who)) { self.betray(who, on, None); }
                self.wars.push(War { a: who, b: on, ends: day + 90 });
                self.offers.retain(|o| !((o.from, o.to) == (who, on) || (o.from, o.to) == (on, who)));
                self.relate(who, on, -30.0);
                let t = format!("FARE WAR! {} goes after {} over {}–{}.", self.airlines[who].name, self.airlines[on].name, AIRPORTS[a].code, AIRPORTS[b].code);
                self.post("war", Some(who), t);
            }
            Command::Concede { to } => {
                self.rival(who, to)?;
                if !self.at_war(who, to) { return Err("You're not at war".into()); }
                let shared = self.shared_pairs(who, to);
                self.end_war(who, to);
                // The loser leaves its best contested route.
                let best = self.routes.iter().filter(|r| r.airline == who && shared.contains(&(r.a, r.b)))
                    .max_by(|x, y| x.pax.total_cmp(&y.pax)).cloned();
                let mut t = format!("{} surrenders to {}", self.airlines[who].name, self.airlines[to].name);
                if let Some(r) = best {
                    t += &format!(" and pulls out of {}–{}", AIRPORTS[r.a].code, AIRPORTS[r.b].code);
                    self.drop_route(r.id);
                }
                self.post("war", Some(to), t + ".");
            }
            Command::Bid { ref airport, amount } => {
                let ap = crate::world::airport(airport).ok_or("Unknown airport")?;
                let k = self.auctions.iter().position(|a| a.airport == ap).ok_or("No auction there")?;
                let old = self.auctions[k].clone();
                if old.leader == Some(who) { return Err("You're already winning".into()); }
                let min = if old.leader.is_some() { old.bid * 1.1 } else { old.bid };
                if amount < min - 1.0 { return Err(format!("Bid at least {}", money(min))); }
                self.afford(who, amount)?;
                if let Some(l) = old.leader { self.airlines[l].cash += old.bid; }
                self.airlines[who].cash -= amount;
                let a = &mut self.auctions[k];
                a.bid = amount;
                a.leader = Some(who);
                a.ends = a.ends.max(day + 2);
            }
            Command::Lobby { country } => {
                if country >= COUNTRIES.len() { return Err("Unknown country".into()); }
                let ready = self.airlines[who].lobby_ready[country];
                if ready > day { return Err(format!("They'll take your calls again in {} days", ready - day)); }
                self.afford(who, 2e6)?;
                let a = &mut self.airlines[who];
                a.cash -= 2e6;
                a.lobby_ready[country] = day + 30;
                Self::bump(&mut a.opinion[country], 14.0, -100.0);
                Self::bump(&mut a.heat[country], -12.0, 0.0);
            }
            Command::Choose { option } => self.choose(who, option)?,
        }
        Ok(())
    }

    fn end_war(&mut self, x: usize, y: usize) {
        self.wars.retain(|w| !((w.a, w.b) == (x, y) || (w.a, w.b) == (y, x)));
        let ends = self.day() + 90;
        self.truces.push(War { a: x, b: y, ends });
    }

    /// Break one deal (or all of them) with another airline. Everyone notices.
    fn betray(&mut self, who: usize, with: usize, deal: Option<Deal>) {
        self.pacts.retain(|p| !(((p.a, p.b) == (who, with) || (p.a, p.b) == (with, who)) && deal.is_none_or(|d| d == p.deal)));
        Self::bump(&mut self.airlines[who].trust, -25.0, 0.0);
        self.relate(who, with, -40.0);
        let what = deal.map_or("every deal".into(), |d| format!("their {}", d.name()));
        let t = format!("{} tears up {what} with {}.", self.airlines[who].name, self.airlines[with].name);
        self.post("betrayal", Some(who), t);
    }

    /// The airline carrying the most passengers in a country.
    fn leader(&self, country: usize) -> Option<usize> {
        let mut pax = vec![0.0; self.airlines.len()];
        for r in self.routes.iter().filter(|r| AIRPORTS[r.a].country == country || AIRPORTS[r.b].country == country) { pax[r.airline] += r.pax; }
        (0..pax.len()).filter(|&i| pax[i] > 0.0).max_by(|&x, &y| pax[x].total_cmp(&pax[y]))
    }

    // ---- view -------------------------------------------------------------

    /// Everything a client needs to draw the game from one airline's seat.
    pub fn view(&self, me: usize) -> Value {
        let day = self.day();
        json!({
            "me": me, "day": day, "time": self.steps as f64 / STEPS_PER_DAY as f64, "days": GAME_DAYS, "finished": self.finished,
            "fuel": self.fuel,
            "airports": (0..AIRPORTS.len()).map(|i| json!({
                "slots": self.slots[i], "used": self.used_slots(i), "closed": self.closed[i].saturating_sub(day),
                "festive": self.festive[i].saturating_sub(day), "fee": self.slot_fee(me, i),
                "held": self.held.iter().filter(|h| h.airport == i && h.airline == me).count(),
            })).collect::<Vec<_>>(),
            "countries": (0..COUNTRIES.len()).map(|i| json!({
                "opinion": self.airlines[me].opinion[i].round(), "heat": self.airlines[me].heat[i].round(),
                "lobby_in": self.airlines[me].lobby_ready[i].saturating_sub(day), "leader": self.leader(i),
            })).collect::<Vec<_>>(),
            "airlines": self.airlines.iter().enumerate().map(|(i, a)| json!({
                "name": a.name, "code": a.code(), "color": a.color, "home": a.home, "value": self.value(i), "rep": a.rep, "trust": a.trust,
                "relation": a.relation[me], "war": self.at_war(me, i), "truce": self.truce(me, i),
                "codeshare": self.has_pact(me, i, Deal::Codeshare), "non_compete": self.has_pact(me, i, Deal::NonCompete),
                "shared": if i == me { 0 } else { self.shared_pairs(me, i).len() },
                "pending": self.offers.iter().filter(|o| o.from == me && o.to == i).map(|o| o.deal).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "self": {
                "cash": self.airlines[me].cash, "debt": self.airlines[me].debt, "net": self.airlines[me].net, "credit": self.credit(me),
                "upkeep": self.airlines[me].upkeep, "red_days": self.airlines[me].red_days,
                "cheap_fuel": self.airlines[me].cheap_fuel_until.saturating_sub(day), "card": self.airlines[me].card,
                "idle": KINDS.map(|k| self.planes.iter().filter(|p| p.airline == me && p.kind == k && p.route.is_none()).count()),
            },
            "routes": self.routes.iter().map(|r| {
                let planes: Vec<&Plane> = self.planes.iter().filter(|p| p.route == Some(r.id)).collect();
                let mut v = json!({
                    "id": r.id, "airline": r.airline, "a": r.a, "b": r.b, "fare": self.fare_now(r), "set_fare": r.fare, "price": ref_fare(distance(r.a, r.b)) * self.fare_now(r),
                    "load": r.load, "pax": r.pax, "km": distance(r.a, r.b), "opened": r.opened,
                    "planes": planes.iter().map(|p| json!({"id": p.id, "kind": p.kind, "ready_in": p.ready.saturating_sub(day), "cond": p.cond})).collect::<Vec<_>>(),
                });
                // Rivals' books are private.
                if r.airline == me { v["profit"] = json!(r.profit); v["matching"] = json!(r.matching); v["advice"] = json!(self.advice(r)); }
                v
            }).collect::<Vec<_>>(),
            "wars": self.wars.iter().map(|w| json!([w.a, w.b, w.ends - day])).collect::<Vec<_>>(),
            "offers": self.offers.iter().filter(|o| o.to == me).collect::<Vec<_>>(),
            "auctions": self.auctions.iter().map(|a| json!({"airport": a.airport, "bid": a.bid, "leader": a.leader, "ends_in": a.ends - day})).collect::<Vec<_>>(),
            "news": self.news.iter().rev().take(30).collect::<Vec<_>>(),
        })
    }

    /// One plain sentence about how a route is doing and what to try. None if it's fine.
    fn advice(&self, r: &Route) -> Option<String> {
        let day = self.day();
        for ap in [r.a, r.b] {
            if self.closed[ap] > day { return Some(format!("Storms have closed {} for {} more days.", AIRPORTS[ap].code, self.closed[ap] - day)); }
        }
        let next = self.planes.iter().filter(|p| p.route == Some(r.id)).map(|p| p.ready.saturating_sub(day)).min().unwrap_or(0);
        if next > 0 { return Some(format!("No plane flying yet. The next one is ready in {next} days.")); }
        if r.trips == 0.0 || day < r.opened + 3 { return Some("Just getting started. Give it a few days.".into()); }
        let price = |fare: f64| ref_fare(distance(r.a, r.b)) * fare;
        let foes: Vec<&Route> = self.routes.iter().filter(|s| s.a == r.a && s.b == r.b && s.airline != r.airline).collect();
        if let Some(f) = foes.iter().find(|f| self.at_war(f.airline, r.airline)) {
            return Some(format!("Your fare war with {} holds tickets down to ${:.0} here.", self.airlines[f.airline].name, price(self.fare_now(r))));
        }
        if r.load < 0.6 {
            let cheapest = foes.iter().min_by(|x, y| x.fare.total_cmp(&y.fare));
            return Some(match cheapest {
                Some(f) if f.fare < r.fare * 0.97 => format!("{} undercuts you: ${:.0} against your ${:.0}. Lower your fare or match theirs.", self.airlines[f.airline].name, price(f.fare), price(r.fare)),
                Some(f) => format!("{} is taking passengers here. Cut the fare, or find a codeshare partner.", self.airlines[f.airline].name),
                None if r.fare > 1.1 => "Too pricey: people are staying home. Try a lower fare.".into(),
                None => format!("Only about {:.0} people a day make this trip, and you fly {:.0} seats. Try a smaller plane.", self.pool(r.a, r.b), r.pax / r.load.max(0.01)),
            });
        }
        if r.profit < 0.0 {
            return Some(if r.fare < 0.95 { format!("Busy, but ${:.0} a ticket doesn't cover the costs. Raise the fare.", price(r.fare)) }
                else if self.fuel > 1.25 { "Fuel is expensive right now, and it's eating the profit.".into() }
                else { "The plane costs more to run than the tickets bring in. Try a higher fare or a different plane.".into() });
        }
        if r.load > 0.97 {
            let km = distance(r.a, r.b);
            let room = KINDS.iter().zip(self.estimates(r.airline, r.a, r.b)).any(|(k, gain)| gain > 0.0 && km <= k.spec().range);
            return Some(if room { "Every seat is sold. Add a plane or raise the fare." } else { "Every seat is sold, but there aren't enough people for another plane. Raise the fare." }.into());
        }
        None
    }

    /// The best few investments within reach, for players who ask where to fly.
    pub fn ideas(&self, who: usize) -> Value {
        let mut bases = vec![self.airlines[who].home];
        for r in self.routes.iter().filter(|r| r.airline == who) {
            for ap in [r.a, r.b] { if !bases.contains(&ap) { bases.push(ap); } }
        }
        let mut found: BTreeMap<(usize, usize), (f64, Value)> = BTreeMap::new();
        for &base in &bases {
            for other in 0..AIRPORTS.len() {
                let (a, b) = (base.min(other), base.max(other));
                if a == b || found.contains_key(&(a, b)) || demand(a, b) * ref_fare(distance(a, b)) < 20e3 { continue; }
                let mine = self.routes.iter().find(|r| r.airline == who && r.a == a && r.b == b);
                // Only grow a route that is already full with everything delivered.
                if mine.is_some_and(|r| r.load < 0.85 || self.planes.iter().any(|p| p.route == Some(r.id) && p.ready > self.day())) { continue; }
                let Ok(fee) = (if mine.is_some() { Ok(0.0) } else { self.check_open(who, a, b) }) else { continue };
                for (k, profit) in KINDS.into_iter().zip(self.estimates(who, a, b)) {
                    if distance(a, b) > k.spec().range { continue; }
                    let cost = fee + self.plane_price(who, k);
                    let Some(loan) = self.loan_for(who, cost) else { continue };
                    if profit < 10e3 { continue; }
                    let score = profit / (cost + 10e6) * if loan > 0.0 { 0.8 } else { 1.0 };
                    if found.get(&(a, b)).is_none_or(|f| score > f.0) {
                        let rivals = self.routes.iter().filter(|r| r.a == a && r.b == b && r.airline != who).count();
                        found.insert((a, b), (score, json!({"a": a, "b": b, "route": mine.map(|r| r.id), "kind": k, "name": k.spec().name,
                            "profit": profit, "cost": cost, "loan": loan, "rivals": rivals})));
                    }
                }
            }
        }
        let mut list: Vec<_> = found.into_values().collect();
        list.sort_by(|x, y| y.0.total_cmp(&x.0));
        json!(list.into_iter().take(4).map(|x| x.1).collect::<Vec<_>>())
    }

    /// What it would cost and earn to fly a pair, per plane type.
    pub fn quote(&self, who: usize, a: usize, b: usize) -> Value {
        let (a, b) = (a.min(b), a.max(b));
        let mine = self.routes.iter().any(|r| r.airline == who && r.a == a && r.b == b);
        let open = if mine { Ok(0.0) } else { self.check_open(who, a, b) };
        json!({
            "km": distance(a, b), "demand": self.pool(a, b), "fare": ref_fare(distance(a, b)),
            "fee": open.as_ref().ok(), "error": open.as_ref().err(),
            "rivals": self.routes.iter().filter(|r| r.a == a && r.b == b && r.airline != who).map(|r| r.airline).collect::<Vec<_>>(),
            "kinds": KINDS.into_iter().zip(self.estimates(who, a, b)).map(|(k, profit)| json!({
                "kind": k, "name": k.spec().name, "seats": k.spec().seats, "price": self.plane_price(who, k),
                "short": (self.plane_price(who, k) + open.as_ref().unwrap_or(&0.0) - self.airlines[who].cash).max(0.0),
                "loan": self.loan_for(who, self.plane_price(who, k) + open.as_ref().unwrap_or(&0.0)),
                "in_range": distance(a, b) <= k.spec().range, "profit": profit,
            })).collect::<Vec<_>>(),
        })
    }
}
