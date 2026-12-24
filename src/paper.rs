//! The Contrail: once a month, everything that happened becomes a front page.
//! It only reports. Nothing here touches the game's dice, so the paper can change without changing the game.
use crate::growth::MONTH;
use crate::sim::*;
use crate::world::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
pub struct Story { pub head: String, pub text: String, pub icon: String, pub who: Option<usize>, pub kind: Option<Kind> }

/// Where an airline stands: value now, change since the last issue, rank now and then.
#[derive(Serialize, Deserialize, Clone)]
pub struct Standing { pub who: usize, pub value: f64, pub change: f64, pub rank: usize, pub was: usize }

#[derive(Serialize, Deserialize, Clone)]
pub struct Issue {
    pub no: usize,
    pub day: u32,
    /// The lead first.
    pub stories: Vec<Story>,
    pub table: Vec<Standing>,
    pub numbers: Vec<(String, String)>,
    /// Who said it, and what.
    pub quote: Option<(usize, String)>,
    /// A passenger's letter about each airline.
    pub letters: Vec<String>,
    pub advert: String,
}

const ADVERTS: [&str; 18] = [
    "FOR SALE: one runway, slightly used. Buyer collects.",
    "LOST: 1 suitcase, brown. Last seen everywhere except here.",
    "WANTED: pilot. Must like windows.",
    "FOUND: 214 left-hand gloves. Apply to any airport.",
    "LEARN TO SAY “chicken or fish” in 40 languages. Evening classes.",
    "FOR SALE: parachute. Used once, never opened.",
    "ARMREST DISPUTES settled quickly and quietly. No win, no fee.",
    "SEAT 22B seeks same for window view and long silences.",
    "TINY BOTTLES bought in bulk. No questions asked, please don’t ask any.",
    "FREE to good home: airport cat. Knows too much.",
    "AIR TRAFFIC CONTROLLER offers calm, firm marriage advice.",
    "WANTED: someone to fold maps back the way they were.",
    "NECK PILLOWS re-inflated while you wait.",
    "FOR RENT: hangar. Very large, very cold, no view.",
    "EARPLUGS. EARPLUGS! I SAID EARPLUGS.",
    "ACCOUNTANT WANTED by growing airline. Must be good with red.",
    "QUEUE for this advert starts at Gate 47. No, the other Gate 47.",
    "WINDOW CLEANER sought. Must be comfortable at 11,000 metres.",
];

fn count(v: f64) -> String { if v >= 1e6 { format!("{:.1}M", v / 1e6) } else if v >= 1e4 { format!("{:.0}K", v / 1e3) } else { format!("{v:.0}") } }
fn ordinal(n: usize) -> String { match n { 1 => "first".into(), 2 => "second".into(), 3 => "third".into(), 4 => "fourth".into(), 5 => "fifth".into(), 6 => "sixth".into(), 7 => "seventh".into(), 8 => "eighth".into(), 9 => "ninth".into(), n => format!("{n}th") } }
/// Emirates’, IndiGo’s.
fn of(name: &str) -> String { if name.ends_with('s') { format!("{name}’") } else { format!("{name}’s") } }
fn city(ap: usize) -> &'static str { AIRPORTS[ap].city }

impl Game {
    /// Keep what the next issue may want to print. The news itself only goes back a few weeks.
    pub fn clip(&mut self) {
        let Some(n) = self.news.last() else { return };
        if n.only.is_none() && !matches!(n.kind.as_str(), "route" | "auction") { self.desk.push(n.clone()); }
    }

    /// Print an issue at the end of each month, and a last one when the game ends.
    pub fn press(&mut self) {
        let day = self.day();
        if day == 0 || !(day.is_multiple_of(MONTH) || self.finished) { return; }
        let issue = self.issue();
        self.desk.clear();
        self.papers.push(issue);
    }

    /// What happened since the last issue. Saves from before the paper only have the recent news to go on.
    fn month(&self, since: u32) -> Vec<&News> {
        let recent = self.news.iter().filter(|n| n.day > since && n.only.is_none());
        self.desk.iter().chain(recent).map(|n| (n.id, n)).collect::<std::collections::BTreeMap<_, _>>().into_values().collect()
    }

