//! Deals between airlines: what each side gets, what it gives up, and what it's all worth.
use crate::sim::*;
use crate::world::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Codeshare partners an airline can have at once.
pub const PARTNERS: usize = 3;
/// Days a deal runs, and how long before the end it can be renewed.
pub const TERM: u32 = 180;
pub const RENEW: u32 = 25;
/// Protected routes a side can name.
const NAMED: usize = 3;
/// Most money that can change hands, dollars a day.
pub const MOST: f64 = 150e3;

/// What one side of a non-compete promises to leave alone.
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Stay {
    /// City pairs it won't start flying, passengers or freight.
    #[serde(default)] pub routes: Vec<(usize, usize)>,
    /// An airport where it won't open a hub.
    #[serde(default)] pub hub: Option<usize>,
}
impl Stay { pub fn empty(&self) -> bool { self.routes.is_empty() && self.hub.is_none() } }

/// Travellers a day who'd start with one airline and change to another at `h`.
pub struct Flow { pub mine: usize, pub theirs: usize, pub h: usize, pub x: usize, pub y: usize, pub people: f64, pub pay: (f64, f64) }

/// What a deal would do for each side, dollars a day before any payment. `gain.0` is the asker's.
pub struct Worth { pub gain: (f64, f64), pub cost: (f64, f64), pub meet: Option<usize>, pub on: (usize, usize), pub routes: (Vec<u32>, Vec<u32>), pub stay: (Stay, Stay) }
impl Worth {
    pub fn net(&self) -> (f64, f64) { (self.gain.0 - self.cost.0, self.gain.1 - self.cost.1) }
    fn flip(self) -> Worth {
        let f = |p: (f64, f64)| (p.1, p.0);
        Worth { gain: f(self.gain), cost: f(self.cost), meet: self.meet, on: (self.on.1, self.on.0), routes: (self.routes.1, self.routes.0), stay: (self.stay.1, self.stay.0) }
    }
}

pub fn neat(v: f64) -> f64 { (v / 1e3).round() * 1e3 }

impl Game {
    pub fn pact(&self, x: usize, y: usize, deal: Deal) -> Option<&Pact> {
        self.pacts.iter().find(|p| p.deal == deal && ((p.a, p.b) == (x, y) || (p.a, p.b) == (y, x)))
    }
    pub fn partners(&self, who: usize) -> usize { self.pacts.iter().filter(|p| p.deal == Deal::Codeshare && (p.a == who || p.b == who)).count() }
    pub fn renewable(&self, p: &Pact) -> bool { p.ends <= self.day() + RENEW }

    /// Whose non-compete stops `who` flying this pair.
    pub fn barred(&self, who: usize, a: usize, b: usize) -> Option<usize> {
        let pair = (a.min(b), a.max(b));
        self.pacts.iter().find_map(|p| match p.promise(who) { Some(s) if s.routes.contains(&pair) => Some(p.other(who)), _ => None })
    }
    /// Whose non-compete stops `who` opening a hub here.
    pub fn barred_hub(&self, who: usize, ap: usize) -> Option<usize> {
        self.pacts.iter().find_map(|p| match p.promise(who) { Some(s) if s.hub == Some(ap) => Some(p.other(who)), _ => None })
    }

    /// Can these two sign this now?
    pub fn check_deal(&self, x: usize, y: usize, deal: Deal) -> Result<(), String> {
        if self.at_war(x, y) { return Err("You're in a fare war".into()); }
        let old = self.pact(x, y, deal);
        if old.is_some_and(|p| !self.renewable(p)) { return Err("You already have that deal".into()); }
        if deal == Deal::Codeshare {
            for who in [x, y] {
                if self.partners(who) - usize::from(old.is_some()) >= PARTNERS { return Err(format!("{} has {} codeshare partners, and the limit is {PARTNERS}", self.airlines[who].name, self.partners(who))); }
            }
        }
        Ok(())
    }

    // ---- codeshares -----------------------------------------------------------

    /// Seats still free on each route for people changing planes.
    pub fn spare(&self) -> Vec<f64> { self.routes.iter().map(|r| if r.cargo { 0.0 } else { (r.seats - r.pax - r.via).max(0.0) }).collect() }

