//! The rules engine. Everyone (human, scripted rival, future LLM agent) acts
//! only through `Game::apply`, and the world only moves through `Game::step`.
//! Same seed + same commands = same game.
use crate::deals::*;
use crate::growth::*;
use crate::slots::*;
use crate::world::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const STEPS_PER_DAY: u32 = 8;
pub const GAME_DAYS: u32 = 1095;
pub const OUTSIDE: f64 = 0.55; // pull of "not flying" on each city pair
pub const WAR_FARE: f64 = 0.65;
pub const HEAT_SHARE: f64 = 0.5;
/// A country expects its own airline to be big.
pub const HOME_SHARE: f64 = 0.75;
pub const BAN: f64 = -60.0;
/// Lobbying: price, opinion gained, monopoly heat lost, days between calls.
pub const LOBBY: (f64, f64, f64, u32) = (2e6, 14.0, 12.0, 30);
/// Days from order to delivery, for a truce, to use a slot you got, and for an auction.
pub const DELIVERY: u32 = 6;
pub const TRUCE: u32 = 90;
pub const HOLD: u32 = 60;
pub const BIDDING: u32 = 8;
/// Trust lost by breaking a deal early.
pub const BETRAYAL: f64 = 25.0;
/// Share of its upkeep a plane costs while it isn't flying.
pub const IDLE: f64 = 0.4;
/// Days of route profit counted in an airline's value.
pub const WORTH_DAYS: f64 = 180.0;
/// How much more people fly each year.
pub const GROWTH: f64 = 0.15;
pub const START_CASH: f64 = 40e6;
/// Ground handling per passenger.
pub const HANDLING: f64 = 9.0;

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
    pub fn cost(self) -> f64 { match self { Upkeep::Lean => 0.7, Upkeep::Standard => 1.0, Upkeep::Premium => 1.25 } }
    pub fn target(self) -> f64 { match self { Upkeep::Lean => 20.0, Upkeep::Standard => 72.0, Upkeep::Premium => 92.0 } }
}

