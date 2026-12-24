//! Slots change hands: buying one, selling one, and squeezing someone until they give one up.
//! Nobody is ever forced. The owner can always say no and live with what it costs.
use crate::sim::*;
use crate::world::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Days to answer, and how long a refusal stands.
pub const ANSWER: u32 = 12;
pub const SULK: u32 = 25;

/// An offer to move one slot from `owner` to `buyer` for `pay`. `turn` is who has to answer.
#[derive(Serialize, Deserialize, Clone)]
pub struct SlotAsk { pub id: u32, pub buyer: usize, pub owner: usize, pub airport: usize, pub pay: f64, pub expires: u32, pub turn: usize,
    /// The owner's price. It can only be taken or left.
    pub last: bool,
}
/// A refusal, remembered so nobody nags.
#[derive(Serialize, Deserialize, Clone)]
pub struct Refusal { pub buyer: usize, pub owner: usize, pub airport: usize, pub until: u32 }

/// The attacker pays this share of what a squeeze costs the other side on routes it only undercuts.
pub const DUMP: f64 = 0.5;

/// Prices people would say out loud.
pub fn round_price(v: f64) -> f64 { let step = if v >= 20e6 { 1e6 } else if v >= 2e6 { 5e5 } else { 1e5 }; (v / step).round() * step }

impl Game {
    /// What `owner` would give up here: a slot it holds unused, or else its least useful route.
    /// `Some(None)` is an unused slot.
    pub fn spare_slot(&self, owner: usize, ap: usize) -> Option<Option<&Route>> {
        if self.hub(owner, ap).is_some() { return None; }
        if self.held.iter().any(|h| h.airline == owner && h.airport == ap) { return Some(None); }
        self.routes.iter().filter(|r| r.airline == owner && (r.a == ap || r.b == ap)).min_by(|x, y| x.profit.total_cmp(&y.profit).then(x.id.cmp(&y.id))).map(Some)
    }

    /// Routes of `on` that `who` could undercut with connections through its own hub: it flies to both ends, but not the pair itself.
    /// The three that hurt most.
    pub fn reach(&self, who: usize, on: usize) -> Vec<u32> {
        let look = self.lookup();
        let mut list: Vec<(f64, u32)> = look.routes_of(on).iter().map(|&i| &self.routes[i])
            .filter(|r| !r.cargo && r.pax > 0.0 && look.touching(who, r.a) > 0 && look.touching(who, r.b) > 0 && !look.on_pair(r.a, r.b).iter().any(|&k| self.routes[k].airline == who && !self.routes[k].cargo))
            .map(|r| (self.undercut(r.id), r.id)).filter(|x| x.0 > 1e3).collect();
        list.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
        list.into_iter().take(3).map(|x| x.1).collect()
    }
    /// What holding a route down to fare war prices takes from it, dollars a day.
    pub fn undercut(&self, id: u32) -> f64 {
        self.routes.iter().find(|r| r.id == id).map_or(0.0, |r| r.pax * ref_fare(distance(r.a, r.b)) * (r.fare - WAR_FARE).max(0.0))
    }
    /// What a squeeze would cost each side a day: (them, you), and the routes undercut.
    pub fn squeeze_cost(&self, who: usize, on: usize) -> (f64, f64, Vec<u32>) {
        let hit = self.reach(who, on);
        let dumped: f64 = hit.iter().map(|&id| self.undercut(id)).sum();
        let shared = self.shared_pairs(who, on);
        let on_shared = |x: usize| self.routes.iter().filter(|r| r.airline == x && !r.cargo && shared.contains(&(r.a, r.b))).map(|r| self.undercut(r.id)).sum::<f64>();
        (dumped + on_shared(on), dumped * DUMP + on_shared(who), hit)
    }

    /// How many days of pressure `owner` has been under from `buyer`'s fare war over this airport.
    pub fn squeezed(&self, owner: usize, buyer: usize, ap: usize) -> Option<u32> {
        self.wars.iter().find(|w| (w.a, w.b, w.demand) == (buyer, owner, Some(ap))).map(|w| (self.day() + WAR_DAYS).saturating_sub(w.ends))
    }

    /// The least a scripted owner would take, and why.
    pub fn slot_price(&self, owner: usize, buyer: usize, ap: usize) -> Option<(f64, Vec<String>)> {
        let spare = self.spare_slot(owner, ap)?;
        let me = &self.airlines[owner];
        let mut why = vec![];
        let earns = spare.map_or(0.0, |r| r.profit.max(0.0));
        if spare.is_none() { why.push("They aren't using it".into()); }
        else if earns < 5e3 { why.push("Their route earns next to nothing".into()); }
        else { why.push(format!("Their route earns {} a day", money(earns))); }
        let mut price = AIRPORTS[ap].size * 600e3 + earns * 140.0;
        let liking = me.relation[buyer];
        price *= (1.0 - liking / 160.0) * (1.0 + 0.25 * me.aggression);
        if liking > 25.0 { why.push("They like you".into()); } else if liking < -20.0 { why.push("They can't stand you".into()); }
        if me.called.is_some() || me.cash < 5e6 && me.net < 0.0 { price *= 0.6; why.push("They badly need cash".into()); }
        else if self.strain(owner) > 0.7 { price *= 0.8; why.push("They're deep in debt".into()); }
        if let Some(days) = self.squeezed(owner, buyer, ap) {
            price *= 1.0 - 0.6 * (days as f64 / 60.0).min(1.0) * (1.2 - me.aggression).min(1.0);
            if days >= 10 { why.push("Your fare war is wearing them down".into()); }
        }
        Some((round_price(price.max(2e5)), why))
    }

