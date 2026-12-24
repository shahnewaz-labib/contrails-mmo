//! The bank. Loans get dearer as you near your limit, a slice falls due every month, and if you go over
//! the limit the bank gives you a month before it comes for your planes.
use crate::growth::MONTH;
use crate::sim::*;
use serde_json::{Value, json};

/// The bank lends this much to anyone, plus a share of what your planes would fetch today.
pub const BASE: f64 = 15e6;
pub const SHARE: f64 = 0.6;
/// Yearly interest with almost no debt, and what the last dollar of credit adds.
pub const LOW: f64 = 0.08;
pub const CLIMB: f64 = 0.17;
/// Share of the debt due each month.
pub const DUE: f64 = 0.02;
/// It calls when the debt passes this much of the limit, and is happy again once it's down to that much.
pub const ALARM: f64 = 1.02;
pub const CALM: f64 = 0.95;
/// Days to get back under the limit, and to climb out of the red.
pub const NOTICE: u32 = 30;
/// What the bank gets for planes it sells in a hurry.
pub const HASTE: f64 = 0.8;
/// Days without new loans after a bankruptcy.
pub const FROZEN: u32 = 120;

/// Yearly interest at a given debt.
pub fn rate(debt: f64, limit: f64) -> f64 { LOW + CLIMB * (debt / limit).clamp(0.0, 1.0).powi(2) }

impl Game {
    pub fn limit(&self, who: usize) -> f64 { BASE + SHARE * self.planes.iter().filter(|p| p.airline == who).map(Self::resale).sum::<f64>() }
    pub fn credit(&self, who: usize) -> f64 {
        if self.airlines[who].frozen > self.day() { return 0.0; }
        (self.limit(who) - self.airlines[who].debt).max(0.0)
    }
    /// What you'd have to repay for the bank to calm down.
    pub fn over(&self, who: usize) -> f64 { (self.airlines[who].debt - CALM * self.limit(who)).max(0.0) }
    /// How much of the limit is used: 1 is all of it.
    pub fn strain(&self, who: usize) -> f64 { self.airlines[who].debt / self.limit(who) }
    /// What another loan would add to the interest bill, per day. It makes the debt you already have dearer too.
    pub fn loan_cost(&self, who: usize, loan: f64) -> f64 {
        let (debt, limit) = (self.airlines[who].debt, self.limit(who));
        ((debt + loan) * rate(debt + loan, limit) - debt * rate(debt, limit)) / 365.0
    }

    /// Monthly payments, and the bank's patience.
    pub fn bank(&mut self) {
        let day = self.day();
        for i in 0..self.airlines.len() {
            if day.is_multiple_of(MONTH) {
                let a = &mut self.airlines[i];
                let due = if a.debt < 1e5 { a.debt } else { a.debt * DUE };
                a.cash -= due;
                a.debt -= due;
            }
            let (used, over) = (self.strain(i), self.over(i));
            let name = self.airlines[i].name.clone();
            match self.airlines[i].called {
                None if used > ALARM => {
                    self.airlines[i].called = Some(day + NOTICE);
                    self.post("bank", Some(i), format!("The bank calls in {name}’s loans: {} to repay in {NOTICE} days.", money(over)));
                }
                Some(_) if used <= CALM => {
                    self.airlines[i].called = None;
                    self.tell(i, "bank", "You're back under your limit. The bank relaxes.".into());
                }
                Some(end) if end <= day => { self.airlines[i].called = None; self.seize(i); }
                _ => {}
            }
        }
    }

    /// The bank sells planes until the debt fits the limit: parked ones first, then from the weakest routes. Never more than half the fleet at once.
    fn seize(&mut self, who: usize) {
        let mut ids: Vec<(f64, u32)> = self.planes.iter().filter(|p| p.airline == who)
            .map(|p| (p.route.and_then(|id| self.routes.iter().find(|r| r.id == id)).map_or(f64::NEG_INFINITY, |r| r.profit), p.id)).collect();
        ids.sort_by(|x, y| x.0.total_cmp(&y.0));
        let (most, mut taken) = (ids.len().div_ceil(2), 0);
        for (_, id) in ids.into_iter().take(most) {
            if self.over(who) <= 0.0 { break; }
            let k = self.planes.iter().position(|p| p.id == id).unwrap();
            let p = self.planes.remove(k);
            let a = &mut self.airlines[who];
            let (got, owed) = (Self::resale(&p) * HASTE, a.debt);
            a.debt = (owed - got).max(0.0);
            a.cash += (got - owed).max(0.0);
            taken += 1;
        }
        self.ground_empty(who);
        Self::bump(&mut self.airlines[who].rep, -8.0, 0.0);
        let t = format!("The bank seizes {taken} plane{} from {} and sells {} cheap.", if taken == 1 { "" } else { "s" }, self.airlines[who].name, if taken == 1 { "it" } else { "them" });
        self.post("bank", Some(who), t);
    }

    /// Close routes with nothing left to fly them.
    fn ground_empty(&mut self, who: usize) {
        let empty: Vec<u32> = self.routes.iter().filter(|r| r.airline == who && !self.planes.iter().any(|p| p.route == Some(r.id))).map(|r| r.id).collect();
        for id in empty { self.drop_route(id); }
    }

    /// Thirty days in the red. Half the routes go, spare planes are sold for the bank, and nobody lends to you for a while.
    /// Only debt the planes left can't carry is forgiven.
    pub fn bankrupt(&mut self, who: usize) {
        let mut ids: Vec<(u32, f64)> = self.routes.iter().filter(|r| r.airline == who).map(|r| (r.id, r.profit)).collect();
        ids.sort_by(|x, y| x.1.total_cmp(&y.1));
        for (id, _) in ids.iter().take(ids.len().div_ceil(2)) { self.drop_route(*id); }
        let raised: f64 = self.planes.iter().filter(|p| p.airline == who && p.route.is_none()).map(|p| Self::resale(p) * HASTE).sum();
        self.planes.retain(|p| p.airline != who || p.route.is_some());
        let (limit, day) = (self.limit(who), self.day());
        let a = &mut self.airlines[who];
        a.debt = (a.debt - a.cash - raised + 5e6).clamp(0.0, limit * 0.9);
        a.cash = 5e6;
        (a.red_days, a.called, a.frozen, a.busts) = (0, None, day + FROZEN, a.busts + 1);
        Self::bump(&mut a.rep, -20.0, 0.0);
        Self::bump(&mut a.trust, -15.0, 0.0);
        let t = format!("{} files for bankruptcy protection. Planes sold, routes gone, still flying.", a.name);
        self.post("world", Some(who), t);
    }

    pub fn bank_view(&self, me: usize) -> Value {
        let (a, day) = (&self.airlines[me], self.day());
        json!({
            "limit": self.limit(me), "rate": rate(a.debt, self.limit(me)), "low": LOW, "climb": CLIMB,
            "due": if a.debt < 1e5 { a.debt } else { a.debt * DUE }, "due_in": MONTH - day % MONTH,
            "called": a.called.map(|d| d.saturating_sub(day)), "over": self.over(me), "frozen": a.frozen.saturating_sub(day),
        })
    }
}
