//! Why a route loses money: the biggest reasons first, what to try, and whether it earns its keep some other way.
use crate::growth::{Cabin, Service};
use crate::sim::*;
use crate::world::*;
use serde_json::{Value, json};

impl Game {
    pub fn insight(&self, look: &Lookup, r: &Route) -> Value {
        let day = self.day();
        let me = r.airline;
        let planes: Vec<&Plane> = look.planes(r.id).iter().map(|&k| &self.planes[k]).collect();
        // Too early to tell, or nothing in the air: there's one plain reason.
        if [r.a, r.b].iter().any(|&ap| self.closed[ap] > day) || planes.iter().all(|p| p.ready > day) || r.trips == 0.0 || day < r.opened + 3 {
            return json!({"reasons": [self.advice(look, r).unwrap_or("No plane is flying it.".into())], "tips": [], "keep": null});
        }
        let km = distance(r.a, r.b);
        let rate = if r.cargo { freight_rate(km) } else { ref_fare(km) };
        let now = self.fare_now(look, r);
        let (unit, seats) = if r.cargo { ("tonnes", "space flies") } else { ("people", "seats fly") };
        let foes: Vec<&Route> = look.on_pair(r.a, r.b).iter().map(|&k| &self.routes[k]).filter(|s| s.rivals(r)).collect();
        let war = foes.iter().find(|f| self.at_war(f.airline, me));
        let name = |i: usize| self.airlines[i].name.as_str();
        let feeds = if r.via > 0.0 { r.feeds * r.linked / r.via } else { 0.0 };
        let changing = r.linked / (r.pax + r.linked).max(1.0);

        // What each thing costs a day, so the worst comes first.
        let mut why: Vec<(f64, String)> = vec![];
        if war.is_none() && let Some(w) = self.wars.iter().find(|w| w.hit.contains(&r.id)) {
            why.push((self.undercut(r.id), format!("{} is undercutting you here with cheap connections. It wants your slot at {}.", name(w.a), w.demand.map_or("an airport", |d| AIRPORTS[d].code))));
        }
        if let Some(f) = war {
            let lost = r.pax * rate * (r.fare - now).max(0.0);
            why.push((lost, format!("Your fare war with {} holds tickets at ${:.0}. At your own price you'd take about {} a day more.", name(f.airline), rate * now, money(lost))));
        }
        let fuel = self.fuel_for(me);
        if fuel > 1.08 {
            let bill: f64 = planes.iter().filter(|p| p.ready <= day).map(|p| self.plane_cost(me, p.kind, km, p.fuel, p.tanks)).sum();
            let normal: f64 = planes.iter().filter(|p| p.ready <= day).map(|p| self.plane_cost_at(me, p.kind, km, p.fuel, p.tanks, 1.0)).sum();
            why.push((bill - normal, format!("Fuel costs {:.0}% more than normal, which adds {} a day here.", (fuel - 1.0) * 100.0, money(bill - normal))));
        }
        if r.load < 0.75 {
            let cost: f64 = planes.iter().map(|p| self.plane_cost(me, p.kind, km, p.fuel, p.tanks)).sum();
            why.push((cost * (1.0 - r.load), format!("{:.0}% of the {seats} empty. About {:.0} {unit} a day want this trip, on all airlines together, and you have room for {:.0}.", (1.0 - r.load) * 100.0, self.market(r.a, r.b, r.cargo), r.seats)));
        }
        if war.is_none() && r.fare < 0.95 {
            why.push((r.pax * rate * (1.0 - r.fare), format!("You charge ${:.0}. The usual price for this distance is ${rate:.0}.", rate * r.fare)));
        }
        if let Some((f, price)) = foes.iter().map(|f| (f, self.fare_now(look, f))).filter(|x| war.is_none() && x.1 < now * 0.9).min_by(|x, y| x.1.total_cmp(&y.1)) {
            let fair = self.market(r.a, r.b, r.cargo) / (foes.len() + 1) as f64;
            why.push(((fair - r.pax).max(0.0).min(r.seats) * rate * 0.3, format!("{} sells the same trip for ${:.0}. You ask ${:.0}.", name(f.airline), rate * price, rate * now)));
        }
        let extra = r.seats * (r.service.cost() - Service::Basic.cost());
        if !r.cargo && r.service != Service::Basic && extra > 500.0 {
            why.push((extra, format!("{} cabin service costs {} a day more than Basic.", if r.service == Service::Premium { "Premium" } else { "Comfort" }, money(extra))));
        }
        if r.office > 1e3 {
            let tail = if r.profit + r.office > 0.0 { " Without that, it would make money." } else { "" };
            why.push((r.office * 0.6, format!("It pays {} a day towards head office, which grows with your network.{tail}", money(r.office))));
        }
        if why.is_empty() { why.push((0.0, "The plane costs more to run than the tickets bring in.".into())); }
        why.sort_by(|x, y| y.0.total_cmp(&x.0));

        let mut tips: Vec<String> = vec![];
        if let Some(f) = war {
            let left = self.wars.iter().find(|w| (w.a, w.b) == (me, f.airline) || (w.b, w.a) == (me, f.airline)).map_or(0, |w| w.ends.saturating_sub(day));
            tips.push(format!("Sit out the war. It ends within {left} days."));
        }
        // Selling too cheap costs more than a few empty seats, so price comes first.
        let cheap = war.is_none() && r.fare < 0.95;
        if cheap { tips.push(format!("Raise the fare to the usual ${rate:.0}.")); }
        if r.load < 0.75 {
            if war.is_none() && !cheap { tips.push("Lower the fare to fill it.".into()); }
            tips.push(if planes.len() > 1 { format!("Move one of its {} planes to a busier route.", planes.len()) } else { "Try a smaller plane.".into() });
        } else if r.load > 0.9 {
            // Full of people changing planes: locals would only take their seats.
            if !cheap && r.fare < 1.5 && changing < 0.5 && war.is_none() { tips.push(format!("It's nearly full, so try a higher fare, around ${:.0}.", rate * (r.fare + 0.1))); }
            if !r.cargo && r.service != Service::Basic { tips.push(format!("Switch to Basic service. It's full anyway, and saves about {} a day.", money(extra))); }
            if r.via > r.linked * 1.02 && planes.iter().any(|p| p.cabin != Cabin::Dense) { tips.push("Fit a packed cabin. More people want to change planes here than you have seats for.".into()); }
        }
        let keep = (feeds > 1e3 && feeds + r.profit > 0.0).then(|| format!("It may still be worth keeping: people changing planes here pay about {} a day on your other routes.", money(feeds)));
        if tips.is_empty() && keep.is_none() { tips.push(if fuel > 1.25 { "Wait for fuel to get cheaper, or close it. You keep the plane.".into() } else { "Close it, or give the plane a better route. You keep the plane.".into() }); }
        json!({"reasons": why.into_iter().take(3).map(|w| w.1).collect::<Vec<_>>(), "tips": tips.into_iter().take(2).collect::<Vec<_>>(), "keep": keep})
    }
}