    fn issue(&self) -> Issue {
        let day = self.day();
        let no = self.papers.last().map_or(day.div_ceil(MONTH) as usize, |p| p.no + 1);
        let since = self.papers.last().map_or(day.saturating_sub(MONTH), |p| p.day);
        // A steady stream of picks that leaves the game's own dice alone.
        let mut n = self.seed.wrapping_mul(31).wrapping_add(no as u64 * 7);
        let mut pick = move |k: usize| { n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (n >> 33) as usize % k };

        let n = self.airlines.len();
        let now: Vec<f64> = (0..n).map(|i| self.value(i)).collect();
        let back = (day - since) as usize;
        let then: Vec<f64> = self.airlines.iter().map(|a| a.worth.get(a.worth.len().saturating_sub(back + 1)).map_or(0.0, |&v| v as f64 * 1e5)).collect();
        let rank = |v: &[f64], i: usize| 1 + (0..n).filter(|&j| v[j] > v[i] || v[j] == v[i] && j < i).count();
        let mut table: Vec<Standing> = (0..n).map(|i| Standing { who: i, value: now[i], change: now[i] - then[i], rank: rank(&now, i), was: rank(&then, i) }).collect();
        table.sort_by_key(|s| s.rank);

        let mut found = self.reports(since, &mut pick);
        self.money_pages(&table, &mut pick, &mut found);
        self.route_pages(since, &mut found);
        // People's airlines make better copy.
        for (score, s) in &mut found { if s.who.is_some_and(|w| !self.airlines[w].ai) { *score += 8.0; } }
        found.sort_by(|x, y| y.0.total_cmp(&x.0));
        // Four stories: at first one of each sort, then a second of a sort if the month was thin. No more than two about anyone.
        let mut stories: Vec<Story> = vec![];
        for most in [1, 2] {
            for (_, s) in &found {
                if stories.len() == 4 { break; }
                if stories.iter().any(|x| x.head == s.head) || s.who.is_some() && stories.iter().filter(|x| x.who == s.who).count() >= 2 || stories.iter().filter(|x| x.icon == s.icon).count() >= most { continue; }
                stories.push(s.clone());
            }
        }

        let events = self.month(since);
        let said: Vec<(usize, String)> = events.iter().filter(|x| x.kind == "talk")
            .filter_map(|x| Some((x.who?, x.text.split_once('“')?.1.trim_end_matches('”').to_string()))).collect();
        let quote = if said.is_empty() { None } else { Some(said[pick(said.len())].clone()) };
        let opened = self.routes.iter().filter(|r| r.opened > since).count();
        let scares = events.iter().filter(|x| x.kind == "incident").count();
        let mut numbers = vec![
            ("Passengers a day".into(), count(self.routes.iter().filter(|r| !r.cargo).map(|r| r.pax).sum())),
            ("Fuel, against normal".into(), format!("{:+.0}%", (self.fuel - 1.0) * 100.0)),
            ("New routes".into(), opened.to_string()),
            ("Emergency landings".into(), scares.to_string()),
        ];
        let wars = self.wars.len();
        if wars > 0 { numbers.push(("Fare wars raging".into(), wars.to_string())); }
        let first = (self.seed % ADVERTS.len() as u64) as usize;
        Issue { no, day, stories, table, numbers, quote, letters: (0..n).map(|i| self.letter(i, pick(9973))).collect(), advert: ADVERTS[(first + no * 7) % ADVERTS.len()].into() }
    }

    /// The plane an airline flies most: its picture in the paper.
    fn face(&self, who: usize) -> Option<Kind> {
        KINDS.into_iter().map(|k| (self.planes.iter().filter(|p| p.airline == who && p.kind == k).count(), k)).filter(|x| x.0 > 0).max_by_key(|x| x.0).map(|x| x.1)
    }