/// The whole player API.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// With `borrow`, the bank covers whatever you're short.
    OpenRoute { a: String, b: String, kind: Kind, #[serde(default)] borrow: bool, #[serde(default)] fare: Option<f64>, #[serde(default)] service: Service },
    CloseRoute { route: u32 },
    AddPlane { route: u32, kind: Kind, #[serde(default)] borrow: bool },
    RemovePlane { route: u32 },
    /// Sell a parked plane: a particular one, or any of its kind.
    SellPlane { kind: Kind, #[serde(default)] plane: Option<u32> },
    /// Buy planes to keep parked until you need them.
    BuyPlanes { kind: Kind, count: u32, #[serde(default)] borrow: bool },
    /// Move a plane to one of your routes, or park it.
    Assign { plane: u32, route: Option<u32> },
    Upgrade { planes: Vec<u32>, what: Upgrade },
    SetService { route: u32, service: Service },
    /// Let the route set its own fare. Needs the Route strategy research.
    SetAuto { route: u32, on: bool },
    OpenHub { airport: String },
    UpgradeHub { airport: String },
    Research { topic: usize },
    Contract { id: u32, accept: bool },
    /// Fare as a multiple of the standard fare, 0.5 to 1.6.
    SetFare { route: u32, fare: f64 },
    /// Standing order: keep matching the cheapest rival, never below 70%.
    SetMatch { route: u32, on: bool },
    SetUpkeep { level: Upkeep },
    Borrow { amount: f64 },
    Repay { amount: f64 },
    /// Offer a deal. `pay` is what you'd pay them, dollars a day. Negative asks them to pay.
    Propose { to: usize, deal: Deal, #[serde(default)] pay: f64 },
    /// Answer an offer with different money: `pay` is what they'd pay you. With `free`, you promise nothing yourself.
    Counter { offer: u32, pay: f64, #[serde(default)] free: bool },
    Respond { offer: u32, accept: bool },
    BreakDeal { with: usize, deal: Deal },
    /// Start a fare war. With `demand`, an airport code, it ends when they give you a slot there.
    DeclareWar { on: usize, #[serde(default)] demand: Option<String> },
    Concede { to: usize },
    Bid { airport: String, amount: f64 },
    /// Offer an airline money for one of its slots.
    AskSlot { from: usize, airport: String, pay: f64 },
    /// Offer one of your own slots to someone.
    SellSlot { to: usize, airport: String, pay: f64 },
    /// Name your price for a slot somebody wants.
    PriceSlot { ask: u32, pay: f64 },
    AnswerSlot { ask: u32, accept: bool },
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
    /// The day the bank comes for planes, if it has called in the loan.
    #[serde(default)] pub called: Option<u32>,
    /// No new loans before this day.
    #[serde(default)] pub frozen: u32,
    #[serde(default)] pub busts: u32,
    pub card: Option<Card>,
    pub next_card: u32,
    pub lobby_ready: Vec<u32>,
    pub cheap_fuel_until: u32,
    pub think_at: u32,
    #[serde(default)] pub stage: usize,
    #[serde(default)] pub hubs: Vec<Hub>,
    /// Passengers carried, ever.
    #[serde(default)] pub flown: f64,
    /// Company value at the end of each day, in steps of $100K. The last entry is today's.
    #[serde(default)] pub worth: Vec<i32>,
    /// Its routes, with small ones counting for less than 1. Sets the head office bill.
    #[serde(default)] pub size: f64,
    /// Finished research.
    #[serde(default)] pub done: Vec<usize>,
    /// Research under way and the day it finishes.
    #[serde(default)] pub lab: Option<(usize, u32)>,
    #[serde(default)] pub contracts: Vec<Contract>,
    #[serde(default)] pub next_contract: u32,
    #[serde(default)] pub month: Month,
    #[serde(default)] pub wings: u32,
    /// Countries served at least once.
    #[serde(default)] pub visited: Vec<usize>,
    /// Last registration number handed out.
    #[serde(default)] pub plane_no: u32,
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
    #[serde(default)] pub no: u32,
    /// Fuel efficiency upgrades fitted, 0 to 3.
    #[serde(default)] pub fuel: u32,
    /// Extra fuel tanks fitted, 0 to 2.
    #[serde(default)] pub tanks: u32,
    #[serde(default)] pub cabin: Cabin,
    #[serde(default)] pub flights: f64,
    #[serde(default)] pub earned: f64,
}

impl Plane {
    pub fn seats(&self) -> f64 { (self.kind.spec().seats * self.cabin.seats()).round() }
    pub fn range(&self) -> f64 { self.kind.spec().range * (1.0 + 0.08 * self.tanks as f64) }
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
    /// Freight route: `pax` and `seats` count tonnes.
    #[serde(default)] pub cargo: bool,
    #[serde(default)] pub service: Service,
    #[serde(default)] pub auto: bool,
    /// Passengers or tonnes carried since opening.
    #[serde(default)] pub carried: f64,
    /// Highest mastery already announced.
    #[serde(default)] pub medal: usize,
    #[serde(default)] pub seats: f64,
    /// Connecting travellers offered per day, and what they'd pay.
    #[serde(default)] pub via: f64,
    #[serde(default)] pub via_pay: f64,
    /// What those travellers pay for the other half of their trip, on your other routes.
    #[serde(default)] pub feeds: f64,
    /// Connecting travellers actually aboard per day.
    #[serde(default)] pub linked: f64,
    /// Of those offered, how many come from codeshare partners.
    #[serde(default)] pub shared: f64,
    /// Its share of head office, dollars a day.
    #[serde(default)] pub office: f64,
}

impl Route {
    pub fn same(&self, a: usize, b: usize, cargo: bool) -> bool { (self.a, self.b, self.cargo) == (a, b, cargo) }
    pub fn rivals(&self, o: &Route) -> bool { self.airline != o.airline && self.same(o.a, o.b, o.cargo) }
}

/// A fare and service level to try out.
#[derive(Clone, Copy)]
pub struct Plan { pub fare: f64, pub service: Service }
/// What one more plane should do, per day.
#[derive(Clone, Copy)]
/// `profit` is for the whole airline: it has the extra head office cost (`office`) taken out, and
/// includes what connecting travellers pay on your other routes (`feeds`).
pub struct Estimate { pub profit: f64, pub pax: f64, pub load: f64, pub linked: f64, pub office: f64, pub feeds: f64 }

#[derive(Serialize, Deserialize, Clone)]
pub struct Pact { pub a: usize, pub b: usize, pub deal: Deal,
    /// Day it runs out.
    #[serde(default)] pub ends: u32,
    /// Dollars a day a pays b. Negative: b pays a.
    #[serde(default)] pub pay: f64,
    /// What a and b promise to leave alone.
    #[serde(default)] pub stay: (Stay, Stay),
}

impl Pact {
    pub fn other(&self, who: usize) -> usize { if self.a == who { self.b } else { self.a } }
    pub fn promise(&self, who: usize) -> Option<&Stay> { if self.a == who { Some(&self.stay.0) } else if self.b == who { Some(&self.stay.1) } else { None } }
}

/// A refusal, remembered so the same offer doesn't come straight back.
#[derive(Serialize, Deserialize, Clone)]
pub struct Snub { pub from: usize, pub to: usize, pub deal: Deal, pub until: u32 }

#[derive(Serialize, Deserialize, Clone)]
pub struct War { pub a: usize, pub b: usize, pub ends: u32,
    /// The airport where `a` wants `b` to give up a slot. Surrendering means handing it over.
    #[serde(default)] pub demand: Option<usize>,
    /// `b`'s routes that `a` undercuts with cheap connections through its own hub.
    #[serde(default)] pub hit: Vec<u32>,
}
/// Longest a fare war lasts.
pub const WAR_DAYS: u32 = 90;

#[derive(Serialize, Deserialize, Clone)]
pub struct Offer { pub id: u32, pub from: usize, pub to: usize, pub deal: Deal, pub expires: u32,
    /// Dollars a day the sender would pay. Negative: the sender wants to be paid.
    #[serde(default)] pub pay: f64,
    /// What the sender and the receiver would promise to leave alone.
    #[serde(default)] pub stay: (Stay, Stay),
    /// An answer to an earlier offer. It can only be taken or left.
    #[serde(default)] pub counter: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Auction { pub airport: usize, pub bid: f64, pub leader: Option<usize>, pub ends: u32 }

/// A slot won at auction but not used yet.
#[derive(Serialize, Deserialize, Clone)]
pub struct Held { pub airport: usize, pub airline: usize, pub expires: u32 }

#[derive(Serialize, Deserialize, Clone)]
pub struct News { pub id: u32, pub day: u32, pub kind: String, pub who: Option<usize>, pub text: String,
    /// Shown to this airline alone.
    #[serde(default)] pub only: Option<usize> }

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
    #[serde(default)] pub snubs: Vec<Snub>,
    pub auctions: Vec<Auction>,
    pub held: Vec<Held>,
    #[serde(default)] pub slot_asks: Vec<SlotAsk>,
    #[serde(default)] pub refusals: Vec<Refusal>,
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
    /// Clippings for the next issue of the paper, and every issue so far.
    #[serde(default)] pub desk: Vec<News>,
    #[serde(default)] pub papers: Vec<crate::paper::Issue>,
}

type Res<T = ()> = Result<T, String>;

/// Slots a new game starts with. The airports everyone wants are the tightest.
pub fn scarce(slots: u32) -> u32 { (slots as f64 * if slots >= 10 { 0.4 } else if slots >= 7 { 0.5 } else { 0.7 }).round().max(2.0) as u32 }

/// Head office cost a day. It grows faster than the network: big airlines are clumsy.
pub fn office(size: f64) -> f64 { 3e3 * size + 2.8e3 * size * size }
/// How much of a full route this is to run. Small planes on short hops count for a fraction.
fn share(work: f64) -> f64 { (work / 0.5).min(1.0).powf(1.5) }

/// Who flies what, gathered in one pass so busy loops don't rescan every route.
/// Holds positions in `routes` and `planes`: build a new one after anything opens, closes, moves or makes a deal.
pub struct Lookup {
    n: usize,
    /// Routes of airline x touching airport ap, at `x * AIRPORTS.len() + ap`.
    touch: Vec<u32>,
    /// Routes on each city pair (smaller airport first), passengers and freight, in route order.
    pairs: BTreeMap<(usize, usize), Vec<usize>>,
    codeshare: Vec<bool>,
    war: Vec<bool>,
    /// Routes undercut in a squeeze.
    hit: Vec<u32>,
    /// Planes on each route, in fleet order.
    on_route: BTreeMap<u32, Vec<usize>>,
    used: Vec<u32>,
    /// Each airline's routes, in route order.
    mine: Vec<Vec<usize>>,
    /// Planes without a route, in fleet order.
    idle: Vec<usize>,
}

impl Lookup {
    /// How many routes `who` has at this airport.
    pub fn touching(&self, who: usize, ap: usize) -> u32 { self.touch[who * AIRPORTS.len() + ap] }
    pub fn on_pair(&self, a: usize, b: usize) -> &[usize] { self.pairs.get(&(a.min(b), a.max(b))).map_or(&[], |v| v.as_slice()) }
    pub fn planes(&self, route: u32) -> &[usize] { self.on_route.get(&route).map_or(&[], |v| v.as_slice()) }
    pub fn routes_of(&self, who: usize) -> &[usize] { &self.mine[who] }
}

/// Chance a day that something goes wrong on a plane in this condition.
pub fn risk(cond: f64) -> f64 { 0.00003 + 0.0025 * ((60.0 - cond).max(0.0) / 60.0).powi(2) }
/// How much more or less a fare draws than the standard one.
pub fn fare_pull(fare: f64) -> f64 { (-2.6 * (fare - 1.0)).exp() }

pub fn money(v: f64) -> String {
    let s = if v < 0.0 { "-" } else { "" };
    let v = v.abs();
    if v >= 1e9 { format!("{s}${:.2}B", v / 1e9) }
    else if v >= 1e6 { format!("{s}${:.1}M", v / 1e6) }
    else { format!("{s}${:.0}K", v / 1e3) }
}

pub const DILEMMAS: usize = 8;
/// A dilemma card: title, story, the two options and what they do.
pub fn dilemma(id: usize, pair: &str, land: &str, foe: &str) -> (&'static str, String, [&'static str; 2], [&'static str; 2]) {
    match id {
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
    }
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
                aggression: 0.5, loyalty: 0.5, cash: START_CASH, debt: 0.0, rep: 55.0, trust: 60.0,
                upkeep: Upkeep::Standard, opinion, heat: vec![0.0; COUNTRIES.len()], relation: vec![0.0; SEATS],
                net: 0.0, red_days: 0, called: None, frozen: 0, busts: 0, card: None, next_card: 18 + 5 * i as u32,
                lobby_ready: vec![0; COUNTRIES.len()], cheap_fuel_until: 0, think_at: 2 + i as u32,
                stage: 0, hubs: vec![Hub { airport: home, level: 0 }], flown: 0.0, worth: vec![], size: 0.0, done: vec![], lab: None, contracts: vec![], next_contract: 0,
                month: Month::default(), wings: 0, visited: vec![AIRPORTS[home].country], plane_no: 0,
            }
        }).collect();
        let mut g = Game {
            seed, rng: seed ^ 0x9E37_79B9_7F4A_7C15, steps: 0, next_id: 1, airlines,
            planes: vec![], routes: vec![], pacts: vec![], wars: vec![], truces: vec![], offers: vec![], snubs: vec![],
            auctions: vec![], held: vec![], slot_asks: vec![], refusals: vec![], slots: AIRPORTS.iter().map(|a| scarce(a.slots)).collect(),
            closed: vec![0; AIRPORTS.len()], festive: vec![0; AIRPORTS.len()], fuel: 1.0,
            news: vec![], log: vec![], handovers: vec![], finished: false, desk: vec![], papers: vec![],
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
            for _ in 0..2 { g.deliver(airline, Kind::Atr72, None, 80.0, 0); }
        }
        g.post("world", None, format!("{} airlines. {} airports. Three years. Go.", g.airlines.len(), AIRPORTS.len()));
        g.keep_score();
        g
    }

    /// Note what everyone is worth today, for the trends.
    fn keep_score(&mut self) {
        for i in 0..self.airlines.len() {
            let v = (self.value(i) / 1e5).round() as i32;
            self.airlines[i].worth.push(v);
        }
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
        // Airlines from before careers and hubs keep the standing their planes and routes imply.
        let day = self.day();
        for i in 0..self.airlines.len() {
            if !self.airlines[i].hubs.is_empty() { continue; }
            let airport = self.airlines[i].home;
            self.airlines[i].hubs.push(Hub { airport, level: 0 });
            self.airlines[i].stage = self.planes.iter().filter(|p| p.airline == i).map(|p| p.kind.spec().stage).max().unwrap_or(0);
            let mut no = 0;
            for p in self.planes.iter_mut().filter(|p| p.airline == i) { no += 1; p.no = no; }
            self.airlines[i].plane_no = no;
            let mut seen = vec![AIRPORTS[self.airlines[i].home].country];
            for r in self.routes.iter_mut().filter(|r| r.airline == i) {
                r.carried = r.pax * day.saturating_sub(r.opened) as f64;
                r.medal = mastery(r.carried);
                self.airlines[i].flown += r.carried;
                for c in [AIRPORTS[r.a].country, AIRPORTS[r.b].country] { if !seen.contains(&c) { seen.push(c); } }
            }
            self.airlines[i].visited = seen;
        }
        for i in 0..self.airlines.len() { self.measure(i); }
        // Deals from before they had terms: fill in what they'd promise today, and give them a full run.
        let look = self.lookup();
        for k in 0..self.pacts.len() {
            if self.pacts[k].ends > 0 { continue; }
            // Spread out, so they don't all end on one day.
            self.pacts[k].ends = day + 60 + (k as u32 * 29) % 120;
            if self.pacts[k].deal == Deal::NonCompete { self.pacts[k].stay = self.worth(&look, self.pacts[k].a, self.pacts[k].b, Deal::NonCompete).stay; }
        }
        for k in 0..self.offers.len() {
            let o = &self.offers[k];
            if o.deal == Deal::NonCompete && o.stay == Default::default() { self.offers[k].stay = self.worth(&look, o.from, o.to, o.deal).stay; }
        }
        self.offers.retain(|o| o.deal == Deal::Codeshare || o.stay != Default::default());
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

    pub fn id(&mut self) -> u32 { self.next_id += 1; self.next_id }

    pub fn post(&mut self, kind: &str, who: Option<usize>, text: String) {
        let (id, day) = (self.id(), self.day());
        self.news.push(News { id, day, kind: kind.into(), who, text, only: None });
        self.clip();
        if self.news.len() > 160 { self.news.remove(0); }
    }
    /// News for one airline's eyes only.
    pub fn tell(&mut self, who: usize, kind: &str, text: String) {
        if self.airlines[who].ai { return; }
        self.post(kind, Some(who), text);
        self.news.last_mut().unwrap().only = Some(who);
        let id = self.next_id;
        self.desk.retain(|n| n.id != id);
    }

    pub fn set_ai(&mut self, airline: usize, ai: bool) {
        if self.airlines[airline].ai == ai { return; }
        self.airlines[airline].ai = ai;
        self.handovers.push(Handover { step: self.steps, airline, ai });
    }

    pub fn lookup(&self) -> Lookup {
        let (n, places) = (self.airlines.len(), AIRPORTS.len());
        let mut x = Lookup { n, touch: vec![0; n * places], pairs: BTreeMap::new(), codeshare: vec![false; n * n], war: vec![false; n * n], hit: vec![], on_route: BTreeMap::new(), used: vec![0; places], mine: vec![vec![]; n], idle: vec![] };
        for (i, r) in self.routes.iter().enumerate() {
            x.touch[r.airline * places + r.a] += 1;
            if r.b != r.a { x.touch[r.airline * places + r.b] += 1; }
            x.pairs.entry((r.a.min(r.b), r.a.max(r.b))).or_default().push(i);
            x.mine[r.airline].push(i);
            for ap in [r.a, r.b] { if self.hub(r.airline, ap).is_none() { x.used[ap] += 1; } if r.a == r.b { break; } }
        }
        for h in &self.held { x.used[h.airport] += 1; }
        for a in &self.auctions { x.used[a.airport] += 1; }
        for p in self.pacts.iter().filter(|p| p.deal == Deal::Codeshare) { x.codeshare[p.a * n + p.b] = true; x.codeshare[p.b * n + p.a] = true; }
        for w in &self.wars { x.war[w.a * n + w.b] = true; x.war[w.b * n + w.a] = true; x.hit.extend(&w.hit); }
        for (k, p) in self.planes.iter().enumerate() {
            match p.route { Some(id) => x.on_route.entry(id).or_default().push(k), None => x.idle.push(k) }
        }
        x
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
    pub fn bump(v: &mut f64, d: f64, lo: f64) { *v = (*v + d).clamp(lo, 100.0); }

    pub fn used_slots(&self, ap: usize) -> u32 {
        // Airlines own the terminal at their hubs and need no slots there.
        (self.routes.iter().filter(|r| (r.a == ap || r.b == ap) && self.hub(r.airline, ap).is_none()).count()
            + self.held.iter().filter(|h| h.airport == ap).count()
            + self.auctions.iter().filter(|a| a.airport == ap).count()) as u32
    }
    /// Airlines sharing at least one city pair with `x`.
    pub fn shared_pairs(&self, x: usize, y: usize) -> Vec<(usize, usize)> {
        self.routes.iter().filter(|r| r.airline == x)
            .filter(|r| self.routes.iter().any(|s| s.airline == y && s.same(r.a, r.b, r.cargo)))
            .map(|r| (r.a, r.b)).collect()
    }

    fn slot_fee_at(&self, who: usize, ap: usize, used: u32) -> f64 {
        let p = &AIRPORTS[ap];
        let crowd = used as f64 / self.slots[ap] as f64;
        p.size * 150e3 * (1.0 + 1.5 * crowd) * (1.0 - self.airlines[who].opinion[p.country] / 200.0) * if self.has(who, 3) { 0.7 } else { 1.0 }
    }

    pub fn resale(p: &Plane) -> f64 { p.kind.spec().price * (0.35 + 0.4 * p.cond / 100.0) }

    pub fn value(&self, who: usize) -> f64 {
        let a = &self.airlines[who];
        a.cash - a.debt
            + self.planes.iter().filter(|p| p.airline == who).map(Self::resale).sum::<f64>()
            + self.routes.iter().filter(|r| r.airline == who).map(|r| r.profit.max(0.0) * WORTH_DAYS).sum::<f64>()
    }

    // ---- economy ----------------------------------------------------------

    /// People who want to fly a city pair today.
    pub fn pool(&self, a: usize, b: usize) -> f64 { self.market(a, b, false) }
    pub fn market(&self, a: usize, b: usize, cargo: bool) -> f64 {
        let d = self.day();
        if self.closed[a] > d || self.closed[b] > d { return 0.0; }
        let fest = if self.festive[a] > d || self.festive[b] > d { 1.6 } else { 1.0 };
        (if cargo { freight(a, b) } else { demand(a, b) }) * fest * (1.0 + GROWTH * d as f64 / 365.0)
    }

    /// How strongly an airline attracts passengers on a city pair, per root trip at the standard fare.
    fn appeal(&self, x: &Lookup, who: usize, a: usize, b: usize) -> f64 {
        // Routes touching either airport, leaving out the pair itself.
        let friend = |y: usize| y != who && x.codeshare[who * x.n + y];
        let touching = |y: usize| x.touch[y * AIRPORTS.len() + a] as i64 + if b != a { x.touch[y * AIRPORTS.len() + b] as i64 } else { 0 };
        let (mut own, mut friends) = (touching(who), (0..x.n).filter(|&y| friend(y)).map(touching).sum::<i64>());
        for &i in x.on_pair(a, b) {
            let r = &self.routes[i];
            // It touches both ends, so it was counted twice, and the pair itself doesn't count at all.
            let over = i64::from(a != b) + i64::from((r.a, r.b) == (a, b));
            if r.airline == who { own -= over; } else if friend(r.airline) { friends -= over; }
        }
        let (own, friends) = (own as f64, friends as f64);
        (0.4 + self.airlines[who].rep / 100.0) * (1.0 + 0.04 * own.min(6.0) + 0.08 * friends.min(4.0))
    }
    pub fn pull(&self, x: &Lookup, who: usize, a: usize, b: usize, trips: f64, fare: f64, service: Service) -> f64 {
        self.appeal(x, who, a, b) * trips.sqrt() * fare_pull(fare) * service.draw()
    }
    fn trips(&self, who: usize, kind: Kind, km: f64) -> f64 { kind.trips(km) * if self.has(who, 0) { 1.05 } else { 1.0 } }

    pub fn fare_now(&self, x: &Lookup, r: &Route) -> f64 {
        let war = x.on_pair(r.a, r.b).iter().map(|&i| &self.routes[i]).any(|s| s.rivals(r) && x.war[s.airline * x.n + r.airline]);
        if war || x.hit.contains(&r.id) { r.fare.min(WAR_FARE) } else { r.fare }
    }

    pub fn fuel_for(&self, who: usize) -> f64 {
        self.fuel * if self.airlines[who].cheap_fuel_until > self.day() { 0.65 } else { 1.0 }
    }

    /// Daily cost of one plane flying a distance, including crew and parts.
    pub fn plane_cost(&self, who: usize, kind: Kind, km: f64, fuel: u32, tanks: u32) -> f64 { self.plane_cost_at(who, kind, km, fuel, tanks, self.fuel_for(who)) }
    /// The same, at another fuel price.
    pub fn plane_cost_at(&self, who: usize, kind: Kind, km: f64, fuel: u32, tanks: u32, price: f64) -> f64 {
        let s = kind.spec();
        let burn = s.burn * (1.0 - 0.06 * fuel as f64) * (1.0 + 0.02 * tanks as f64) * if self.has(who, 1) { 0.94 } else { 1.0 };
        let upkeep = s.upkeep * self.airlines[who].upkeep.cost() * if self.has(who, 2) { 0.92 } else { 1.0 };
        (self.trips(who, kind, km) * 2.0 * km * burn * price + upkeep) * if kind.cargo() && self.has(who, 8) { 0.88 } else { 1.0 }
    }

    /// Expected extra profit per day from putting one more plane on a pair, for each of `KINDS`.
    /// `plan` tries another fare and service; without one, a route keeps what it has.
    pub fn estimates(&self, who: usize, a: usize, b: usize, cargo: bool, plan: Option<Plan>) -> [Estimate; KINDS.len()] {
        self.estimates_in(&self.lookup(), who, a, b, cargo, plan)
    }
    pub fn estimates_in(&self, x: &Lookup, who: usize, a: usize, b: usize, cargo: bool, plan: Option<Plan>) -> [Estimate; KINDS.len()] {
        let (a, b) = (a.min(b), a.max(b));
        let km = distance(a, b);
        let pair = x.on_pair(a, b);
        let mine = pair.iter().map(|&i| &self.routes[i]).find(|r| r.airline == who && r.same(a, b, cargo));
        let plan = plan.unwrap_or(mine.map_or(Plan { fare: 1.0, service: Service::Comfort }, |r| Plan { fare: r.fare, service: r.service }));
        let (mut trips, mut seats, mut now, mut linked, mut work) = (0.0, 0.0, 0.0, 0.0, 0.0);
        if let Some(r) = mine {
            for p in x.planes(r.id).iter().map(|&k| &self.planes[k]) {
                trips += self.trips(who, p.kind, km);
                work += p.kind.work(self.trips(who, p.kind, km), km);
                seats += self.trips(who, p.kind, km) * 2.0 * p.seats();
            }
            linked = r.linked;
        }
        let rivals: f64 = pair.iter().map(|&i| &self.routes[i]).filter(|r| r.airline != who && r.same(a, b, cargo))
            .map(|r| self.pull(x, r.airline, a, b, r.trips.max(1.0), self.fare_now(x, r), if cargo { Service::Comfort } else { r.service })).sum();
        let service = if cargo { Service::Comfort } else { plan.service };
        let (draw, pool) = (self.appeal(x, who, a, b) * fare_pull(plan.fare) * service.draw(), self.market(a, b, cargo));
        let pax = |t: f64, s: f64| {
            let p = draw * t.sqrt();
            (pool * p / (p + rivals + OUTSIDE)).min(s)
        };
        let size = self.airlines[who].size;
        if trips > 0.0 { now = pax(trips, seats); }
        let via = if cargo { (0.0, 0.0, 0.0) } else { self.connections_in(x, who, a, b) };
        let bonus = self.bonus(who, a, b, cargo, mine.map_or(0.0, |r| r.carried));
        let (rate, handling) = if cargo { (freight_rate(km), 0.0) } else { (ref_fare(km), HANDLING) };
        KINDS.map(|k| {
            let s = k.spec();
            if k.cargo() != cargo { return Estimate { profit: f64::NEG_INFINITY, pax: 0.0, load: 0.0, linked: 0.0, office: 0.0, feeds: 0.0 }; }
            let more_trips = self.trips(who, k, km);
            let flown = more_trips * 2.0 * s.seats;
            let local = pax(trips + more_trips, seats + flown);
            let more = local - now;
            let extra = (via.0 - linked).max(0.0).min((seats + flown - local - linked).max(0.0));
            let via_pay = if via.0 > 0.0 { via.1 * extra / via.0 } else { 0.0 };
            let serving = if cargo { 0.0 } else { flown * service.cost() };
            let office = office(size + share(work + k.work(more_trips, km)) - share(work)) - office(size);
            Estimate {
                office, feeds: if via.0 > 0.0 { via.2 * extra / via.0 } else { 0.0 }, profit: more * (rate * plan.fare * k.premium() - handling) * bonus + via_pay - serving - self.plane_cost(who, k, km, 0, 0) - office,
                pax: local, load: ((local + linked + extra) / (seats + flown)).min(1.0), linked: linked + extra,
            }
        })
    }

    /// Add up an airline's network for head office, planes on order included.
    fn measure(&mut self, who: usize) {
        let mut work: BTreeMap<u32, (f64, f64)> = self.routes.iter().filter(|r| r.airline == who).map(|r| (r.id, (distance(r.a, r.b), 0.0))).collect();
        for p in self.planes.iter().filter(|p| p.airline == who) {
            if let Some((km, w)) = p.route.and_then(|id| work.get_mut(&id)) { *w += p.kind.work(self.trips(who, p.kind, *km), *km); }
        }
        self.airlines[who].size = work.values().map(|w| share(w.1)).sum();
    }

    fn economy(&mut self, dt: f64) {
        let day = self.day();
        let n = self.airlines.len();
        let mut income = vec![0.0; n];
        let m = self.routes.len();
        let (mut seats, mut dear) = (vec![0.0; m], vec![0.0; m]);
        let mut cost = vec![0.0; m];
        let (mut work, mut size) = (vec![0.0; m], vec![0.0; n]);
        let index: BTreeMap<u32, usize> = self.routes.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
        for r in &mut self.routes { r.trips = 0.0; }
        let look = self.lookup();
        // (plane, route, seats, trips) for everything in the air.
        let mut flying = vec![];
        for (k, p) in self.planes.iter().enumerate() {
            let idle = p.kind.spec().upkeep * IDLE;
            match p.route.and_then(|id| index.get(&id)) {
                Some(&i) if p.ready <= day => {
                    let r = &self.routes[i];
                    let km = distance(r.a, r.b);
                    if self.pool(r.a, r.b) == 0.0 { cost[i] += idle; continue; }
                    let trips = self.trips(p.airline, p.kind, km);
                    let s = trips * 2.0 * p.seats();
                    cost[i] += self.plane_cost(p.airline, p.kind, km, p.fuel, p.tanks) + if r.cargo { 0.0 } else { s * r.service.cost() };
                    work[i] += p.kind.work(trips, km);
                    self.routes[i].trips += trips;
                    seats[i] += s;
                    dear[i] += s * p.cabin.fare() * p.kind.premium();
                    flying.push((k, i, s, trips));
                }
                Some(&i) => cost[i] += idle,
                None => income[p.airline] -= idle,
            }
        }
        // Head office: each route pays for its share.
        for (i, r) in self.routes.iter().enumerate() { size[r.airline] += share(work[i]); }
        for (i, r) in self.routes.iter_mut().enumerate() {
            r.office = if work[i] > 0.0 { office(size[r.airline]) * share(work[i]) / size[r.airline] } else { 0.0 };
            cost[i] += r.office;
        }
        let mut pairs: BTreeMap<(usize, usize, bool), Vec<usize>> = BTreeMap::new();
        for (i, r) in self.routes.iter().enumerate() { pairs.entry((r.a, r.b, r.cargo)).or_default().push(i); }
        let mut profits = vec![0.0; m];
        for ((a, b, cargo), list) in pairs {
            let pool = self.market(a, b, cargo);
            let fares: Vec<f64> = list.iter().map(|&i| self.fare_now(&look, &self.routes[i])).collect();
            let pulls: Vec<f64> = list.iter().zip(&fares).map(|(&i, &f)| {
                let r = &self.routes[i];
                if r.trips > 0.0 { self.pull(&look, r.airline, a, b, r.trips, f, if cargo { Service::Comfort } else { r.service }) } else { 0.0 }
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
            let km = distance(a, b);
            let (rate, handling) = if cargo { (freight_rate(km), 0.0) } else { (ref_fare(km), HANDLING) };
            for (k, &i) in list.iter().enumerate() {
                let r = &self.routes[i];
                let bonus = self.bonus(r.airline, a, b, cargo, r.carried);
                let cabin = if seats[i] > 0.0 { dear[i] / seats[i] } else { 1.0 };
                // Connecting travellers take whatever seats are left.
                let linked = r.via.min(seats[i] - pax[k]).max(0.0);
                let via_pay = if r.via > 0.0 { r.via_pay * linked / r.via } else { 0.0 };
                let profit = (pax[k] * (rate * fares[k] * cabin - handling)) * bonus + via_pay - cost[i];
                profits[i] = profit;
                let r = &mut self.routes[i];
                r.pax = pax[k];
                r.linked = linked;
                r.seats = seats[i];
                r.load = if seats[i] > 0.0 { (pax[k] + linked) / seats[i] } else { 0.0 };
                r.profit += (profit - r.profit) * (dt * 0.2).min(1.0);
                r.carried += (pax[k] + linked) * dt;
                income[r.airline] += profit;
                if !cargo { self.airlines[r.airline].flown += (pax[k] + linked) * dt; }
            }
        }
        for (k, i, s, trips) in flying {
            self.planes[k].flights += trips * 2.0 * dt;
            self.planes[k].earned += profits[i] * s / seats[i] * dt;
        }
        for p in &self.pacts { income[p.a] -= p.pay; income[p.b] += p.pay; }
        for w in self.wars.iter().filter(|w| !w.hit.is_empty()) { income[w.a] -= DUMP * w.hit.iter().map(|&id| self.undercut(id)).sum::<f64>(); }
        let limits: Vec<f64> = (0..self.airlines.len()).map(|i| if self.airlines[i].debt > 0.0 { self.limit(i) } else { 1.0 }).collect();
        for (i, a) in self.airlines.iter_mut().enumerate() {
            let net = income[i] - a.debt * crate::bank::rate(a.debt, limits[i]) / 365.0;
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
        let look = self.lookup();
        for i in 0..self.routes.len() {
            let r = &self.routes[i];
            if r.auto && day >= r.opened + 5 && r.trips > 0.0 {
                let step = if r.load > 0.95 { 0.02 } else if r.load < 0.78 { -0.02 } else { 0.0 };
                self.routes[i].fare = (r.fare + step).clamp(0.75, 1.5);
                continue;
            }
            if !r.matching { continue; }
            let low = look.on_pair(r.a, r.b).iter().map(|&k| &self.routes[k]).filter(|s| s.rivals(r))
                .map(|s| self.fare_now(&look, s)).fold(f64::INFINITY, f64::min);
            if low.is_finite() { self.routes[i].fare = low.clamp(0.7, 1.6); }
        }

        self.wear_and_incidents();
        self.politics();

        for i in 0..self.airlines.len() {
            let (mut weight, mut care) = (0.0, 0.0);
            for r in self.routes.iter().filter(|r| r.airline == i && !r.cargo) { weight += r.seats; care += r.seats * r.service.rating(); }
            let cabins: Vec<f64> = self.planes.iter().filter(|p| p.airline == i && !p.kind.cargo() && p.route.is_some()).map(|p| p.cabin.rating()).collect();
            let care = if weight > 0.0 { care / weight } else { 0.0 } + cabins.iter().sum::<f64>() / cabins.len().max(1) as f64;
            let ids: Vec<f64> = self.planes.iter().filter(|p| p.airline == i).map(|p| p.cond).collect();
            let a = &mut self.airlines[i];
            let cond = if ids.is_empty() { 70.0 } else { ids.iter().sum::<f64>() / ids.len() as f64 };
            a.rep += ((20.0 + 0.45 * cond + 0.12 * a.trust + care).min(100.0) - a.rep) * 0.012;
            a.trust = (a.trust + 0.05).min(100.0);
            a.red_days = if a.cash < 0.0 { a.red_days + 1 } else { 0 };
            for r in &mut a.relation { *r *= 0.996; }
            if a.red_days >= crate::bank::NOTICE { self.bankrupt(i); }
        }

        self.bank();

        for w in self.wars.clone().iter().filter(|w| w.ends <= day) {
            let t = format!("{} and {} call off their fare war. Nobody won.", self.airlines[w.a].name, self.airlines[w.b].name);
            self.end_war(w.a, w.b);
            self.post("war", Some(w.a), t);
        }
        self.truces.retain(|t| t.ends > day);
        self.expire_deals();
        self.held.retain(|h| h.expires > day);
        self.expire_slots();
        self.close_auctions();
        self.grow();
        self.world_events();
        self.cards();
        for i in 0..self.airlines.len() { self.measure(i); }
        crate::ai::run(self);
        self.keep_score();

        if day >= GAME_DAYS {
            self.finished = true;
            let best = (0..self.airlines.len()).max_by(|&x, &y| self.value(x).total_cmp(&self.value(y))).unwrap();
            let t = format!("Three years are up. {} rules the skies at {}.", self.airlines[best].name, money(self.value(best)));
            self.post("world", Some(best), t);
        }
        self.press();
    }

    fn wear_and_incidents(&mut self) {
        let day = self.day();
        let mut lost = vec![];
        for i in 0..self.planes.len() {
            let target = self.airlines[self.planes[i].airline].upkeep.target();
            self.planes[i].cond += (target - self.planes[i].cond) * 0.006;
            if self.planes[i].route.is_none() || self.planes[i].ready > day { continue; }
            let risk = risk(self.planes[i].cond);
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
                if r.cargo { continue; }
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
                let limit = if c == home { HOME_SHARE } else { HEAT_SHARE };
                // Good service slowly wins a country over; neglect fades to neutral.
                let goal = if c == home { 30.0 } else { 0.0 } + if a.done.contains(&11) { 12.0 } else { 0.0 } + if share > 0.0 { (a.rep - 45.0) * 0.8 } else { 0.0 };
                a.opinion[c] += (goal - a.opinion[c]) * 0.008;
                let d = if routes[c] >= 5 && share > limit { (share - limit) * 3.0 * if a.done.contains(&10) { 0.5 } else { 1.0 } } else { -0.4 };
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

    /// Close a route. Planes go idle; a slot freed at a full airport is auctioned.
    pub fn drop_route(&mut self, id: u32) { self.drop_route_keeping(id, None); }
    /// The same, but the slot at `keep` isn't auctioned: it's going to someone.
    pub fn drop_route_keeping(&mut self, id: u32, keep: Option<usize>) {
        let Some(k) = self.routes.iter().position(|r| r.id == id) else { return };
        let full: Vec<usize> = [self.routes[k].a, self.routes[k].b].into_iter().filter(|&ap| keep != Some(ap) && self.hub(self.routes[k].airline, ap).is_none() && self.used_slots(ap) >= self.slots[ap]).collect();
        self.routes.remove(k);
        for p in &mut self.planes { if p.route == Some(id) { p.route = None; } }
        for ap in full { self.open_auction(ap); }
    }

    fn open_auction(&mut self, ap: usize) {
        if self.auctions.iter().any(|a| a.airport == ap) { return; }
        let ends = self.day() + BIDDING;
        self.auctions.push(Auction { airport: ap, bid: AIRPORTS[ap].size * 250e3, leader: None, ends });
        self.post("auction", None, format!("A slot opens at packed {}. Bidding closes in {BIDDING} days.", AIRPORTS[ap].code));
    }

    fn close_auctions(&mut self) {
        let day = self.day();
        for a in self.auctions.clone().into_iter().filter(|a| a.ends <= day) {
            if let Some(w) = a.leader {
                // The bid was paid when it was placed.
                self.held.push(Held { airport: a.airport, airline: w, expires: day + HOLD });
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
            let id = self.pick(DILEMMAS);
            let (title, text, options, hints) = dilemma(id, &pair, land, &foe);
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
    pub fn check_open(&self, who: usize, a: usize, b: usize, cargo: bool) -> Res<f64> {
        self.check_open_in(&self.lookup(), who, a, b, cargo)
    }
    pub fn check_open_in(&self, x: &Lookup, who: usize, a: usize, b: usize, cargo: bool) -> Res<f64> {
        let (a, b) = (a.min(b), a.max(b));
        if a == b { return Err("Pick two different airports".into()); }
        let pair = || x.on_pair(a, b).iter().map(|&i| &self.routes[i]);
        if pair().any(|r| r.airline == who && r.same(a, b, cargo)) { return Err("You already fly this".into()); }
        if self.hub(who, a).is_none() && self.hub(who, b).is_none() { return Err("Routes start from your hubs".into()); }
        if let Some(o) = self.barred(who, a, b) { return Err(format!("Your non-compete with {} covers this route. Break it first", self.airlines[o].name)); }
        let mut fee = 0.0;
        for ap in [a, b] {
            let c = AIRPORTS[ap].country;
            if self.airlines[who].opinion[c] <= BAN { return Err(format!("{} has banned you from new routes", COUNTRIES[c])); }
            if self.hub(who, ap).is_some() || self.held.iter().any(|h| h.airport == ap && h.airline == who) { continue; }
            if x.used[ap] >= self.slots[ap] { return Err(format!("{} has no free slots", AIRPORTS[ap].code)); }
            fee += self.slot_fee_at(who, ap, x.used[ap]);
        }
        Ok(fee)
    }

    fn own_route(&self, who: usize, id: u32) -> Res<usize> {
        self.routes.iter().position(|r| r.id == id && r.airline == who).ok_or("That isn't your route".into())
    }

    /// A parked plane of this kind that can cover `km`.
    fn parked(&self, who: usize, kind: Kind, km: f64) -> Option<usize> {
        self.planes.iter().position(|p| p.airline == who && p.kind == kind && p.route.is_none() && p.range() >= km)
    }
    /// Put a parked plane on a route, or buy one if none will do.
    fn station(&mut self, who: usize, route: u32, kind: Kind, km: f64) {
        if let Some(k) = self.parked(who, kind, km) { self.planes[k].route = Some(route); return; }
        self.airlines[who].cash -= kind.spec().price;
        let ready = self.day() + DELIVERY;
        self.deliver(who, kind, Some(route), 95.0, ready);
    }
    fn deliver(&mut self, who: usize, kind: Kind, route: Option<u32>, cond: f64, ready: u32) {
        let id = self.id();
        self.airlines[who].plane_no += 1;
        let no = self.airlines[who].plane_no;
        self.planes.push(Plane { id, airline: who, kind, cond, route, ready, no, fuel: 0, tanks: 0, cabin: Cabin::Balanced, flights: 0.0, earned: 0.0 });
    }
    pub fn plane_price(&self, who: usize, kind: Kind, km: f64) -> f64 { self.plane_price_in(&self.lookup(), who, kind, km) }
    pub fn plane_price_in(&self, x: &Lookup, who: usize, kind: Kind, km: f64) -> f64 {
        if self.parked_in(x, who, kind, km) { 0.0 } else { kind.spec().price }
    }
    fn parked_in(&self, x: &Lookup, who: usize, kind: Kind, km: f64) -> bool {
        x.idle.iter().any(|&k| { let p = &self.planes[k]; p.airline == who && p.kind == kind && p.range() >= km })
    }
    /// Can this kind of plane be put on a route this long? Parked ones count even if they're no longer sold to you.
    pub fn check_kind(&self, who: usize, kind: Kind, km: f64) -> Res { self.check_kind_in(&self.lookup(), who, kind, km) }
    pub fn check_kind_in(&self, x: &Lookup, who: usize, kind: Kind, km: f64) -> Res {
        if self.parked_in(x, who, kind, km) { return Ok(()); }
        if km > kind.spec().range { return Err(format!("The {} can't fly that far", kind.spec().name)); }
        self.unlocked(who, kind)
    }
    pub fn unlocked(&self, who: usize, kind: Kind) -> Res {
        let s = kind.spec();
        if s.stage > self.stage(who) { Err(format!("The {} unlocks at the {} stage", s.name, STAGES[s.stage])) } else { Ok(()) }
    }
    pub fn afford(&self, who: usize, cost: f64) -> Res {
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
    fn rival(&self, who: usize, other: usize) -> Res {
        if other == who || other >= self.airlines.len() { Err("No such rival".into()) } else { Ok(()) }
    }

    pub fn apply(&mut self, who: usize, cmd: Command) -> Res {
        if who >= self.airlines.len() { return Err("No such airline".into()); }
        if self.finished { return Err("The game is over".into()); }
        self.execute(who, &cmd)?;
        self.measure(who);
        self.log.push(Logged { step: self.steps, airline: who, cmd });
        Ok(())
    }

    fn execute(&mut self, who: usize, cmd: &Command) -> Res {
        let day = self.day();
        match *cmd {
            Command::OpenRoute { ref a, ref b, kind, borrow, fare, service } => {
                let find = |c: &str| airport(c).ok_or(format!("Unknown airport {c}"));
                let (a, b) = (find(a)?, find(b)?);
                let (a, b) = (a.min(b), a.max(b));
                let (km, cargo) = (distance(a, b), kind.cargo());
                let fee = self.check_open(who, a, b, cargo)?;
                self.check_kind(who, kind, km)?;
                self.fund(who, fee + self.plane_price(who, kind, km), borrow)?;
                self.airlines[who].cash -= fee;
                for ap in [a, b] {
                    if self.hub(who, ap).is_some() { continue; }
                    if let Some(k) = self.held.iter().position(|h| h.airport == ap && h.airline == who) { self.held.remove(k); }
                }
                let rivals: Vec<usize> = self.routes.iter().filter(|r| r.same(a, b, cargo)).map(|r| r.airline).collect();
                let id = self.id();
                self.routes.push(Route { id, airline: who, shared: 0.0, a, b, fare: fare.unwrap_or(1.0).clamp(0.5, 1.6), matching: false, opened: day, trips: 0.0, pax: 0.0, load: 0.0, profit: 0.0,
                    cargo, service, auto: false, carried: 0.0, medal: 0, seats: 0.0, via: 0.0, via_pay: 0.0, feeds: 0.0, linked: 0.0, office: 0.0 });
                self.station(who, id, kind, km);
                for c in [AIRPORTS[a].country, AIRPORTS[b].country] { if !self.airlines[who].visited.contains(&c) { self.airlines[who].visited.push(c); } }
                for &r in &rivals { self.relate(who, r, -12.0); }
                let mut t = format!("{} opens {}–{}{}", self.airlines[who].name, AIRPORTS[a].code, AIRPORTS[b].code, if cargo { " for freight" } else { "" });
                if let Some(&r) = rivals.first() { t += &format!(", straight into {}'s territory", self.airlines[r].name); }
                self.post("route", Some(who), t + ".");
            }
            Command::CloseRoute { route } => { self.own_route(who, route)?; self.drop_route(route); }
            Command::AddPlane { route, kind, borrow } => {
                let r = &self.routes[self.own_route(who, route)?];
                if kind.cargo() != r.cargo { return Err(if r.cargo { "This is a freight route" } else { "Freighters need a freight route" }.into()); }
                let km = distance(r.a, r.b);
                self.check_kind(who, kind, km)?;
                self.fund(who, self.plane_price(who, kind, km), borrow)?;
                self.station(who, route, kind, km);
            }
            Command::RemovePlane { route } => {
                self.own_route(who, route)?;
                if self.planes.iter().filter(|p| p.route == Some(route)).count() < 2 { return Err("Last plane: close the route instead".into()); }
                self.planes.iter_mut().rev().find(|p| p.route == Some(route)).unwrap().route = None;
            }
            Command::SellPlane { kind, plane } => {
                let k = self.planes.iter().position(|p| p.airline == who && p.route.is_none() && p.ready <= day && plane.map_or(p.kind == kind, |id| p.id == id))
                    .ok_or("No idle plane of that type")?;
                let p = self.planes.remove(k);
                self.airlines[who].cash += Self::resale(&p);
            }
            Command::BuyPlanes { kind, count, borrow } => {
                if !(1..=20).contains(&count) { return Err("Buy 1 to 20 planes at a time".into()); }
                self.unlocked(who, kind)?;
                let cost = kind.spec().price * count as f64;
                self.fund(who, cost, borrow)?;
                self.airlines[who].cash -= cost;
                for _ in 0..count { self.deliver(who, kind, None, 95.0, day + DELIVERY); }
            }
            Command::Assign { plane, route } => {
                let k = self.planes.iter().position(|p| p.id == plane && p.airline == who).ok_or("That isn't your plane")?;
                let p = &self.planes[k];
                if p.route == route { return Err("It's already there".into()); }
                if let Some(id) = route {
                    let r = &self.routes[self.own_route(who, id)?];
                    if p.kind.cargo() != r.cargo { return Err(if r.cargo { "This is a freight route" } else { "Freighters need a freight route" }.into()); }
                    if distance(r.a, r.b) > p.range() { return Err("It can't fly that far".into()); }
                }
                if let Some(old) = p.route && self.planes.iter().filter(|p| p.route == Some(old)).count() < 2 { return Err("It's the only plane on its route. Close the route instead".into()); }
                self.planes[k].route = route;
                if route.is_some() { self.planes[k].ready = self.planes[k].ready.max(day + 1); }
            }
            Command::Upgrade { ref planes, what } => self.upgrade_planes(who, planes, what)?,
            Command::SetService { route, service } => { let k = self.own_route(who, route)?; self.routes[k].service = service; }
            Command::SetAuto { route, on } => {
                if !self.has(who, 4) { return Err("Research Route strategy first".into()); }
                let k = self.own_route(who, route)?;
                self.routes[k].auto = on;
                if on { self.routes[k].matching = false; }
            }
            Command::OpenHub { ref airport } => self.open_hub(who, crate::world::airport(airport).ok_or("Unknown airport")?)?,
            Command::UpgradeHub { ref airport } => self.upgrade_hub(who, crate::world::airport(airport).ok_or("Unknown airport")?)?,
            Command::Research { topic } => self.research(who, topic)?,
            Command::Contract { id, accept } => self.answer_contract(who, id, accept)?,
            Command::SetFare { route, fare } => {
                let k = self.own_route(who, route)?;
                self.routes[k].fare = fare.clamp(0.5, 1.6);
                self.routes[k].matching = false;
                self.routes[k].auto = false;
            }
            Command::SetMatch { route, on } => { let k = self.own_route(who, route)?; self.routes[k].matching = on; if on { self.routes[k].auto = false; } }
            Command::SetUpkeep { level } => self.airlines[who].upkeep = level,
            Command::Borrow { amount } => {
                if amount <= 0.0 { return Err("Amount must be positive".into()); }
                if amount > self.credit(who) + 1.0 { return Err(if self.airlines[who].frozen > day { "Nobody lends to you so soon after a bankruptcy".into() } else { format!("The bank will lend you {} more", money(self.credit(who))) }); }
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
            Command::Propose { to, deal, pay } => {
                self.rival(who, to)?;
                self.check_deal(who, to, deal)?;
                if !pay.is_finite() { return Err("That's not an amount".into()); }
                if self.offers.iter().any(|o| o.from == who && o.to == to && o.deal == deal) { return Err("They're still thinking about it".into()); }
                let w = self.worth(&self.lookup(), who, to, deal);
                if w.gain.0 + w.gain.1 <= 0.0 { return Err(self.pointless(who, to, deal)); }
                let id = self.id();
                self.offers.push(Offer { id, from: who, to, deal, expires: day + 15, pay: pay.clamp(-MOST, MOST), stay: w.stay, counter: false });
            }
            Command::Counter { offer, pay, free } => {
                let k = self.offers.iter().position(|o| o.id == offer && o.to == who).ok_or("That offer is gone")?;
                let o = self.offers[k].clone();
                if o.counter { return Err("That's their last word. Take it or leave it".into()); }
                if !pay.is_finite() { return Err("That's not an amount".into()); }
                self.offers.remove(k);
                let id = self.id();
                let (theirs, mine) = o.stay;
                self.offers.push(Offer { id, from: who, to: o.from, deal: o.deal, expires: day + 15, pay: (-pay).clamp(-MOST, MOST), stay: (if free { Stay::default() } else { mine }, theirs), counter: true });
            }
            Command::Respond { offer, accept } => {
                let k = self.offers.iter().position(|o| o.id == offer && o.to == who).ok_or("That offer is gone")?;
                if accept { self.check_deal(who, self.offers[k].from, self.offers[k].deal)?; }
                let o = self.offers.remove(k);
                if accept { self.sign(o); } else {
                    let (f, t) = (self.airlines[o.from].name.clone(), self.airlines[who].name.clone());
                    self.relate(who, o.from, -4.0);
                    self.snub(o.from, who, o.deal);
                    self.post("deal", Some(who), format!("{t} turns down {f}'s {} offer.", o.deal.name()));
                }
            }
            Command::BreakDeal { with, deal } => {
                self.rival(who, with)?;
                if !self.has_pact(who, with, deal) { return Err("You have no such deal".into()); }
                self.betray(who, with, Some(deal));
            }
            Command::DeclareWar { on, ref demand } => {
                self.rival(who, on)?;
                if self.at_war(who, on) { return Err("You're already at war".into()); }
                if self.truce(who, on) { return Err("There's a truce in force".into()); }
                let hit = if demand.is_some() { self.reach(who, on) } else { vec![] };
                let over = self.shared_pairs(who, on).first().copied().or(self.routes.iter().find(|r| hit.first() == Some(&r.id)).map(|r| (r.a, r.b)));
                let Some((a, b)) = over else { return Err(if demand.is_some() { "You can't hurt them yet. Fly to both ends of one of their routes first" } else { "You need to share a route to fight over" }.into()) };
                let demand = match demand {
                    None => None,
                    Some(c) => {
                        let ap = crate::world::airport(c).ok_or("Unknown airport")?;
                        if self.hub(who, ap).is_some() { return Err("It's your hub: you don't need slots there".into()); }
                        if self.spare_slot(on, ap).is_none() { return Err("They have no slot there to give".into()); }
                        Some(ap)
                    }
                };
                if self.pacts.iter().any(|p| (p.a, p.b) == (who, on) || (p.a, p.b) == (on, who)) { self.betray(who, on, None); }
                self.wars.push(War { a: who, b: on, ends: day + WAR_DAYS, demand, hit });
                self.offers.retain(|o| !((o.from, o.to) == (who, on) || (o.from, o.to) == (on, who)));
                self.relate(who, on, -30.0);
                let t = format!("FARE WAR! {} goes after {} over {}–{}.", self.airlines[who].name, self.airlines[on].name, AIRPORTS[a].code, AIRPORTS[b].code);
                let t = match demand { Some(ap) => format!("{} It wants a slot at {}.", t, AIRPORTS[ap].code), None => t };
                self.post("war", Some(who), t);
            }
            Command::Concede { to } => {
                self.rival(who, to)?;
                if !self.at_war(who, to) { return Err("You're not at war".into()); }
                let shared = self.shared_pairs(who, to);
                let demand = self.wars.iter().find(|w| (w.a, w.b) == (to, who)).and_then(|w| w.demand);
                self.end_war(who, to);
                if let Some(ap) = demand && self.hub(to, ap).is_none() && self.hand_over(who, to, ap) {
                    self.relate(who, to, -10.0);
                    let t = format!("{} surrenders to {} and hands over a slot at {}.", self.airlines[who].name, self.airlines[to].name, AIRPORTS[ap].code);
                    self.post("war", Some(to), t);
                    return Ok(());
                }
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
                if self.hub(who, ap).is_some() { return Err("It's your hub: you don't need slots there".into()); }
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
            Command::AskSlot { from, ref airport, pay } => self.ask_slot(who, who, from, crate::world::airport(airport).ok_or("Unknown airport")?, pay)?,
            Command::SellSlot { to, ref airport, pay } => self.ask_slot(who, to, who, crate::world::airport(airport).ok_or("Unknown airport")?, pay)?,
            Command::PriceSlot { ask, pay } => self.price_slot(who, ask, pay)?,
            Command::AnswerSlot { ask, accept } => self.answer_slot(who, ask, accept)?,
            Command::Lobby { country } => {
                if country >= COUNTRIES.len() { return Err("Unknown country".into()); }
                let ready = self.airlines[who].lobby_ready[country];
                if ready > day { return Err(format!("They'll take your calls again in {} days", ready - day)); }
                self.afford(who, LOBBY.0)?;
                let a = &mut self.airlines[who];
                a.cash -= LOBBY.0;
                a.lobby_ready[country] = day + LOBBY.3;
                let charm = if a.done.contains(&9) { LOBBY.1 * 1.5 } else { LOBBY.1 };
                Self::bump(&mut a.opinion[country], charm, -100.0);
                Self::bump(&mut a.heat[country], -LOBBY.2, 0.0);
            }
            Command::Choose { option } => self.choose(who, option)?,
        }
        Ok(())
    }

    pub fn end_war(&mut self, x: usize, y: usize) {
        self.wars.retain(|w| !((w.a, w.b) == (x, y) || (w.a, w.b) == (y, x)));
        let ends = self.day() + TRUCE;
        self.truces.push(War { a: x, b: y, ends, demand: None, hit: vec![] });
    }

    /// Break one deal (or all of them) with another airline. Everyone notices.
    fn betray(&mut self, who: usize, with: usize, deal: Option<Deal>) {
        self.pacts.retain(|p| !(((p.a, p.b) == (who, with) || (p.a, p.b) == (with, who)) && deal.is_none_or(|d| d == p.deal)));
        Self::bump(&mut self.airlines[who].trust, -BETRAYAL, 0.0);
        self.relate(who, with, -40.0);
        let what = deal.map_or("every deal".into(), |d| format!("their {}", d.name()));
        let t = format!("{} tears up {what} with {}.", self.airlines[who].name, self.airlines[with].name);
        self.post("betrayal", Some(who), t);
    }

    /// The airline carrying the most passengers in a country.
    fn leader(&self, country: usize) -> Option<usize> {
        let mut pax = vec![0.0; self.airlines.len()];
        for r in self.routes.iter().filter(|r| !r.cargo).filter(|r| AIRPORTS[r.a].country == country || AIRPORTS[r.b].country == country) { pax[r.airline] += r.pax; }
        (0..pax.len()).filter(|&i| pax[i] > 0.0).max_by(|&x, &y| pax[x].total_cmp(&pax[y]))
    }

    // ---- view -------------------------------------------------------------

    /// Everything a client needs to draw the game from one airline's seat.
    pub fn view(&self, me: usize) -> Value {
        let day = self.day();
        let look = self.lookup();
        json!({
            "me": me, "day": day, "time": self.steps as f64 / STEPS_PER_DAY as f64, "days": GAME_DAYS, "finished": self.finished,
            "fuel": self.fuel, "growth": self.growth_view(me),
            "fleet": self.planes.iter().filter(|p| p.airline == me).map(|p| self.plane_view(p)).collect::<Vec<_>>(),
            "airports": (0..AIRPORTS.len()).map(|i| json!({
                "slots": self.slots[i], "used": look.used[i], "closed": self.closed[i].saturating_sub(day),
                "festive": self.festive[i].saturating_sub(day), "fee": if self.hub(me, i).is_some() { 0.0 } else { self.slot_fee_at(me, i, look.used[i]) },
                "held": self.held.iter().filter(|h| h.airport == i && h.airline == me).count(),
            })).collect::<Vec<_>>(),
            "countries": (0..COUNTRIES.len()).map(|i| json!({
                "opinion": self.airlines[me].opinion[i].round(), "heat": self.airlines[me].heat[i].round(),
                "lobby_in": self.airlines[me].lobby_ready[i].saturating_sub(day), "leader": self.leader(i),
            })).collect::<Vec<_>>(),
            "airlines": self.airlines.iter().enumerate().map(|(i, a)| json!({
                "name": a.name, "code": a.code(), "color": a.color, "home": a.home, "value": self.value(i), "trend": a.worth[a.worth.len().saturating_sub(31)..], "rep": a.rep, "trust": a.trust,
                "relation": a.relation[me], "stage": a.stage, "hubs": a.hubs.iter().map(|h| h.airport).collect::<Vec<_>>(), "routes": self.routes.iter().filter(|r| r.airline == i).count(), "planes": self.planes.iter().filter(|p| p.airline == i).count(), "war": self.at_war(me, i), "truce": self.truce(me, i),
                "codeshare": self.has_pact(me, i, Deal::Codeshare), "non_compete": self.has_pact(me, i, Deal::NonCompete),
                "deals": if i == me { vec![] } else { self.pacts.iter().filter(|p| (p.a, p.b) == (me, i) || (p.a, p.b) == (i, me)).map(|p| json!({
                    "deal": p.deal, "ends_in": p.ends.saturating_sub(day), "renew": self.renewable(p), "pay": if p.a == me { -p.pay } else { p.pay }, "you_stay": p.promise(me), "they_stay": p.promise(i),
                })).collect::<Vec<_>>() },
                "shared": if i == me { 0 } else { self.shared_pairs(me, i).len() },
                "pending": self.offers.iter().filter(|o| o.from == me && o.to == i).map(|o| o.deal).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "self": {
                "cash": self.airlines[me].cash, "debt": self.airlines[me].debt, "net": self.airlines[me].net, "credit": self.credit(me), "bank": self.bank_view(me),
                "upkeep": self.airlines[me].upkeep, "red_days": self.airlines[me].red_days,
                "cheap_fuel": self.airlines[me].cheap_fuel_until.saturating_sub(day), "card": self.airlines[me].card,
            },
            "routes": self.routes.iter().map(|r| {
                let planes: Vec<&Plane> = look.planes(r.id).iter().map(|&k| &self.planes[k]).collect();
                let mut v = json!({
                    "id": r.id, "airline": r.airline, "a": r.a, "b": r.b, "fare": self.fare_now(&look, r), "set_fare": r.fare, "price": if r.cargo { freight_rate(distance(r.a, r.b)) } else { ref_fare(distance(r.a, r.b)) } * self.fare_now(&look, r),
                    "cargo": r.cargo, "service": r.service, "linked": r.linked, "shared": r.shared, "carried": r.carried, "medal": if r.cargo { 0 } else { mastery(r.carried) }, "trips": r.trips,
                    "load": r.load, "pax": r.pax, "km": distance(r.a, r.b), "opened": r.opened,
                    "planes": planes.iter().map(|p| json!({"id": p.id, "kind": p.kind, "ready_in": p.ready.saturating_sub(day), "cond": p.cond})).collect::<Vec<_>>(),
                });
                // Rivals' books are private.
                if r.airline == me { v["profit"] = json!(r.profit); v["matching"] = json!(r.matching); v["advice"] = json!(self.advice(&look, r)); v["auto"] = json!(r.auto); if r.profit < 0.0 { v["why"] = self.insight(&look, r); } v["seats"] = json!(r.seats); v["office"] = json!(r.office); v["feeds"] = json!(if r.via > 0.0 { r.feeds * r.linked / r.via } else { 0.0 }); }
                v
            }).collect::<Vec<_>>(),
            "wars": self.wars.iter().map(|w| json!([w.a, w.b, w.ends - day, w.demand])).collect::<Vec<_>>(),
            "slot_asks": self.slot_asks_view(me),
            "offers": self.offers_view(me),
            "auctions": self.auctions.iter().map(|a| json!({"airport": a.airport, "bid": a.bid, "leader": a.leader, "ends_in": a.ends - day})).collect::<Vec<_>>(),
            "paper": self.papers.last().map(|p| json!({"no": p.no, "day": p.day, "head": p.stories.first().map(|s| &s.head)})),
            "news": self.news.iter().rev().filter(|n| n.only.is_none_or(|w| w == me)).take(40).collect::<Vec<_>>(),
        })
    }

    /// One plain sentence about how a route is doing and what to try. None if it's fine.
    pub fn advice(&self, look: &Lookup, r: &Route) -> Option<String> {
        let day = self.day();
        for ap in [r.a, r.b] {
            if self.closed[ap] > day { return Some(format!("Storms have closed {} for {} more days.", AIRPORTS[ap].code, self.closed[ap] - day)); }
        }
        let next = self.planes.iter().filter(|p| p.route == Some(r.id)).map(|p| p.ready.saturating_sub(day)).min().unwrap_or(0);
        if next > 0 { return Some(format!("No plane flying yet. The next one is ready in {next} days.")); }
        if r.trips == 0.0 || day < r.opened + 3 { return Some("Just getting started. Give it a few days.".into()); }
        let price = |fare: f64| if r.cargo { freight_rate(distance(r.a, r.b)) } else { ref_fare(distance(r.a, r.b)) } * fare;
        let foes: Vec<&Route> = look.on_pair(r.a, r.b).iter().map(|&k| &self.routes[k]).filter(|s| s.rivals(r)).collect();
        if let Some(f) = foes.iter().find(|f| self.at_war(f.airline, r.airline)) {
            return Some(format!("Your fare war with {} holds tickets down to ${:.0} here.", self.airlines[f.airline].name, price(self.fare_now(look, r))));
        }
        if r.load < 0.6 {
            let cheapest = foes.iter().min_by(|x, y| x.fare.total_cmp(&y.fare));
            return Some(match cheapest {
                Some(f) if f.fare < r.fare * 0.97 => format!("{} undercuts you: ${:.0} against your ${:.0}. Lower your fare or match theirs.", self.airlines[f.airline].name, price(f.fare), price(r.fare)),
                Some(f) => format!("{} is taking passengers here. Cut the fare, or find a codeshare partner.", self.airlines[f.airline].name),
                None if r.fare > 1.1 => "Too pricey: people are staying home. Try a lower fare.".into(),
                None if r.cargo => format!("Only about {:.0} tonnes a day go this way. Try a smaller freighter.", self.market(r.a, r.b, true)),
                None => format!("Only about {:.0} people a day make this trip, and you fly {:.0} seats. Try a smaller plane.", self.pool(r.a, r.b), r.pax / r.load.max(0.01)),
            });
        }
        if r.profit < 0.0 {
            return Some(if r.fare < 0.95 { format!("Busy, but ${:.0} each doesn't cover the costs. Raise the fare.", price(r.fare)) }
                else if self.fuel > 1.25 { "Fuel is expensive right now, and it's eating the profit.".into() }
                else { "The plane costs more to run than the tickets bring in. Try a higher fare or a different plane.".into() });
        }
        if r.load > 0.97 {
            let km = distance(r.a, r.b);
            let room = KINDS.iter().zip(self.estimates_in(look, r.airline, r.a, r.b, r.cargo, None)).any(|(&k, e)| e.profit > 0.0 && self.check_kind_in(look, r.airline, k, km).is_ok());
            return Some(if room { if r.cargo { "Every tonne of space is sold. Add a freighter or raise the rate." } else { "Every seat is sold. Add a plane or raise the fare." } } else { "Full, but there isn't enough demand for another plane. Raise the fare." }.into());
        }
        None
    }

    /// The best few investments within reach, for players who ask where to fly.
    pub fn ideas(&self, who: usize) -> Value {
        let look = self.lookup();
        let mut found: BTreeMap<(usize, usize, bool), (f64, Value)> = BTreeMap::new();
        for h in &self.airlines[who].hubs {
            for other in 0..AIRPORTS.len() {
                let (a, b) = (h.airport.min(other), h.airport.max(other));
                if a == b || demand(a, b) * ref_fare(distance(a, b)) < 14e3 { continue; }
                for cargo in [false, true] {
                    if found.contains_key(&(a, b, cargo)) || cargo && self.stage(who) < 3 { continue; }
                    let mine = self.routes.iter().find(|r| r.airline == who && r.same(a, b, cargo));
                    // Only grow a route that is already full with everything delivered.
                    if mine.is_some_and(|r| r.load < 0.85 || self.planes.iter().any(|p| p.route == Some(r.id) && p.ready > self.day())) { continue; }
                    let Ok(fee) = (if mine.is_some() { Ok(0.0) } else { self.check_open_in(&look, who, a, b, cargo) }) else { continue };
                    let km = distance(a, b);
                    for (k, e) in KINDS.into_iter().zip(self.estimates_in(&look, who, a, b, cargo, None)) {
                        if e.profit < 3e3 || self.check_kind_in(&look, who, k, km).is_err() { continue; }
                        let cost = fee + self.plane_price_in(&look, who, k, km);
                        let Some(loan) = self.loan_for(who, cost) else { continue };
                        let interest = self.loan_cost(who, loan);
                        if e.profit < interest + 3e3 { continue; }
                        let score = (e.profit - interest) / (cost + 8e6) * if loan > 0.0 { 0.8 } else { 1.0 };
                        if found.get(&(a, b, cargo)).is_none_or(|f| score > f.0) {
                            let rivals = self.routes.iter().filter(|r| r.airline != who && r.same(a, b, cargo)).count();
                            found.insert((a, b, cargo), (score, json!({"a": a, "b": b, "hub": h.airport, "cargo": cargo, "route": mine.map(|r| r.id), "kind": k, "name": k.spec().name,
                                "profit": e.profit, "linked": e.linked, "cost": cost, "loan": loan, "interest": interest, "rivals": rivals})));
                        }
                    }
                }
            }
        }
        let mut list: Vec<_> = found.into_values().collect();
        list.sort_by(|x, y| y.0.total_cmp(&x.0));
        json!(list.into_iter().take(6).map(|x| x.1).collect::<Vec<_>>())
    }

    /// What it would cost and earn to fly a pair, per plane type.
    pub fn quote(&self, who: usize, a: usize, b: usize, cargo: bool, plan: Option<Plan>) -> Value {
        let (a, b) = (a.min(b), a.max(b));
        let km = distance(a, b);
        let mine = self.routes.iter().any(|r| r.airline == who && r.same(a, b, cargo));
        let open = if mine { Ok(0.0) } else { self.check_open(who, a, b, cargo) };
        let fee = *open.as_ref().unwrap_or(&0.0);
        json!({
            "km": km, "demand": self.market(a, b, cargo), "fare": if cargo { freight_rate(km) } else { ref_fare(km) }, "cargo": cargo,
            "fee": open.as_ref().ok(), "error": open.as_ref().err(), "connecting": if cargo { 0.0 } else { self.connections(who, a, b).0 },
            "rivals": self.routes.iter().filter(|r| r.airline != who && r.same(a, b, cargo)).map(|r| r.airline).collect::<Vec<_>>(),
            "kinds": KINDS.into_iter().zip(self.estimates(who, a, b, cargo, plan)).filter(|(k, _)| k.cargo() == cargo).map(|(k, e)| {
                let price = self.plane_price(who, k, km);
                json!({
                    "kind": k, "name": k.spec().name, "seats": k.spec().seats, "price": price, "profit": e.profit, "pax": e.pax, "load": e.load, "linked": e.linked, "office": e.office, "feeds": e.feeds,
                    "short": (price + fee - self.airlines[who].cash).max(0.0), "loan": self.loan_for(who, price + fee),
                    "error": self.check_kind(who, k, km).err(), "hours": km / k.spec().speed + 0.5,
                })
            }).collect::<Vec<_>>(),
        })
    }
}
