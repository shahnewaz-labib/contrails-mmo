//! Where one plane would earn most: routes you fly already, and new ones from every hub.
use crate::sim::*;
use crate::world::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

impl Game {
    /// `routes` holds the best few that pay, best first, with every hub that has one in it.
    /// `hubs` says how each hub does for this plane, so a missing hub is never a mystery.
    /// A plane in the air is only offered your other routes, and `profit` is what the move adds.
    pub fn fits(&self, who: usize, plane: u32) -> Option<Value> {
        let k = self.planes.iter().position(|p| p.id == plane && p.airline == who)?;
        let p = &self.planes[k];
        let (kind, cargo, reach) = (p.kind, p.kind.cargo(), p.range());
        let spot = KINDS.iter().position(|&x| x == kind)?;
        let from = p.route.and_then(|id| self.routes.iter().find(|r| r.id == id));
        if from.is_some_and(|r| self.planes.iter().filter(|p| p.route == Some(r.id)).count() < 2) {
            return Some(json!({"plane": plane, "only": true, "routes": [], "hubs": []}));
        }
        // Judge a flying plane as if it were parked, then take off what it adds where it is.
        let parked;
        let g = if from.is_some() { let mut c = self.clone(); c.planes[k].route = None; parked = c; &parked } else { self };
        let look = g.lookup();
        let worth = |a: usize, b: usize| g.estimates_in(&look, who, a, b, cargo, None)[spot].profit;
        let stay = from.map_or(0.0, |r| worth(r.a, r.b));

        let mut found: BTreeMap<(usize, usize), (f64, Value)> = BTreeMap::new();
        let mut hubs = vec![];
        for h in &g.airlines[who].hubs {
            let mut best: Option<(f64, (usize, usize))> = None;
            for other in 0..AIRPORTS.len() {
                let (a, b) = (h.airport.min(other), h.airport.max(other));
                let km = distance(a, b);
                if a == b || km > reach { continue; }
                let mine = g.routes.iter().find(|r| r.airline == who && r.same(a, b, cargo));
                if from.is_some() && mine.is_none_or(|r| Some(r.id) == p.route) { continue; }
                let fee = if mine.is_some() { 0.0 } else if let Ok(fee) = g.check_open_in(&look, who, a, b, cargo) { fee } else { continue };
                let gain = match found.get(&(a, b)) { Some(f) => f.0, None => worth(a, b) - stay };
                if best.is_none_or(|x| gain > x.0) { best = Some((gain, (a, b))); }
                found.entry((a, b)).or_insert_with(|| (gain, json!({"a": a, "b": b, "hub": h.airport, "cargo": cargo, "route": mine.map(|r| r.id), "kind": kind, "profit": gain, "cost": fee, "load": mine.map(|r| r.load),
                    "rivals": g.routes.iter().filter(|r| r.airline != who && r.same(a, b, cargo)).count()})));
            }
            hubs.push((h.airport, best));
        }
        let pays = |x: f64| x >= 1e3;
        let mut list: Vec<_> = found.iter().filter(|f| pays(f.1.0)).collect();
        list.sort_by(|x, y| y.1.0.total_cmp(&x.1.0));
        let routes: Vec<&Value> = list.iter().enumerate().filter(|(i, f)| *i < 6 || hubs.iter().any(|h| h.1.is_some_and(|b| b.1 == *f.0))).map(|(_, f)| &f.1.1).collect();
        Some(json!({"plane": plane, "only": false, "routes": routes,
            "hubs": hubs.iter().map(|&(hub, best)| json!({"hub": hub, "pays": best.is_some_and(|b| pays(b.0)), "best": best.map(|b| b.0), "to": best.map(|(_, (a, b))| a + b - hub)})).collect::<Vec<_>>()}))
    }
}
