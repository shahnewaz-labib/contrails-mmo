//! What the wiki shows: the numbers behind the rules, taken from the rules themselves, and a route calculator
//! that runs the real economy on an empty map. Nothing here knows about the game in progress.
use crate::bank;
use crate::deals;
use crate::growth::*;
use crate::sim::*;
use crate::slots;
use crate::world::*;
use serde_json::{Value, json};
use std::sync::LazyLock;

/// Day one, seen by someone who hasn't flown anywhere yet.
static FRESH: LazyLock<Game> = LazyLock::new(|| Game::new(1, 0));

pub fn rules() -> Value {
    let g = &*FRESH;
    let goals = |stage: usize| {
        let mut g = g.clone();
        g.airlines[0].stage = stage;
        g.goals(0).into_iter().map(|x| x.0).collect::<Vec<_>>()
    };
    let goals: Vec<_> = (0..STAGES.len()).map(goals).collect();
    let cards: Vec<_> = (0..DILEMMAS).map(|i| { let (title, text, options, hints) = dilemma(i, "DAC–DXB", "Nepal", "a rival"); json!({"title": title, "text": text, "options": options, "hints": hints}) }).collect();
    let service = |s: Service| json!({"name": s, "cost": s.cost(), "draw": s.draw(), "rating": s.rating()});
    let cabin = |c: Cabin| json!({"name": c, "seats": c.seats(), "fare": c.fare(), "rating": c.rating()});
    let upkeep = |u: Upkeep| json!({"name": u, "cost": u.cost(), "cond": u.target(), "risk": 1.0 - (1.0 - risk(u.target())).powi(365)});
    let me = &g.airlines[0];
    json!({
        "days": GAME_DAYS, "seats": SEATS, "cast": CAST, "cash": START_CASH, "rep": me.rep, "trust": me.trust, "home_opinion": me.opinion[AIRPORTS[me.home].country],
        "worth_days": WORTH_DAYS, "growth": GROWTH, "handling": HANDLING, "idle": IDLE, "delivery": DELIVERY, "outside": OUTSIDE,
        "fares": ([0.5, 0.65, 0.8, 0.9, 1.0, 1.1, 1.2, 1.4, 1.6].map(|f| json!([f, fare_pull(f)]))),
        "tickets": ([300.0, 1000.0, 3000.0, 6000.0, 10000.0, 14000.0].map(|km| json!([km, ref_fare(km), freight_rate(km)]))),
        "office": ([1.0, 5.0, 10.0, 20.0, 30.0, 40.0, 60.0].map(|n| json!([n, office(n), office(n + 1.0) - office(n)]))),
        "services": ([Service::Basic, Service::Comfort, Service::Premium].map(service)),
        "cabins": ([Cabin::Balanced, Cabin::Dense, Cabin::Premium].map(cabin)),
        "upkeeps": ([Upkeep::Lean, Upkeep::Standard, Upkeep::Premium].map(upkeep)),
        "goals": goals, "hub_costs": HUB_COST,
        "bank": {"base": bank::BASE, "share": bank::SHARE, "due": bank::DUE, "alarm": bank::ALARM, "calm": bank::CALM, "notice": bank::NOTICE, "haste": bank::HASTE, "frozen": bank::FROZEN,
            "rates": ([0.0, 0.25, 0.5, 0.75, 1.0].map(|u| json!([u, bank::rate(u, 1.0)])))},
        "war": {"fare": WAR_FARE, "days": WAR_DAYS, "truce": TRUCE},
        "slot": {"answer": slots::ANSWER, "sulk": slots::SULK, "dump": slots::DUMP, "hold": HOLD, "bidding": BIDDING},
        "deal": {"partners": deals::PARTNERS, "term": deals::TERM, "renew": deals::RENEW, "most": deals::MOST, "betrayal": BETRAYAL},
        "politics": {"ban": BAN, "share": HEAT_SHARE, "home": HOME_SHARE, "lobby": LOBBY},
        "cards": cards,
        // Room at each airport when a game starts, and what an empty one charges a newcomer.
        "airports": AIRPORTS.iter().map(|a| json!([scarce(a.slots), a.size * 150e3])).collect::<Vec<_>>(),
        "planes": KINDS.map(|k| json!([95.0, 72.0, 20.0].map(|cond| { let mut p = g.planes[0].clone(); (p.kind, p.cond) = (k, cond); Game::resale(&p) }).to_vec())),
    })
}

/// The busiest places to fly from an airport.
pub fn busiest(a: usize) -> Value {
    let mut list: Vec<usize> = (0..AIRPORTS.len()).filter(|&b| b != a).collect();
    list.sort_by(|&x, &y| demand(a, y).total_cmp(&demand(a, x)));
    json!(list.into_iter().take(12).map(|b| json!({"to": b, "km": distance(a, b), "people": demand(a, b), "fare": ref_fare(distance(a, b))})).collect::<Vec<_>>())
}

/// What the first plane of each kind would do between two airports with nobody else about.
/// `size` is how many full routes the airline runs already, which sets its head office bill.
pub fn calculate(a: usize, b: usize, size: f64, fare: f64, service: Service) -> Value {
    let mut g = FRESH.clone();
    g.airlines[0].size = size;
    let (km, plan) = (distance(a, b), Plan { fare, service });
    let (look, people) = (g.lookup(), |cargo| g.market(a, b, cargo));
    let (seats, freight) = (g.estimates_in(&look, 0, a, b, false, Some(plan)), g.estimates_in(&look, 0, a, b, true, None));
    json!({"km": km, "people": people(false), "tonnes": people(true), "fare": ref_fare(km) * fare, "rate": freight_rate(km),
        "kinds": KINDS.iter().enumerate().map(|(i, k)| {
            let (s, e) = (k.spec(), if k.cargo() { freight[i] } else { seats[i] });
            if km > s.range { return Value::Null; }
            json!({"trips": k.trips(km), "seats": k.trips(km) * 2.0 * s.seats, "pax": e.pax, "load": e.load, "profit": e.profit, "cost": g.plane_cost(0, *k, km, 0, 0), "office": e.office})
        }).collect::<Vec<_>>()})
}