    /// Stories made from the month's events, with how much each matters.
    fn reports(&self, since: u32, pick: &mut impl FnMut(usize) -> usize) -> Vec<(f64, Story)> {
        let mut out = vec![];
        let name = |i: usize| self.airlines[i].name.as_str();
        let events = self.month(since);
        let mut scares = vec![0; self.airlines.len()];
        for n in events {
            let (t, a) = (n.text.as_str(), n.who.map_or("", name));
            let b = (0..self.airlines.len()).find(|&i| Some(i) != n.who && t.contains(name(i)));
            let other = b.map_or("a rival", name);
            // The first airport named in the text.
            let place = t.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| w.len() == 3 && w.chars().all(|c| c.is_ascii_uppercase())).find_map(airport);
            let town = place.map_or("the airport", city);
            let kind = KINDS.into_iter().filter(|k| t.contains(k.spec().name)).max_by_key(|k| k.spec().name.len()).or_else(|| n.who.and_then(|w| self.face(w)));
            let mut add = |score: f64, head: String, text: String, icon: &str| out.push((score, Story { head, text, icon: icon.into(), who: n.who, kind }));
            match n.kind.as_str() {
                "world" if t.contains("bankruptcy") => add(95.0, [format!("{a} goes bust"), format!("{a} runs out of runway")][pick(2)].clone(), format!("Half its routes are gone and its idle planes are sold. Nobody will lend it a cent for months. {a} is still flying, just."), "alert"),
                "world" if t.contains("rules the skies") => add(1000.0, format!("{a} rules the skies"), format!("{t} This paper would like to thank everyone for flying, and the accountants for coping."), "trophy"),
                "world" if t.contains("jump") => add(58.0, ["Fuel up 45%. Everyone groans", "Oil shock grounds the good mood"][pick(2)].into(), "Tanker trouble in the Strait of Hormuz has sent prices soaring. Long routes and old planes feel it most.".into(), "drop"),
                "world" if t.contains("cheap") => add(52.0, ["Fuel is cheap. Enjoy it", "Oil producers squabble, airlines smile"][pick(2)].into(), "Producers can’t agree on quotas, so everyone’s fuel bill just shrank. It won’t last. It never does.".into(), "drop"),
                "world" if t.contains("storms") => add(45.0, [format!("Storms shut {town}"), format!("Nothing in, nothing out of {town}")][pick(2)].clone(), "The airport closed for a week. Passengers report excellent weather everywhere they weren’t.".into(), "globe"),
                "world" if t.contains("Festival") => add(40.0, [format!("Everyone’s going to {town}"), format!("{town} throws a party")][pick(2)].clone(), "Demand is up 60% for the festival season. Hotels are full, and so are the planes.".into(), "star"),
                "bank" if t.contains("seizes") => add(84.0, [format!("Bank grabs {} planes", of(a)), format!("{a} loses its planes to the bank")][pick(2)].clone(), format!("{t} It turns out loans have to be paid back."), "coin"),
                "bank" => add(56.0, format!("Bank loses patience with {a}"), "Too much debt, not enough planes to back it. It has 30 days to find the money, or the bank starts collecting aircraft.".into(), "coin"),
                "incident" if t.contains("written off") => add(92.0, [format!("{a} plane leaves the runway"), format!("{a} runs out of runway, literally")][pick(2)].clone(), format!("Everyone got out. The {} did not. Regulators want a word about maintenance.", kind.map_or("plane", |k| k.spec().name)), "alert"),
                "incident" => { if let Some(w) = n.who { scares[w] += 1; } }
                "betrayal" => add(74.0, [format!("{a} walks out on {other}"), format!("So much for {} word", of(a))][pick(2)].clone(), format!("{t} Every other airline is now rereading the small print."), "torn"),
                "war" if t.contains("FARE WAR") => add(70.0, [format!("{a} declares fare war on {other}"), format!("Gloves off: {a} v {other}")][pick(2)].clone(), "Tickets on their shared routes have hit rock bottom. Good news for travellers, terrible news for both of them.".into(), "flame"),
                "war" if t.contains("surrender") => {
                    // The news is filed under the winner.
                    let lost = b.map_or("The loser", name);
                    add(66.0, [format!("{lost} blinks first"), format!("{lost} waves the white flag")][pick(2)].clone(), format!("{t} Fares went back up before the ink was dry."), "flame");
                    if let Some((_, s)) = out.last_mut() && b.is_some() { (s.who, s.kind) = (b, b.and_then(|i| self.face(i))); }
                }
                "war" => add(42.0, format!("{a} and {other} call it a draw"), "Ninety days of cheap tickets, and nobody won. Except the passengers.".into(), "flame"),
                "politics" => add(68.0, format!("Regulators come for {a}"), t.into(), "capitol"),
                "career" => { let s = n.who.map_or(0, |w| self.airlines[w].stage) as f64; add(46.0 + 6.0 * s, if t.contains("World-Class") { format!("{a} joins the World-Class club") } else { [format!("{a} moves up in the world"), format!("{a} gets a bigger desk"), format!("Watch out, {a} is growing up")][pick(3)].clone() }, t.into(), "flag"); }
                "hub" if t.contains("opens a hub") => add(48.0, [format!("{a} plants its flag in {town}"), format!("{town} gets a new landlord")][pick(2)].clone(), format!("{a} has made {town} a hub. Locals can expect new routes, and longer queues for coffee."), "hub"),
                "hub" if t.contains("world-class") => add(36.0, format!("{} {town} hub goes world-class", of(a)), "Marble floors, a piano, and somewhere to charge your phone.".into(), "hub"),
                "deal" if t.contains(" sign ") => add(30.0, if t.contains("codeshare") { format!("{a} and {other} share a bed. And a code") } else { format!("{a} and {other} agree to stay out of each other’s way") },
                    if t.contains("codeshare") { "The two will fill each other’s empty seats. Your luggage may now be lost by either.".into() } else { "Each has promised to leave some routes and hubs alone. Rivals call it cosy. Regulators were at lunch.".into() }, "link"),
                "slot" => add(38.0, [format!("{a} sells its spot at {town}"), format!("{other} buys its way into {town}")][pick(2)].clone(), format!("{t} Somewhere, a route map just got redrawn."), "gavel"),
                _ => {}
            }
        }
        for (w, &k) in scares.iter().enumerate().filter(|x| *x.1 >= 2) {
            let a = name(w);
            out.push(((30.0 + 6.0 * k as f64).min(64.0), Story { head: format!("{k} emergency landings for {a}"), text: "All in one month, all safe on the ground. The engineers are said to be “looking into it”. Passengers are looking into trains.".into(), icon: "wrench".into(), who: Some(w), kind: self.face(w) }));
        }
        out
    }

    /// Who's up and who's down.
    fn money_pages(&self, table: &[Standing], pick: &mut impl FnMut(usize) -> usize, out: &mut Vec<(f64, Story)>) {
        let name = |i: usize| self.airlines[i].name.as_str();
        let top = &table[0];
        if top.was != 1 && let Some(old) = table.iter().find(|s| s.was == 1) {
            out.push((90.0, Story { head: format!("{} takes the crown", name(top.who)), text: format!("Worth {}, it is now the most valuable airline in the world. {}, last month’s number one, is {}.", money(top.value), name(old.who), ordinal(old.rank)), icon: "trophy".into(), who: Some(top.who), kind: self.face(top.who) }));
        }
        let share = |s: &Standing| s.change / (s.value - s.change).max(5e6);
        if let Some(s) = table.iter().filter(|s| s.change > 1e6).max_by(|x, y| share(x).total_cmp(&share(y))) {
            let p = share(s) * 100.0;
            out.push((34.0 + p.min(40.0), Story { head: [format!("What’s in {} coffee?", of(name(s.who))), format!("{} can’t stop climbing", name(s.who)), format!("Everyone wants to be {}", name(s.who))][pick(3)].clone(), text: format!("Up {p:.0}% in a month to {}, faster than anyone else. It is now {} of {}.", money(s.value), ordinal(s.rank), table.len()), icon: "trend".into(), who: Some(s.who), kind: self.face(s.who) }));
        }
        if let Some(s) = table.iter().filter(|s| s.change < -1e6).min_by(|x, y| share(x).total_cmp(&share(y))) {
            let p = -share(s) * 100.0;
            out.push((36.0 + p.min(40.0), Story { head: [format!("Turbulence at {}", name(s.who)), format!("{} loses altitude", name(s.who))][pick(2)].clone(), text: format!("The airline lost {} of its value this month, down {p:.0}%. Management says everything is fine. Management says that a lot.", money(-s.change)), icon: "coin".into(), who: Some(s.who), kind: self.face(s.who) }));
        }
    }

    /// The month's longest new route, and the emptiest planes in the sky.
    fn route_pages(&self, since: u32, out: &mut Vec<(f64, Story)>) {
        let first = |r: &Route| if self.hub(r.airline, r.a).is_some() { (r.a, r.b) } else { (r.b, r.a) };
        let kind = |r: &Route| self.planes.iter().find(|p| p.route == Some(r.id)).map(|p| p.kind);
        if let Some(r) = self.routes.iter().filter(|r| !r.cargo && r.opened > since).max_by(|x, y| distance(x.a, x.b).total_cmp(&distance(y.a, y.b))) {
            let (a, b) = first(r);
            let km = distance(a, b);
            out.push((28.0 + km / 1000.0, Story { head: format!("{} to {}, in one hop", city(a), city(b)), text: format!("{} has opened the longest new route of the month: {:.0} km. Bring a book. Bring two.", self.airlines[r.airline].name, km), icon: "route".into(), who: Some(r.airline), kind: kind(r) }));
        }
        if let Some(r) = self.routes.iter().filter(|r| !r.cargo && r.opened + 20 < self.day() && r.trips > 0.0 && r.load < 0.45).min_by(|x, y| x.load.total_cmp(&y.load)) {
            let (a, b) = first(r);
            out.push((38.0, Story { head: format!("Plenty of room to {}", city(b)), text: format!("{} flights from {} are {:.0}% full. Passengers describe the legroom as “all of it”.", of(&self.airlines[r.airline].name), city(a), r.load * 100.0), icon: "crowd".into(), who: Some(r.airline), kind: kind(r) }));
        }
    }

    fn letter(&self, who: usize, n: usize) -> String {
        let a = &self.airlines[who];
        let mine: Vec<&Route> = self.routes.iter().filter(|r| r.airline == who && !r.cargo && r.trips > 0.0 && r.opened + 7 < self.day()).collect();
        let trip = |r: &Route| if self.hub(who, r.a).is_some() { (city(r.a), city(r.b)) } else { (city(r.b), city(r.a)) };
        let Some(empty) = mine.iter().min_by(|x, y| x.load.total_cmp(&y.load)) else { return format!("When will {} fly somewhere? Anywhere? I have packed.", a.name) };
        let full = mine.iter().max_by(|x, y| x.load.total_cmp(&y.load)).unwrap();
        let dear = mine.iter().max_by(|x, y| x.fare.total_cmp(&y.fare)).unwrap();
        let worn = self.planes.iter().any(|p| p.airline == who && p.route.is_some() && p.cond < 45.0);
        let mut all = vec![];
        let me = &a.name;
        if empty.load < 0.55 {
            let (x, y) = trip(empty);
            all.push(format!("I flew {me} from {x} to {y}. I had the whole row. I had the next row too."));
            all.push(format!("On my {me} flight to {y} the crew outnumbered us. Lovely service, though."));
        }
        if full.load > 0.93 {
            let (x, y) = trip(full);
            all.push(format!("Every seat from {x} to {y} was taken. My coat flew on a stranger’s lap. {me} needs a bigger plane."));
            all.push(format!("I have tried to book {me} to {y} for three weeks. Full. Full. Full. Is everybody in {y}?"));
            all.push(format!("Overheard on a packed {me} flight from {x}: “Is this your elbow or mine?”"));
        }
        if dear.fare > 1.2 {
            let (x, y) = trip(dear);
            all.push(format!("My {me} ticket from {x} to {y} cost more than the holiday. The holiday was very nice."));
            all.push(format!("For what {me} charges to {y}, I expected to be allowed to steer."));
        }
        if worn {
            all.push(format!("The armrest on my {me} flight came home with me. Do you want it back?"));
            all.push(format!("I like old things. I did not expect one of them to be my {me} plane."));
        }
        if a.rep > 70.0 {
            all.push(format!("I cried when my {me} flight landed. I wanted to stay on."));
            all.push(format!("{me} remembered my name, my seat and my mother’s birthday. How?"));
        }
        if a.rep < 40.0 {
            all.push(format!("I have now flown {me} twice. The second time was to get home."));
            all.push(format!("{me} asked how my flight was. I am still writing my answer."));
        }
        {
            let (x, y) = trip(mine[n % mine.len()]);
            all.push(format!("I flew {me} from {x} to {y}. It was fine. Please print this anyway."));
            all.push(format!("My son waved at the {me} plane from {x}. The pilot waved back. Best day of his life."));
            all.push(format!("Is it true {me} flies to {y}? My husband says he has been going there for work."));
        }
        all.swap_remove(n % all.len())
    }
}