    /// Fill `spare` with travellers changing between airlines p and q wherever their routes meet.
    pub fn flows(&self, look: &Lookup, p: usize, q: usize, spare: &mut [f64]) -> Vec<Flow> {
        let flies = |who: usize, a: usize, b: usize| look.on_pair(a, b).iter().any(|&i| self.routes[i].airline == who && !self.routes[i].cargo);
        let up = |i: &&usize| { let r = &self.routes[**i]; !r.cargo && r.trips > 0.0 };
        let mut at: Vec<Vec<usize>> = vec![vec![]; AIRPORTS.len()];
        for &j in look.routes_of(q).iter().filter(up) { let r = &self.routes[j]; at[r.a].push(j); at[r.b].push(j); }
        let mut out = vec![];
        for &i in look.routes_of(p).iter().filter(up) {
            let r = &self.routes[i];
            for (h, x) in [(r.a, r.b), (r.b, r.a)] {
                if self.hub(p, h).is_none() && self.hub(q, h).is_none() { continue; }
                for &j in &at[h] {
                    let y = self.routes[j].a + self.routes[j].b - h;
                    let people = 0.5 * (self.wanting(p, x, y, h) + self.wanting(q, x, y, h));
                    // Nobody changes airline for a trip that one of them already covers alone.
                    if people <= 0.0 || flies(p, x, y) || flies(q, x, y) || flies(p, h, y) || flies(q, h, x) { continue; }
                    let (s, t) = (distance(x, h), distance(h, y));
                    let pay = Self::through_fare(x, y).max(0.0);
                    out.push(Flow { mine: i, theirs: j, h, x, y, people, pay: (pay * s / (s + t), pay * t / (s + t)) });
                }
            }
        }
        // The best-paying travellers get the seats.
        out.sort_by(|f, g| (g.pay.0 + g.pay.1).total_cmp(&(f.pay.0 + f.pay.1)).then(f.mine.cmp(&g.mine)).then(f.theirs.cmp(&g.theirs)));
        for f in &mut out {
            f.people = f.people.min(spare[f.mine]).min(spare[f.theirs]);
            spare[f.mine] -= f.people; spare[f.theirs] -= f.people;
            f.pay = (f.pay.0 * f.people, f.pay.1 * f.people);
        }
        out.retain(|f| f.people > 0.0);
        out
    }

    /// Seat the travellers partners send each other, after everyone's own.
    pub fn share_travellers(&mut self) {
        for r in &mut self.routes { r.shared = 0.0; }
        let (look, mut spare) = (self.lookup(), self.spare());
        for (p, q) in self.pacts.iter().filter(|p| p.deal == Deal::Codeshare).map(|p| (p.a, p.b)).collect::<Vec<_>>() {
            for f in self.flows(&look, p, q, &mut spare) {
                for (k, pay) in [(f.mine, f.pay.0), (f.theirs, f.pay.1)] {
                    let r = &mut self.routes[k];
                    r.via += f.people; r.shared += f.people; r.via_pay += pay;
                }
            }
        }
    }

    /// What selling seats on q's flights is worth to p a day, route by route: (dollars, the end where they meet).
    /// Each of a partner's routes at either end draws 8% more people, up to four routes from all partners together.
    /// On a full plane that shows up as a higher fare instead.
    fn drawn(&self, look: &Lookup, p: usize, q: usize) -> Vec<(f64, usize)> {
        let friends: Vec<usize> = self.pacts.iter().filter(|x| x.deal == Deal::Codeshare && (x.a == p || x.b == p)).map(|x| x.other(p)).filter(|&o| o != q).collect();
        let mut out = vec![];
        for &i in look.routes_of(p) {
            let r = &self.routes[i];
            if r.cargo || r.trips <= 0.0 || r.pax <= 0.0 { continue; }
            // Routes at either end, not counting the pair itself.
            let near = |o: usize| { let same = look.on_pair(r.a, r.b).iter().any(|&k| self.routes[k].airline == o && !self.routes[k].cargo) as u32; [look.touching(o, r.a) - same, look.touching(o, r.b) - same] };
            let sum = |o: usize| { let [x, y] = near(o); (x + y) as f64 };
            let (before, [m, n]) = (friends.iter().map(|&o| sum(o)).sum::<f64>().min(4.0), near(q));
            let after = (friends.iter().map(|&o| sum(o)).sum::<f64>() + sum(q)).min(4.0);
            if after <= before { continue; }
            let up = 0.08 * (after - before) / (1.0 + 0.04 * ((look.touching(p, r.a) + look.touching(p, r.b)) as f64 - 2.0).clamp(0.0, 6.0) + 0.08 * before);
            let ticket = ref_fare(distance(r.a, r.b)) * r.fare;
            let gain = if r.load > 0.93 { r.pax * ticket * (1.0 + up).ln() / 2.6 } else {
                let share = r.pax / self.pool(r.a, r.b).max(r.pax + 1.0);
                (r.pax * up * (1.0 - share)).min((r.seats - r.pax - r.via).max(0.0)) * (ticket - HANDLING)
            };
            if gain > 0.0 { out.push((gain, if m >= n { r.a } else { r.b })); }
        }
        out
    }