    /// What a slot here is worth to `who`: the best route it can't start without one.
    pub fn slot_worth(&self, look: &Lookup, who: usize, ap: usize) -> f64 {
        if self.hub(who, ap).is_some() || self.held.iter().any(|h| h.airline == who && h.airport == ap) { return 0.0; }
        let best = self.airlines[who].hubs.iter().map(|h| h.airport)
            .filter(|&h| h != ap && self.barred(who, h, ap).is_none() && !look.on_pair(h, ap).iter().any(|&i| self.routes[i].airline == who && !self.routes[i].cargo))
            .flat_map(|h| KINDS.into_iter().zip(self.estimates_in(look, who, h, ap, false, None)).filter(move |(k, _)| self.check_kind_in(look, who, *k, distance(h, ap)).is_ok()).map(|(_, e)| e.profit))
            .fold(0.0, f64::max);
        best.max(0.0) * 110.0
    }

    pub fn sulking(&self, buyer: usize, owner: usize, ap: usize) -> bool { self.refusals.iter().any(|r| (r.buyer, r.owner, r.airport) == (buyer, owner, ap)) }

    fn check_trade(&self, buyer: usize, owner: usize, ap: usize) -> Result<(), String> {
        if buyer == owner || buyer.max(owner) >= self.airlines.len() { return Err("No such rival".into()); }
        if self.hub(buyer, ap).is_some() { return Err(format!("{} own the terminal at {} and need no slots there", self.airlines[buyer].name, AIRPORTS[ap].code)); }
        if self.hub(owner, ap).is_some() { return Err(format!("{} own the terminal there. It has no slots to give", self.airlines[owner].name)); }
        if self.spare_slot(owner, ap).is_none() { return Err(format!("{} have no slot at {}", self.airlines[owner].name, AIRPORTS[ap].code)); }
        Ok(())
    }

    /// Make an offer. The buyer asks, or the owner names a price.
    pub fn ask_slot(&mut self, who: usize, buyer: usize, owner: usize, ap: usize, pay: f64) -> Result<(), String> {
        self.check_trade(buyer, owner, ap)?;
        if !pay.is_finite() || pay < 0.0 { return Err("That's not a price".into()); }
        if who == buyer {
            self.afford(buyer, pay)?;
            if self.slot_asks.iter().any(|a| (a.buyer, a.owner, a.airport) == (buyer, owner, ap)) { return Err("You're already talking about it".into()); }
            if self.sulking(buyer, owner, ap) { return Err("They just said no. Give it a few weeks, or give them a reason".into()); }
        } else { self.slot_asks.retain(|a| (a.buyer, a.owner, a.airport) != (buyer, owner, ap)); }
        let (id, expires) = (self.id(), self.day() + ANSWER);
        self.slot_asks.push(SlotAsk { id, buyer, owner, airport: ap, pay, expires, turn: buyer + owner - who, last: who == owner });
        Ok(())
    }

    /// The owner answers an offer with a price of its own.
    pub fn price_slot(&mut self, who: usize, id: u32, pay: f64) -> Result<(), String> {
        let a = self.slot_asks.iter().find(|a| a.id == id && a.turn == who).cloned().ok_or("That offer is gone")?;
        if a.last { return Err("That's their price. Take it or leave it".into()); }
        self.ask_slot(who, a.buyer, a.owner, a.airport, pay)
    }

