//! How an airline grows up: career stages, hubs, research, aircraft upgrades,
//! cargo contracts and monthly challenges.
use crate::sim::*;
use crate::world::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const STAGES: [&str; 6] = ["Startup", "Regional", "International", "Major", "Global", "World-Class"];
/// Hubs allowed at each stage.
pub const HUBS: [usize; 6] = [1, 1, 1, 2, 3, 5];
/// Price of the second, third, fourth and fifth hub.
pub const HUB_COST: [f64; 4] = [40e6, 90e6, 180e6, 300e6];
/// (name, extra income on routes touching the hub, price)
pub const HUB_LEVELS: [(&str, f64, f64); 3] = [("Hub", 0.0, 0.0), ("International hub", 0.04, 30e6), ("World-class hub", 0.10, 120e6)];
pub const MASTERY: [(&str, f64); 4] = [("Bronze", 5e3), ("Silver", 25e3), ("Gold", 100e3), ("Platinum", 250e3)];
pub const MONTH: u32 = 30;

pub struct Topic { pub branch: &'static str, pub name: &'static str, pub text: &'static str, pub cost: f64, pub days: u32 }
const fn topic(branch: &'static str, name: &'static str, text: &'static str, cost: f64, days: u32) -> Topic { Topic { branch, name, text, cost, days } }
/// Four branches of three, each unlocked by the one before.
pub const TOPICS: [Topic; 12] = [
    topic("Flight operations", "Faster turnarounds", "Every plane flies 5% more trips", 5e6, 15),
    topic("Flight operations", "Fleet specialisation", "Fuel bills drop 6%", 20e6, 40),
    topic("Flight operations", "Operations mastery", "Crew and upkeep cost 8% less", 80e6, 80),
    topic("Route intelligence", "Route discovery", "Slots cost 30% less", 4e6, 12),
    topic("Route intelligence", "Route strategy", "Routes can set their own fares", 15e6, 30),
    topic("Route intelligence", "Network architect", "50% more connecting travellers", 70e6, 75),
    topic("Cargo", "Priority cargo", "Freight pays 10% more", 10e6, 20),
    topic("Cargo", "Smart logistics", "Run three contracts at once", 30e6, 45),
    topic("Cargo", "Global freight", "Freighters cost 12% less to run", 75e6, 80),
    topic("Government affairs", "Embassy row", "Lobbying works 50% better", 4e6, 15),
    topic("Government affairs", "Legal team", "Monopoly heat builds half as fast", 18e6, 35),
    topic("Government affairs", "Flag carrier", "Every country warms to you", 60e6, 70),
];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Service { Basic, #[default] Comfort, Premium }
impl Service {
    /// Dollars per seat flown.
    pub fn cost(self) -> f64 { match self { Service::Basic => 3.0, Service::Comfort => 9.0, Service::Premium => 20.0 } }
    pub fn draw(self) -> f64 { match self { Service::Basic => 0.88, Service::Comfort => 1.0, Service::Premium => 1.18 } }
    pub fn rating(self) -> f64 { match self { Service::Basic => -9.0, Service::Comfort => 0.0, Service::Premium => 13.0 } }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Cabin { #[default] Balanced, Dense, Premium }
impl Cabin {
    pub fn seats(self) -> f64 { match self { Cabin::Balanced => 1.0, Cabin::Dense => 1.15, Cabin::Premium => 0.82 } }
    pub fn fare(self) -> f64 { match self { Cabin::Balanced => 1.0, Cabin::Dense => 0.95, Cabin::Premium => 1.16 } }
    pub fn rating(self) -> f64 { match self { Cabin::Balanced => 0.0, Cabin::Dense => -4.0, Cabin::Premium => 5.0 } }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Upgrade { Fuel, Range, Balanced, Dense, Premium }

#[derive(Serialize, Deserialize, Clone)]
pub struct Hub { pub airport: usize, pub level: usize }

/// A freight job. `ends` is empty until someone accepts it.
#[derive(Serialize, Deserialize, Clone)]
pub struct Contract {
    pub id: u32, pub goods: String, pub a: usize, pub b: usize,
    pub tonnes: f64, pub done: f64, pub reward: f64, pub days: u32,
    pub expires: u32, pub ends: Option<u32>,
}

/// This month's challenges and where the airline stood when it began.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Month { pub start: u32, pub ids: Vec<usize>, pub done: Vec<bool>, pub flown: f64, pub target: f64, pub visited: usize }

pub fn mastery(carried: f64) -> usize { MASTERY.iter().filter(|m| carried >= m.1).count() }
fn count(v: f64) -> String {
    if v >= 1e6 { format!("{:.1}M", v / 1e6) } else if v >= 1e4 { format!("{:.0}K", v / 1e3) } else { format!("{v:.0}") }
}

impl Game {
    pub fn has(&self, who: usize, topic: usize) -> bool { self.airlines[who].done.contains(&topic) }
    pub fn hub(&self, who: usize, ap: usize) -> Option<&Hub> { self.airlines[who].hubs.iter().find(|h| h.airport == ap) }
    pub fn stage(&self, who: usize) -> usize { self.airlines[who].stage }

    /// Multiplier on a route's income from hubs, mastery and research.
    pub fn bonus(&self, who: usize, a: usize, b: usize, cargo: bool, carried: f64) -> f64 {
        let hubs: f64 = self.airlines[who].hubs.iter().filter(|h| h.airport == a || h.airport == b).map(|h| HUB_LEVELS[h.level].1).sum();
        1.0 + hubs + if cargo { if self.has(who, 6) { 0.10 } else { 0.0 } } else { 0.02 * mastery(carried) as f64 }
    }

    // ---- career -------------------------------------------------------------

    /// What it takes to leave the current stage: (goal, have, need, kind of number).
    pub fn goals(&self, who: usize) -> Vec<(String, f64, f64)> {
        let a = &self.airlines[who];
        let mine: Vec<&Route> = self.routes.iter().filter(|r| r.airline == who).collect();
        let n = mine.len() as f64;
        let routes = |need: f64| (format!("Fly {need:.0} routes"), n, need);
        let flown = |need: f64| (format!("Carry {} passengers", count(need)), a.flown, need);
        let net = |need: f64| (format!("Earn {} a day", money(need)), a.net.max(0.0), need);
        let hubs = |need: usize| (format!("Open {} hub", ["", "a first", "a second", "a third"][need]), a.hubs.len() as f64, need as f64);
        let stars = |need: f64| (format!("Reach a {need:.1}★ rating"), a.rep / 20.0, need);
        match a.stage {
            0 => vec![routes(2.0), flown(15e3)],
            1 => vec![routes(5.0), flown(80e3), stars(2.8)],
            2 => vec![routes(9.0), net(300e3), ("Fly a route over 3,000 km".into(), mine.iter().map(|r| distance(r.a, r.b)).fold(0.0, f64::max), 3000.0)],
            3 => vec![hubs(2), routes(16.0), net(800e3)],
            4 => vec![hubs(3), flown(4e6), stars(3.3)],
            _ => vec![],
        }
    }

    fn career(&mut self, who: usize) {
        let goals = self.goals(who);
        if goals.is_empty() || goals.iter().any(|g| g.1 < g.2) { return; }
        let a = &mut self.airlines[who];
        a.stage += 1;
        let (name, stage) = (a.name.clone(), STAGES[a.stage]);
        Self::bump(&mut a.rep, 2.0, 0.0);
        let class = if a.stage == 5 { "a World-Class airline. There is nowhere higher to go".into() } else { format!("{} {stage} airline", if stage.starts_with('I') { "an" } else { "a" }) };
        self.post("career", Some(who), format!("{name} is now {class}."));
    }

    // ---- hubs ---------------------------------------------------------------

    pub fn hub_cost(&self, who: usize) -> Option<f64> { HUB_COST.get(self.airlines[who].hubs.len() - 1).copied() }

    pub fn check_hub(&self, who: usize, ap: usize) -> Result<f64, String> {
        let a = &self.airlines[who];
        if self.hub(who, ap).is_some() { return Err("That's already your hub".into()); }
        if let Some(o) = self.barred_hub(who, ap) { return Err(format!("Your non-compete with {} rules out a hub here. Break it first", self.airlines[o].name)); }
        if a.hubs.len() >= HUBS[a.stage] {
            return Err(match HUBS.iter().position(|&n| n > a.hubs.len()) {
                Some(s) => format!("Your next hub opens when you become a {} airline", STAGES[s]),
                None => "You have every hub you're allowed".into(),
            });
        }
        if !self.routes.iter().any(|r| r.airline == who && (r.a == ap || r.b == ap)) { return Err("Fly there first".into()); }
        let c = AIRPORTS[ap].country;
        if a.opinion[c] < 0.0 { return Err(format!("{} doesn't like you enough. Lobby them first", COUNTRIES[c])); }
        self.hub_cost(who).ok_or("You have every hub you're allowed".into())
    }

    pub fn open_hub(&mut self, who: usize, ap: usize) -> Result<(), String> {
        let cost = self.check_hub(who, ap)?;
        self.afford(who, cost)?;
        self.airlines[who].cash -= cost;
        self.airlines[who].hubs.push(Hub { airport: ap, level: 0 });
        self.held.retain(|h| !(h.airport == ap && h.airline == who));
        let t = format!("{} opens a hub at {}.", self.airlines[who].name, AIRPORTS[ap].code);
        self.post("hub", Some(who), t);
        Ok(())
    }

    pub fn upgrade_hub(&mut self, who: usize, ap: usize) -> Result<(), String> {
        let k = self.airlines[who].hubs.iter().position(|h| h.airport == ap).ok_or("That isn't your hub")?;
        let next = self.airlines[who].hubs[k].level + 1;
        let &(name, _, cost) = HUB_LEVELS.get(next).ok_or("This hub can't get any better")?;
        self.afford(who, cost)?;
        self.airlines[who].cash -= cost;
        self.airlines[who].hubs[k].level = next;
        let t = format!("{} turns {} into {} {}.", self.airlines[who].name, AIRPORTS[ap].code, if next == 1 { "an" } else { "a" }, name.to_string().replace("International", "international").replace("World", "world"));
        self.post("hub", Some(who), t);
        Ok(())
    }

    // ---- research -----------------------------------------------------------

    pub fn check_research(&self, who: usize, t: usize) -> Result<f64, String> {
        let a = &self.airlines[who];
        let topic = TOPICS.get(t).ok_or("Unknown research")?;
        if a.done.contains(&t) { return Err("Already researched".into()); }
        if a.lab.is_some() { return Err("Your lab is busy".into()); }
        if t % 3 > 0 && !a.done.contains(&(t - 1)) { return Err(format!("Research {} first", TOPICS[t - 1].name)); }
        Ok(topic.cost)
    }
    pub fn research(&mut self, who: usize, t: usize) -> Result<(), String> {
        let cost = self.check_research(who, t)?;
        self.afford(who, cost)?;
        let until = self.day() + TOPICS[t].days;
        self.airlines[who].cash -= cost;
        self.airlines[who].lab = Some((t, until));
        Ok(())
    }

    // ---- aircraft upgrades --------------------------------------------------

    /// Price of an upgrade for one plane, or why it can't be fitted.
    pub fn upgrade_cost(p: &Plane, what: Upgrade) -> Result<f64, &'static str> {
        let price = p.kind.spec().price;
        let cabin = |c: Cabin| if p.kind.cargo() { Err("Freighters have no cabin") } else if p.cabin == c { Err("Already fitted") } else { Ok(price * 0.03) };
        match what {
            Upgrade::Fuel => if p.fuel >= 3 { Err("Fully upgraded") } else { Ok(price * 0.05) },
            Upgrade::Range => if p.tanks >= 2 { Err("Fully upgraded") } else { Ok(price * 0.04) },
            Upgrade::Balanced => cabin(Cabin::Balanced),
            Upgrade::Dense => cabin(Cabin::Dense),
            Upgrade::Premium => cabin(Cabin::Premium),
        }
    }
    /// Fit the upgrade to every listed plane that can take it.
    pub fn upgrade_planes(&mut self, who: usize, ids: &[u32], what: Upgrade) -> Result<(), String> {
        let list: Vec<usize> = (0..self.planes.len()).filter(|&i| self.planes[i].airline == who && ids.contains(&self.planes[i].id)).collect();
        if list.is_empty() { return Err("Those aren't your planes".into()); }
        let costs: Vec<(usize, f64)> = list.iter().filter_map(|&i| Self::upgrade_cost(&self.planes[i], what).ok().map(|c| (i, c))).collect();
        if costs.is_empty() { return Err(Self::upgrade_cost(&self.planes[list[0]], what).unwrap_err().into()); }
        let total = costs.iter().map(|c| c.1).sum();
        self.afford(who, total)?;
        self.airlines[who].cash -= total;
        for (i, _) in costs {
            let p = &mut self.planes[i];
            match what {
                Upgrade::Fuel => p.fuel += 1,
                Upgrade::Range => p.tanks += 1,
                Upgrade::Balanced => p.cabin = Cabin::Balanced,
                Upgrade::Dense => p.cabin = Cabin::Dense,
                Upgrade::Premium => p.cabin = Cabin::Premium,
            }
        }
        Ok(())
    }

    // ---- connecting travellers ------------------------------------------------

    /// People a day who would fly x to y through hub `h`.
    pub fn wanting(&self, who: usize, x: usize, y: usize, h: usize) -> f64 {
        let d = distance(x, y);
        if x == y || d < 450.0 || distance(x, h) + distance(h, y) > 1.5 * d { return 0.0; }
        self.pool(x, y) * 0.05 * (0.4 + self.airlines[who].rep / 100.0) * if self.has(who, 5) { 1.5 } else { 1.0 }
    }
    pub fn through_fare(x: usize, y: usize) -> f64 { ref_fare(distance(x, y)) * 0.9 - 2.0 * HANDLING }

    /// Share out connecting travellers over the empty seats, once a day.
    pub fn connect(&mut self) {
        for r in &mut self.routes { (r.via, r.via_pay, r.feeds) = (0.0, 0.0, 0.0); }
        for who in 0..self.airlines.len() {
            // Nobody changes planes for a trip the airline flies direct.
            let mut direct = vec![false; AIRPORTS.len() * AIRPORTS.len()];
            for r in self.routes.iter().filter(|r| r.airline == who && !r.cargo) { direct[r.a * AIRPORTS.len() + r.b] = true; }
            for h in self.airlines[who].hubs.clone() {
                let h = h.airport;
                let spokes: Vec<(usize, usize)> = self.routes.iter().enumerate()
                    .filter(|(_, r)| r.airline == who && !r.cargo && r.trips > 0.0 && (r.a == h || r.b == h))
                    .map(|(i, r)| (i, r.a + r.b - h)).collect();
                for (n, &(i, x)) in spokes.iter().enumerate() {
                    for &(j, y) in &spokes[n + 1..] {
                        let spare = |r: &Route| r.seats - r.pax - r.via;
                        let room = spare(&self.routes[i]).min(spare(&self.routes[j]));
                        if room <= 0.0 { continue; }
                        let people = self.wanting(who, x, y, h).min(room);
                        if people <= 0.0 || direct[x.min(y) * AIRPORTS.len() + x.max(y)] { continue; }
                        let (p, q) = (distance(x, h), distance(h, y));
                        let pay = people * Self::through_fare(x, y);
                        for (k, share) in [(i, p / (p + q)), (j, q / (p + q))] {
                            self.routes[k].via += people;
                            self.routes[k].via_pay += pay * share;
                            self.routes[k].feeds += pay * (1.0 - share);
                        }
                    }
                }
            }
        }
    }

    /// Connecting travellers and income a day that flying a to b could add to the whole network,
    /// and how much of that income the other routes would book.
    pub fn connections(&self, who: usize, a: usize, b: usize) -> (f64, f64, f64) { self.connections_in(&self.lookup(), who, a, b) }
    pub fn connections_in(&self, look: &Lookup, who: usize, a: usize, b: usize) -> (f64, f64, f64) {
        let (mut people, mut pay, mut feeds) = (0.0, 0.0, 0.0);
        for (h, x) in [(a, b), (b, a)] {
            if self.hub(who, h).is_none() { continue; }
            for r in look.routes_of(who).iter().map(|&i| &self.routes[i]).filter(|r| r.airline == who && !r.cargo && (r.a == h || r.b == h) && (r.a, r.b) != (a.min(b), a.max(b))) {
                let y = r.a + r.b - h;
                let n = self.wanting(who, x, y, h).min((r.seats - r.pax - r.via).max(0.0));
                people += n;
                pay += n * Self::through_fare(x, y);
                feeds += n * Self::through_fare(x, y) * distance(h, y) / (distance(x, h) + distance(h, y));
            }
        }
        // And people changing to or from a codeshare partner.
        let flies = |x: usize, p: usize, q: usize| look.on_pair(p, q).iter().any(|&i| self.routes[i].airline == x && !self.routes[i].cargo);
        for p in self.pacts.iter().filter(|p| p.deal == Deal::Codeshare && (p.a == who || p.b == who)) {
            let o = p.other(who);
            for (h, x) in [(a, b), (b, a)] {
                if self.hub(who, h).is_none() && self.hub(o, h).is_none() || flies(o, h, x) { continue; }
                for r in look.routes_of(o).iter().map(|&i| &self.routes[i]).filter(|r| !r.cargo && (r.a == h || r.b == h)) {
                    let y = r.a + r.b - h;
                    let n = 0.5 * (self.wanting(who, x, y, h) + self.wanting(o, x, y, h));
                    if n <= 0.0 || flies(who, x, y) || flies(o, x, y) || flies(who, h, y) { continue; }
                    let n = n.min((r.seats - r.pax - r.via).max(0.0));
                    people += n;
                    pay += n * Self::through_fare(x, y).max(0.0) * distance(x, h) / (distance(x, h) + distance(h, y));
                }
            }
        }
        (people, pay, feeds)
    }

    // ---- the daily round ------------------------------------------------------

    pub fn grow(&mut self) {
        self.connect();
        self.share_travellers();
        for who in 0..self.airlines.len() {
            self.career(who);
            if let Some((t, until)) = self.airlines[who].lab && until <= self.day() {
                self.airlines[who].lab = None;
                self.airlines[who].done.push(t);
                self.tell(who, "research", format!("Research finished: {}. {}.", TOPICS[t].name, TOPICS[t].text));
            }
            self.contracts(who);
            self.challenges(who);
        }
        // Celebrate a route's passenger milestones with its owner.
        for i in 0..self.routes.len() {
            let r = &self.routes[i];
            let level = mastery(r.carried);
            if r.cargo || level <= r.medal { continue; }
            let (who, t) = (r.airline, format!("{}–{} reached {} mastery: +{}% income.", AIRPORTS[r.a].code, AIRPORTS[r.b].code, MASTERY[level - 1].0, level * 2));
            self.routes[i].medal = level;
            self.tell(who, "star", t);
        }
    }

    pub fn contract_limit(&self, who: usize) -> usize { if self.has(who, 7) { 3 } else { 2 } }

    fn contracts(&mut self, who: usize) {
        let day = self.day();
        for k in (0..self.airlines[who].contracts.len()).rev() {
            let c = self.airlines[who].contracts[k].clone();
            let Some(ends) = c.ends else {
                if c.expires <= day { self.airlines[who].contracts.remove(k); }
                continue;
            };
            let moved = self.routes.iter().find(|r| r.airline == who && r.cargo && r.a == c.a && r.b == c.b).map_or(0.0, |r| r.pax);
            self.airlines[who].contracts[k].done += moved;
            let pair = format!("{} {}–{}", c.goods, AIRPORTS[c.a].code, AIRPORTS[c.b].code);
            if c.done + moved >= c.tonnes {
                self.airlines[who].cash += c.reward;
                self.airlines[who].contracts.remove(k);
                self.tell(who, "cargo", format!("Contract delivered: {pair}. {} bonus paid.", money(c.reward)));
            } else if ends <= day {
                self.airlines[who].contracts.remove(k);
                self.tell(who, "cargo", format!("Contract missed: {pair}. No bonus this time."));
            }
        }
        if self.airlines[who].next_contract > day { return; }
        let routes: Vec<Route> = self.routes.iter().filter(|r| r.airline == who && r.cargo && r.pax > 1.0 && !self.airlines[who].contracts.iter().any(|c| c.a == r.a && c.b == r.b)).cloned().collect();
        if routes.is_empty() { return; }
        self.airlines[who].next_contract = day + 10 + self.pick(8) as u32;
        let r = routes[self.pick(routes.len())].clone();
        let goods = ["Garments", "Machinery", "Car parts", "Fresh fish", "Medicines", "Phones", "Cut flowers", "Race cars"][self.pick(8)];
        let days = 14 + self.pick(12) as u32;
        // Sometimes the job needs more lift than you have.
        let tonnes = (r.pax * days as f64 * (0.7 + 0.7 * self.rand()) / 10.0).ceil() * 10.0;
        let reward = (tonnes * freight_rate(distance(r.a, r.b)) * 0.35 / 1e4).ceil() * 1e4;
        let id = self.id();
        self.airlines[who].contracts.push(Contract { id, goods: goods.into(), a: r.a, b: r.b, tonnes, done: 0.0, reward, days, expires: day + 20, ends: None });
    }

    pub fn answer_contract(&mut self, who: usize, id: u32, accept: bool) -> Result<(), String> {
        let (day, limit) = (self.day(), self.contract_limit(who));
        let list = &mut self.airlines[who].contracts;
        let k = list.iter().position(|c| c.id == id).ok_or("That contract is gone")?;
        if !accept { list.remove(k); return Ok(()); }
        if list[k].ends.is_some() { return Err("Already under way".into()); }
        if list.iter().filter(|c| c.ends.is_some()).count() >= limit { return Err(format!("You can run {limit} contracts at once")); }
        list[k].ends = Some(day + list[k].days);
        Ok(())
    }

    /// (title, what to do, have, need) for one challenge.
    fn challenge(&self, who: usize, id: usize) -> (&'static str, String, f64, f64) {
        let (a, day) = (&self.airlines[who], self.day());
        let mine: Vec<&Route> = self.routes.iter().filter(|r| r.airline == who && !r.cargo && day >= r.opened + 8).collect();
        let n = mine.len() as f64;
        let best = |list: &mut dyn Iterator<Item = &&Route>| list.map(|r| r.load).fold(0.0, f64::max) * 100.0;
        match id {
            0 => ("New market", "Open a route this month and get it 85% full".into(), best(&mut mine.iter().filter(|r| r.opened >= a.month.start)), 85.0),
            1 => ("Full house", "Average 85% full across at least 3 routes".into(), if n < 3.0 { 0.0 } else { mine.iter().map(|r| r.load).sum::<f64>() / n * 100.0 }, 85.0),
            2 => ("People mover", format!("Carry {} passengers this month", count(a.month.target)), a.flown - a.month.flown, a.month.target),
            3 => ("Five-star route", "Fill a Premium service route to 90% and still turn a profit".into(), best(&mut mine.iter().filter(|r| r.service == Service::Premium && r.profit > 0.0)), 90.0),
            4 => ("Explorer", "Fly to a country you've never served".into(), (a.visited.len() - a.month.visited.min(a.visited.len())) as f64, 1.0),
            _ => ("Clean sheet", "Have at least 3 routes, all of them making money".into(), if n < 3.0 { n } else { mine.iter().filter(|r| r.profit > 0.0).count() as f64 }, n.max(3.0)),
        }
    }

    fn challenges(&mut self, who: usize) {
        let day = self.day();
        let m = &self.airlines[who].month;
        if m.ids.is_empty() || day >= m.start + MONTH {
            let n = (self.seed % 6) as usize + (day / MONTH) as usize;
            let a = &mut self.airlines[who];
            let last = a.flown - a.month.flown;
            a.month = Month {
                start: day - day % MONTH, ids: [0, 2, 3].map(|k| (n + k) % 6).into(), done: vec![false; 3], flown: a.flown,
                target: ((last * 1.15).max(5000.0) / 500.0).round() * 500.0, visited: a.visited.len(),
            };
            return;
        }
        for k in 0..3 {
            if self.airlines[who].month.done[k] { continue; }
            let (title, _, have, need) = self.challenge(who, self.airlines[who].month.ids[k]);
            if have < need { continue; }
            let a = &mut self.airlines[who];
            let prize = Self::prize(a);
            a.month.done[k] = true;
            a.cash += prize;
            let all = a.month.done.iter().all(|&d| d);
            if all { a.wings += 1; Self::bump(&mut a.rep, 3.0, 0.0); }
            self.tell(who, "trophy", format!("Challenge complete: {title}. {} prize{}.", money(prize), if all { ", and Gold Wings for all three" } else { "" }));
        }
    }
    fn prize(a: &Airline) -> f64 { 5e5 + 2.0 * a.net.max(0.0) }

    // ---- what the player sees ---------------------------------------------------

    pub fn growth_view(&self, me: usize) -> Value {
        let (a, day) = (&self.airlines[me], self.day());
        json!({
            "stage": a.stage, "stage_name": STAGES[a.stage], "flown": a.flown, "wings": a.wings,
            "goals": self.goals(me).into_iter().map(|(text, have, need)| json!({"text": text, "have": have, "need": need})).collect::<Vec<_>>(),
            "hubs": a.hubs.iter().map(|h| json!({"airport": h.airport, "level": h.level})).collect::<Vec<_>>(),
            "hub_limit": HUBS[a.stage], "hub_cost": self.hub_cost(me),
            "research": (0..TOPICS.len()).map(|t| json!({"done": a.done.contains(&t), "error": self.check_research(me, t).err()})).collect::<Vec<_>>(),
            "lab": a.lab.map(|(t, until)| json!({"topic": t, "left": until.saturating_sub(day)})),
            "contracts": a.contracts.iter().map(|c| json!({"id": c.id, "goods": c.goods, "a": c.a, "b": c.b, "tonnes": c.tonnes, "done": c.done, "reward": c.reward,
                "days": c.days, "left": c.ends.unwrap_or(c.expires).saturating_sub(day), "active": c.ends.is_some()})).collect::<Vec<_>>(),
            "contract_limit": self.contract_limit(me),
            "month_left": (a.month.start + MONTH).saturating_sub(day), "prize": Self::prize(a),
            "challenges": a.month.ids.iter().zip(&a.month.done).map(|(&id, done)| { let (title, text, have, need) = self.challenge(me, id); json!({"title": title, "text": text, "have": have, "need": need, "done": done}) }).collect::<Vec<_>>(),
            "next": self.next_move(me),
        })
    }

    /// The one thing most worth doing now.
    fn next_move(&self, me: usize) -> Value {
        let (a, day) = (&self.airlines[me], self.day());
        let go = |title: String, sub: &str, label: &str, act: &str, args: Value| json!({"title": title, "sub": sub, "label": label, "act": act, "args": args});
        let mine: Vec<&Route> = self.routes.iter().filter(|r| r.airline == me).collect();
        if let Some(end) = a.called { return go(format!("The bank wants {}. {} days left", money(self.over(me)), end.saturating_sub(day)), "Repay, or it takes your planes", "Finances", "company", json!({"tab": "money"})); }
        if a.red_days > 0 { return go(format!("You're broke. {} days to fix it", 30 - a.red_days.min(30)), "Borrow, sell planes or cut losing routes", "Finances", "company", json!({})); }
        if mine.is_empty() { return go("Open your first route".into(), "You have planes ready and nowhere to go", "Show ideas", "ideas", json!({})); }
        if let Some(r) = mine.iter().filter(|r| r.profit < -2e3 && day > r.opened + 14).min_by(|x, y| x.profit.total_cmp(&y.profit)) {
            return go(format!("{}–{} is losing money", AIRPORTS[r.a].code, AIRPORTS[r.b].code), &format!("{} a day", money(r.profit)), "Fix it", "route", json!({"id": r.id}));
        }
        if let Some(p) = self.planes.iter().find(|p| p.airline == me && p.route.is_none()) {
            return go(format!("Put your parked {} to work", p.kind.spec().name), "It costs money sitting still", "See plane", "plane", json!({"id": p.id}));
        }
        if a.contracts.iter().any(|c| c.ends.is_none()) && a.contracts.iter().filter(|c| c.ends.is_some()).count() < self.contract_limit(me) {
            return go("A cargo contract is waiting".into(), "Extra pay for freight you already fly", "Look", "contracts", json!({}));
        }
        if a.lab.is_none() && let Some(t) = (0..TOPICS.len()).find(|&t| self.check_research(me, t).is_ok_and(|c| c * 2.0 < a.cash)) {
            return go("Your lab is empty".into(), &format!("{}: {}", TOPICS[t].name, TOPICS[t].text), "Research", "research_page", json!({}));
        }
        if a.hubs.len() < HUBS[a.stage] && self.hub_cost(me).is_some_and(|c| c < a.cash) {
            return go("You can open another hub".into(), "New places to start routes from", "Hubs", "hubs", json!({}));
        }
        if let Some((text, ..)) = self.goals(me).into_iter().find(|g| g.1 < g.2) {
            let grow = text.contains("routes") || text.contains("route over") || text.starts_with("Carry") || text.starts_with("Earn");
            return if grow { go(text, &format!("To become a {} airline", STAGES[a.stage + 1]), "Show ideas", "ideas", json!({})) } else { go(text, &format!("To become a {} airline", STAGES[a.stage + 1]), "Career", "career", json!({})) };
        }
        go("Keep growing".into(), "Your planners have ideas", "Show ideas", "ideas", json!({}))
    }

    /// What it would cost to improve one plane.
    pub fn plane_view(&self, p: &Plane) -> Value {
        let day = self.day();
        json!({
            "id": p.id, "no": p.no, "kind": p.kind, "route": p.route, "ready_in": p.ready.saturating_sub(day), "cond": p.cond, "resale": Self::resale(p),
            "fuel": p.fuel, "tanks": p.tanks, "cabin": p.cabin, "seats": p.seats(), "range": p.range(), "flights": p.flights, "earned": p.earned,
            "costs": {"fuel": Self::upgrade_cost(p, Upgrade::Fuel).ok(), "range": Self::upgrade_cost(p, Upgrade::Range).ok(), "balanced": Self::upgrade_cost(p, Upgrade::Balanced).ok(),
                "dense": Self::upgrade_cost(p, Upgrade::Dense).ok(), "premium": Self::upgrade_cost(p, Upgrade::Premium).ok()},
        })
    }
}