    fn codeshare(&self, look: &Lookup, p: usize, q: usize) -> Worth {
        let mut spare = self.spare();
        // Renewing: the seats these travellers fill today are theirs to fill again.
        if self.pact(p, q, Deal::Codeshare).is_some() { for (s, r) in spare.iter_mut().zip(&self.routes) { *s += r.shared; } }
        let flows = self.flows(look, p, q, &mut spare);
        let mut w = Worth { gain: (0.0, 0.0), cost: (0.0, 0.0), meet: None, on: (p, q), routes: (vec![], vec![]), stay: Default::default() };
        let mut meets = vec![0.0; AIRPORTS.len()];
        for f in &flows { w.gain.0 += f.pay.0; w.gain.1 += f.pay.1; meets[f.h] += f.pay.0 + f.pay.1; }
        for (who, other, gain) in [(p, q, &mut w.gain.0), (q, p, &mut w.gain.1)] {
            for (v, h) in self.drawn(look, who, other) { *gain += v; meets[h] += v; }
        }
        let h = (0..AIRPORTS.len()).max_by(|&x, &y| meets[x].total_cmp(&meets[y]).then(y.cmp(&x))).unwrap();
        if meets[h] <= 0.0 { return w; }
        w.meet = Some(h);
        // The busiest single journey, for the sales pitch.
        let far = |who: usize, from: Option<usize>| look.routes_of(who).iter().map(|&i| &self.routes[i]).filter(|r| !r.cargo && (r.a == h || r.b == h))
            // Somewhere new for the other's passengers, and not back the way they came.
            .filter(|r| { let y = r.a + r.b - h; from.is_none_or(|x| x != y && look.touching(p, y) == 0 && distance(x, h) + distance(h, y) < 1.5 * distance(x, y)) })
            .max_by(|x, y| x.pax.total_cmp(&y.pax).then(y.id.cmp(&x.id))).map(|r| r.a + r.b - h);
        let start = far(p, None).unwrap_or(h);
        w.on = (start, far(q, Some(start)).unwrap_or(h));
        // Every route that meets there takes part, busiest first.
        let near = |who: usize| { let mut v: Vec<&Route> = look.routes_of(who).iter().map(|&i| &self.routes[i]).filter(|r| !r.cargo && (r.a == h || r.b == h)).collect(); v.sort_by(|x, y| y.pax.total_cmp(&x.pax).then(x.id.cmp(&y.id))); v.iter().take(12).map(|r| r.id).collect::<Vec<_>>() };
        w.routes = (near(p), near(q));
        let mut best = 0.0;
        for f in flows.iter().filter(|f| f.h == h) { if f.pay.0 + f.pay.1 > best { best = f.pay.0 + f.pay.1; w.on = (f.x, f.y); } }
        w
    }

    // ---- non-competes ---------------------------------------------------------

    /// What `who` would lose a day if `by` started flying this route too.
    fn harm(&self, look: &Lookup, r: &Route, by: usize) -> f64 {
        if r.cargo || r.trips <= 0.0 { return 0.0; }
        let pull = |s: &Route, who: usize, fare: f64| self.pull(look, who, r.a, r.b, r.trips.max(1.0).min(s.trips.max(1.0)), fare, s.service);
        let mine = pull(r, r.airline, r.fare);
        let rest: f64 = look.on_pair(r.a, r.b).iter().map(|&i| &self.routes[i]).filter(|s| s.rivals(r)).map(|s| pull(s, s.airline, s.fare)).sum();
        let left = (self.pool(r.a, r.b) * mine / (mine + rest + pull(r, by, 1.0) + OUTSIDE)).min(r.seats);
        (r.pax - left).max(0.0) * (ref_fare(distance(r.a, r.b)) * r.fare - HANDLING)
    }