    pub fn answer_slot(&mut self, who: usize, id: u32, accept: bool) -> Result<(), String> {
        let a = self.slot_asks.iter().find(|a| a.id == id && a.turn == who).cloned().ok_or("That offer is gone")?;
        let (ap, buyer, owner) = (AIRPORTS[a.airport].code, self.airlines[a.buyer].name.clone(), self.airlines[a.owner].name.clone());
        if accept {
            self.check_trade(a.buyer, a.owner, a.airport)?;
            if a.pay > self.airlines[a.buyer].cash { return Err(if who == a.buyer { format!("You're {} short", money(a.pay - self.airlines[a.buyer].cash)) } else { format!("{buyer} can't pay that any more") }); }
        }
        self.slot_asks.retain(|x| x.id != id);
        if !accept {
            self.refusals.retain(|r| (r.buyer, r.owner, r.airport) != (a.buyer, a.owner, a.airport));
            self.refusals.push(Refusal { buyer: a.buyer, owner: a.owner, airport: a.airport, until: self.day() + SULK });
            self.relate(a.buyer, a.owner, -3.0);
            let t = if who == a.owner { format!("{owner} won't sell you a slot at {ap}.") } else { format!("{buyer} won't pay your price for a slot at {ap}.") };
            self.tell(a.buyer + a.owner - who, "slot", t);
            return Ok(());
        }
        self.airlines[a.buyer].cash -= a.pay;
        self.airlines[a.owner].cash += a.pay;
        let ended = self.squeezed(a.owner, a.buyer, a.airport).is_some();
        self.hand_over(a.owner, a.buyer, a.airport);
        if ended { self.end_war(a.buyer, a.owner); } else { self.relate(a.buyer, a.owner, 4.0); }
        let t = format!("{owner} sells a slot at {ap} to {buyer} for {}{}.", money(a.pay), if ended { ", and their fare war is over" } else { "" });
        self.post("slot", Some(a.owner), t);
        Ok(())
    }

    /// Move one slot. The owner's least useful route there closes, and the buyer has 60 days to use what it got.
    pub fn hand_over(&mut self, owner: usize, buyer: usize, ap: usize) -> bool {
        let Some(spare) = self.spare_slot(owner, ap).map(|r| r.map(|r| r.id)) else { return false };
        match spare {
            Some(id) => self.drop_route_keeping(id, Some(ap)),
            None => { let k = self.held.iter().position(|h| h.airline == owner && h.airport == ap).unwrap(); self.held.remove(k); }
        }
        let expires = self.day() + HOLD;
        self.held.push(Held { airport: ap, airline: buyer, expires });
        self.slot_asks.retain(|a| (a.owner, a.airport) != (owner, ap) && (a.buyer, a.airport) != (buyer, ap));
        true
    }

    /// Drop offers nobody answered, and any that no longer make sense.
    pub fn expire_slots(&mut self) {
        let day = self.day();
        let gone: Vec<SlotAsk> = self.slot_asks.iter().filter(|a| a.expires <= day || self.check_trade(a.buyer, a.owner, a.airport).is_err()).cloned().collect();
        for a in &gone { self.refusals.push(Refusal { buyer: a.buyer, owner: a.owner, airport: a.airport, until: day + SULK }); }
        self.slot_asks.retain(|a| !gone.iter().any(|g| g.id == a.id));
        self.refusals.retain(|r| r.until > day);
    }

    // ---- view -----------------------------------------------------------------

    /// The route that closes if `owner` lets go of a slot here.
    fn losing(&self, owner: usize, ap: usize) -> Value {
        match self.spare_slot(owner, ap) { Some(Some(r)) => json!({"id": r.id, "a": r.a, "b": r.b, "cargo": r.cargo, "profit": r.profit}), _ => Value::Null }
    }
    pub fn slot_asks_view(&self, me: usize) -> Vec<Value> {
        self.slot_asks.iter().filter(|a| a.buyer == me || a.owner == me).map(|a| json!({
            "id": a.id, "with": a.buyer + a.owner - me, "selling": a.owner == me, "airport": a.airport, "pay": a.pay, "left": a.expires.saturating_sub(self.day()), "yours": a.turn == me, "last": a.last,
            // Rivals' books are private.
            "route": if a.owner == me { self.losing(me, a.airport) } else { Value::Null }, "peace": self.squeezed(a.owner, a.buyer, a.airport).is_some(),
        })).collect()
    }
    /// Who holds slots at an airport, and what it would take to get one.
    pub fn slots_view(&self, me: usize, ap: usize) -> Value {
        let worth = self.slot_worth(&self.lookup(), me, ap);
        json!({"airport": ap, "worth": round_price(worth), "owners": (0..self.airlines.len()).filter(|&i| i != me).filter_map(|i| {
            let spare = self.spare_slot(i, ap)?;
            let (price, why) = self.slot_price(i, me, ap)?;
            let person = !self.airlines[i].ai;
            let (them, you, hit) = self.squeeze_cost(me, i);
            let squeeze = json!({"them": them, "you": you, "routes": hit});
            Some(json!({
                "airline": i, "route": spare.map(|r| json!([r.a, r.b])),
                // People set their own price.
                "price": if person { Value::Null } else { json!(price) }, "why": if person { vec![] } else { why },
                "shared": self.shared_pairs(me, i).len(), "war": self.at_war(me, i), "truce": self.truce(me, i), "squeezed": self.squeezed(i, me, ap),
                "deals": self.pacts.iter().any(|p| (p.a, p.b) == (me, i) || (p.a, p.b) == (i, me)),
                "squeeze": squeeze,
                "talking": self.slot_asks.iter().any(|a| (a.buyer, a.owner, a.airport) == (me, i, ap)), "sulking": self.sulking(me, i, ap),
            }))
        }).collect::<Vec<_>>()})
    }
}