    /// Routes of `who` that `by` could start flying from a hub of its own and make money on: (pair, harm to `who`, profit for `by`, id).
    fn exposed(&self, look: &Lookup, who: usize, by: usize) -> Vec<((usize, usize), f64, f64, u32)> {
        let kept = self.pact(who, by, Deal::NonCompete).and_then(|p| p.promise(by)).cloned().unwrap_or_default();
        let mut out = vec![];
        for r in look.routes_of(who).iter().map(|&i| &self.routes[i]) {
            if r.cargo || r.profit <= 0.0 || (self.hub(by, r.a).is_none() && self.hub(by, r.b).is_none()) { continue; }
            if look.on_pair(r.a, r.b).iter().any(|&i| self.routes[i].airline == by && !self.routes[i].cargo) { continue; }
            if !kept.routes.contains(&(r.a, r.b)) && self.check_open_in(look, by, r.a, r.b, false).is_err() { continue; }
            let harm = self.harm(look, r, by);
            let km = distance(r.a, r.b);
            let gain = KINDS.into_iter().zip(self.estimates_in(look, by, r.a, r.b, false, None)).filter(|(k, _)| self.check_kind_in(look, by, *k, km).is_ok()).map(|(_, e)| e.profit).fold(0.0, f64::max);
            if harm > 1e3 && gain > 5e3 { out.push(((r.a, r.b), harm, gain, r.id)); }
        }
        out.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.3.cmp(&y.3)));
        out.truncate(NAMED);
        out
    }

    /// The hub of `who` that `by` is best placed to open one of its own at.
    fn exposed_hub(&self, look: &Lookup, who: usize, by: usize) -> Option<(usize, f64, f64)> {
        self.airlines[who].hubs.iter().map(|h| h.airport).filter(|&h| self.check_hub(by, h).is_ok_and(|cost| self.airlines[by].cash > cost * 0.6) || self.pact(who, by, Deal::NonCompete).and_then(|p| p.promise(by)).is_some_and(|s| s.hub == Some(h)))
            .map(|h| {
                let earns: f64 = look.routes_of(who).iter().map(|&i| &self.routes[i]).filter(|r| r.a == h || r.b == h).map(|r| r.profit.max(0.0)).sum();
                (h, (earns * 0.02).min(30e3), AIRPORTS[h].size * 600.0)
            }).max_by(|x, y| x.1.total_cmp(&y.1).then(y.0.cmp(&x.0))).filter(|x| x.1 > 1e3)
    }

    fn non_compete(&self, look: &Lookup, p: usize, q: usize) -> Worth {
        let mut w = Worth { gain: (0.0, 0.0), cost: (0.0, 0.0), meet: None, on: (self.airlines[p].home, self.airlines[q].home), routes: (vec![], vec![]), stay: Default::default() };
        let side = |who: usize, by: usize| {
            let (mut stay, mut gain, mut cost, mut ids) = (Stay::default(), 0.0, 0.0, vec![]);
            // An airline can only start so many routes, so giving up a few costs a fraction of what they'd earn.
            for (pair, harm, profit, id) in self.exposed(look, who, by) { stay.routes.push(pair); gain += harm; cost += profit * 0.12; ids.push(id); }
            if let Some((h, worth, price)) = self.exposed_hub(look, who, by) { stay.hub = Some(h); gain += worth; cost += price; }
            (stay, gain, cost, ids)
        };
        // Each side gains what the other promises.
        (w.stay.1, w.gain.0, w.cost.1, w.routes.0) = side(p, q);
        (w.stay.0, w.gain.1, w.cost.0, w.routes.1) = side(q, p);
        w
    }

    // ---- both -----------------------------------------------------------------

    pub fn worth(&self, look: &Lookup, x: usize, y: usize, deal: Deal) -> Worth {
        match deal { Deal::Codeshare => self.codeshare(look, x, y), Deal::NonCompete => self.non_compete(look, x, y) }
    }
    /// An offer valued from the side of whoever got it.
    pub fn worth_of(&self, look: &Lookup, o: &Offer) -> Worth {
        let mut w = self.worth(look, o.from, o.to, o.deal);
        if o.deal == Deal::NonCompete {
            // Value the promises in the offer, not what would be promised today.
            let price = |s: &Stay, now: &Stay, v: f64| if s.empty() { 0.0 } else if now.empty() { 0.0 } else { v };
            let (g, c) = (w.gain, w.cost);
            w.gain = (price(&o.stay.1, &w.stay.1, g.0), price(&o.stay.0, &w.stay.0, g.1));
            w.cost = (price(&o.stay.0, &w.stay.0, c.0), price(&o.stay.1, &w.stay.1, c.1));
            w.stay = o.stay.clone();
        }
        w.flip()
    }

    /// The money that would split the gain evenly, paid by the side that gets more. Positive: x pays y.
    pub fn fair(&self, w: &Worth) -> f64 { let (x, y) = w.net(); neat(((x - y) / 2.0 * 0.6).clamp(-MOST, MOST)) }

    /// How a scripted airline sees a deal, dollars a day. `pay` is what it would receive. Above zero it signs.
    /// The text is its main objection.
    pub fn verdict(&self, i: usize, from: usize, w: &Worth, pay: f64) -> (f64, String) {
        let (me, them) = (&self.airlines[i], &self.airlines[from]);
        let (mine, theirs) = (w.net().0 + pay, w.net().1 - pay);
        if them.trust < 35.0 { return (-1e9, "I read the news. Your word is worth nothing.".into()); }
        // Feeding someone close behind or ahead of you is asking for trouble.
        let close = (self.value(from) / self.value(i).max(1e6)).clamp(0.0, 1.5);
        let envy = (theirs - mine.max(0.0)).max(0.0) * 0.3 * me.aggression * close;
        let trust = mine.max(0.0) * (1.0 - them.trust / 100.0) * (0.3 + 0.7 * me.loyalty);
        let liking = me.relation[from] * 120.0 * (0.4 + me.loyalty);
        let score = mine - envy - trust + liking - 1.5e3;
        let why = if w.gain.0 + pay < 1.5e3 { if w.meet.is_none() && w.stay.0.empty() && w.stay.1.empty() { "We never cross paths. What would be the point?" } else { "There's nothing in it for us." } }
            else if liking < -envy.max(trust) { "After the way you've treated us? No." }
            else if envy > trust { return (score, if theirs > 1.8 * mine.max(1.0) && mine > 0.0 { format!("You'd gain {:.0} times what we would.", theirs / mine) } else { "It helps you more than it helps us.".into() }); }
            else if trust > 0.0 && them.trust < 65.0 { "We're not sure you'd keep your word." }
            else { "The numbers don't work for us." };
        (score, why.into())
    }

    /// Remember a refusal so nobody nags.
    pub fn snub(&mut self, from: usize, to: usize, deal: Deal) {
        let until = self.day() + 60;
        self.snubs.retain(|s| (s.from, s.to, s.deal) != (from, to, deal));
        self.snubs.push(Snub { from, to, deal, until });
    }

    /// Put a deal into force, or extend it.
    pub fn sign(&mut self, o: Offer) {
        let old = self.pact(o.from, o.to, o.deal).map(|p| p.ends);
        self.pacts.retain(|p| !(p.deal == o.deal && ((p.a, p.b) == (o.from, o.to) || (p.a, p.b) == (o.to, o.from))));
        self.pacts.push(Pact { a: o.from, b: o.to, deal: o.deal, ends: old.unwrap_or(self.day()) + TERM, pay: o.pay, stay: o.stay });
        self.offers.retain(|x| !(x.deal == o.deal && ((x.from, x.to) == (o.from, o.to) || (x.from, x.to) == (o.to, o.from))));
        self.relate(o.from, o.to, if old.is_some() { 8.0 } else { 15.0 });
        let (f, t) = (&self.airlines[o.from].name, &self.airlines[o.to].name);
        let text = format!("{f} and {t} {} a {}.", if old.is_some() { "renew" } else { "sign" }, o.deal.name());
        self.post("deal", Some(o.from), text);
    }

    /// Deals run out quietly, with a warning first.
    pub fn expire_deals(&mut self) {
        let day = self.day();
        for p in self.pacts.clone() {
            if p.ends == day + RENEW { for (x, y) in [(p.a, p.b), (p.b, p.a)] { let t = format!("Your {} with {} runs out in {RENEW} days. Renew it or let it go.", p.deal.name(), self.airlines[y].name); self.tell(x, "deal", t); } }
            if p.ends <= day {
                let t = format!("The {} between {} and {} has run out.", p.deal.name(), self.airlines[p.a].name, self.airlines[p.b].name);
                self.post("deal", Some(p.a), t);
            }
        }
        self.pacts.retain(|p| p.ends > day);
        for o in self.offers.iter().filter(|o| o.expires <= day).cloned().collect::<Vec<_>>() { self.snub(o.from, o.to, o.deal); }
        self.offers.retain(|o| o.expires > day);
        self.snubs.retain(|s| s.until > day);
    }

    // ---- view -----------------------------------------------------------------

    fn show(&self, me: usize, them: usize, deal: Deal, w: &Worth, pay: f64) -> Value {
        let stay = |s: &Stay| json!({"routes": s.routes, "hub": s.hub});
        json!({
            "with": them, "deal": deal, "gain": w.gain.0.round(), "their_gain": w.gain.1.round(), "gives": w.cost.0.round(), "pay": pay, "meet": w.meet, "from_to": w.on,
            "mine": w.routes.0, "theirs": w.routes.1, "you_stay": stay(&w.stay.0), "they_stay": stay(&w.stay.1),
            "partners": self.partners(me), "limit": PARTNERS, "renew": self.pact(me, them, deal).is_some(), "term": TERM,
        })
    }
    /// Offers waiting for an answer, with everything needed to judge them. `pay` is what `me` would receive.
    pub fn offers_view(&self, me: usize) -> Vec<Value> {
        let list: Vec<&Offer> = self.offers.iter().filter(|o| o.to == me).collect();
        if list.is_empty() { return vec![]; }
        let look = self.lookup();
        list.into_iter().map(|o| {
            let w = self.worth_of(&look, o);
            let mut v = self.show(me, o.from, o.deal, &w, o.pay);
            let (mine, theirs) = (w.net().0 + o.pay, w.net().1 - o.pay);
            v["id"] = json!(o.id); v["from"] = json!(o.from); v["expires"] = json!(o.expires); v["counter"] = json!(o.counter);
            // What to ask for instead, when they'd get clearly more out of it.
            let ask = neat((theirs - mine) * 0.3);
            v["ask"] = if !o.counter && ask >= 1e3 { json!(neat(o.pay + ask)) } else { Value::Null };
            // Or pay them, and promise nothing.
            let buy = neat(w.gain.1 * 0.8 + 2e3);
            v["buy"] = if !o.counter && !o.stay.1.empty() && !o.stay.0.empty() && buy < w.gain.0 { json!(buy) } else { Value::Null };
            v
        }).collect()
    }
    /// What `me` could offer an airline today.
    pub fn deal_view(&self, me: usize, them: usize, deal: Deal) -> Value {
        let w = self.worth(&self.lookup(), me, them, deal);
        let fair = self.fair(&w);
        let mut v = self.show(me, them, deal, &w, 0.0);
        v["sweeten"] = json!(if w.gain.0 > 3e3 { fair.max(neat((w.gain.0 * 0.2).min(MOST))).max(1e3) } else { 0.0 });
        let ask = neat((w.net().1 - w.net().0) * 0.3);
        v["ask"] = if ask >= 1e3 { json!(ask.min(MOST)) } else { Value::Null };
        v["error"] = json!(self.check_deal(me, them, deal).err().or(if self.offers.iter().any(|o| o.from == me && o.to == them && o.deal == deal) { Some("They're still thinking about it".into()) } else if w.gain.0 + w.gain.1 <= 0.0 { Some(self.pointless(me, them, deal)) } else { None }));
        v
    }
    pub fn pointless(&self, me: usize, them: usize, deal: Deal) -> String {
        match deal {
            Deal::Codeshare => if self.routes.iter().any(|r| r.airline == me && self.routes.iter().any(|s| s.airline == them && (s.a == r.a || s.a == r.b || s.b == r.a || s.b == r.b))) { "No spare seats for each other's passengers right now".into() } else { "Your routes never meet, so there'd be nobody to share".into() },
            Deal::NonCompete => "Neither of you could copy the other's routes right now".into(),
        }
    }
}
