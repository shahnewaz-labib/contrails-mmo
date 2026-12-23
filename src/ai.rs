//! Scripted rivals. They see the game and act through `Game::apply`, exactly
//! like a human or an LLM agent, so swapping one out later touches nothing else.
use crate::sim::*;
use crate::world::*;

pub fn run(g: &mut Game) {
    let day = g.day();
    for i in 0..g.airlines.len() {
        if g.airlines[i].ai && g.airlines[i].think_at <= day {
            g.airlines[i].think_at = day + 3 + g.pick(4) as u32;
            think(g, i);
        }
    }
}

fn say(g: &mut Game, i: usize, lines: &[&str]) {
    let line = lines[g.pick(lines.len())];
    let t = format!("{}: “{line}”", g.airlines[i].name);
    g.post("talk", Some(i), t);
}

fn think(g: &mut Game, i: usize) {
    let me = g.airlines[i].clone();

    if let Some(card) = &me.card {
        // Loyal airlines take the decent option; ruthless ones gamble.
        let decent = g.rand() < 0.25 + 0.6 * me.loyalty;
        let option = match card.id { 3 => usize::from(decent), _ => usize::from(!decent) };
        let _ = g.apply(i, Command::Choose { option });
    }

    offers(g, i);
    fares(g, i);
    wars(g, i);
    diplomacy(g, i);
    auctions(g, i);
    for _ in 0..2 { if !expand(g, i) { break; } }

    // Sell planes nobody needs, pay the bank back when flush.
    for kind in KINDS {
        if g.planes.iter().filter(|p| p.airline == i && p.route.is_none()).count() > 1 {
            let _ = g.apply(i, Command::SellPlane { kind });
        }
    }
    let a = &g.airlines[i];
    if a.debt > 0.0 && a.cash > 45e6 { let _ = g.apply(i, Command::Repay { amount: 10e6 }); }
    if a_broke(g, i) {
        let amount = g.credit(i).min(10e6);
        if amount > 1e6 { let _ = g.apply(i, Command::Borrow { amount }); }
    }
}

fn a_broke(g: &Game, i: usize) -> bool { g.airlines[i].cash < 1e6 }

fn offers(g: &mut Game, i: usize) {
    let list: Vec<Offer> = g.offers.iter().filter(|o| o.to == i).cloned().collect();
    for o in list {
        let trust = g.airlines[o.from].trust;
        let like = g.airlines[i].relation[o.from];
        let score = (trust - 50.0) + like * 0.8 + 12.0 * g.airlines[i].loyalty - 15.0 * g.airlines[i].aggression
            + if o.deal == Deal::Codeshare { 6.0 } else { 0.0 } + (g.rand() - 0.5) * 16.0;
        let accept = score > 0.0;
        let _ = g.apply(i, Command::Respond { offer: o.id, accept });
        if accept { say(g, i, &["Deal. Don't make me regret it.", "To a long and profitable friendship.", "My lawyers love you already."]); }
        else if trust < 45.0 { say(g, i, &["I read the news. Your word is worth nothing.", "Sign with you? After what you did?"]); }
        else { say(g, i, &["Not at this price.", "Come back when you're bigger.", "I don't think I need you."]); }
    }
}

fn fares(g: &mut Game, i: usize) {
    let aggression = g.airlines[i].aggression;
    let mine: Vec<Route> = g.routes.iter().filter(|r| r.airline == i).cloned().collect();
    let day = g.day();
    for r in mine {
        if r.trips == 0.0 { continue; }
        if r.profit < 0.0 && day > r.opened + 90 && g.closed[r.a] <= day && g.closed[r.b] <= day {
            let _ = g.apply(i, Command::CloseRoute { route: r.id });
            continue;
        }
        let low = g.routes.iter().filter(|s| s.airline != i && s.a == r.a && s.b == r.b).map(|s| s.fare).fold(f64::INFINITY, f64::min);
        let mut fare = r.fare;
        if r.load > 0.93 { fare += 0.04; } else if r.load < 0.65 { fare -= 0.04; }
        if low.is_finite() && fare > low && aggression > 0.55 { fare = fare.min(low + 0.05); }
        let fare = fare.clamp(0.75, 1.45);
        if (fare - r.fare).abs() > 0.005 { let _ = g.apply(i, Command::SetFare { route: r.id, fare }); }
    }
}

fn wars(g: &mut Game, i: usize) {
    let day = g.day();
    for w in g.wars.clone() {
        if w.a != i && w.b != i { continue; }
        let foe = if w.a == i { w.b } else { w.a };
        let started = w.ends - 90;
        let hurting = g.airlines[i].cash < 6e6 && g.airlines[i].net < 0.0;
        if day > started + 20 && (hurting || g.rand() < 0.03 * (1.0 - g.airlines[i].aggression)) {
            let _ = g.apply(i, Command::Concede { to: foe });
            say(g, i, &["Fine. Have it. I never liked that route.", "Enjoy it while it lasts.", "This isn't over."]);
        }
    }
    let busy = g.wars.iter().any(|w| w.a == i || w.b == i);
    if busy || day < 90 || g.airlines[i].cash < 20e6 { return; }
    for foe in 0..g.airlines.len() {
        if foe == i || g.airlines[i].relation[foe] > -30.0 || g.shared_pairs(i, foe).is_empty() { continue; }
        if g.rand() < 0.12 * g.airlines[i].aggression && g.apply(i, Command::DeclareWar { on: foe }).is_ok() {
            say(g, i, &["You had this coming.", "I can lose money longer than you can.", "Let's see who blinks."]);
            return;
        }
    }
}

fn diplomacy(g: &mut Game, i: usize) {
    if g.day() < 30 || g.rand() > 0.10 { return; }
    let mut other = g.pick(g.airlines.len() - 1);
    if other >= i { other += 1; }
    if g.airlines[i].relation[other] < -15.0 || g.airlines[other].trust < 45.0 { return; }
    // Aggressive airlines want partners; cautious ones want borders.
    let deal = if g.rand() < 0.4 + 0.3 * g.airlines[i].aggression { Deal::Codeshare } else { Deal::NonCompete };
    let _ = g.apply(i, Command::Propose { to: other, deal });
}

fn auctions(g: &mut Game, i: usize) {
    for a in g.auctions.clone() {
        if a.leader == Some(i) || !wants(g, i, a.airport) { continue; }
        let max = AIRPORTS[a.airport].size * (400e3 + 700e3 * g.airlines[i].aggression) * (0.6 + 0.4 * g.rand());
        let bid = if a.leader.is_some() { a.bid * 1.12 } else { a.bid };
        if bid < max && bid < g.airlines[i].cash * 0.4 {
            let _ = g.apply(i, Command::Bid { airport: AIRPORTS[a.airport].code.into(), amount: bid });
        }
    }
}

/// Is this airport in or next to the network?
fn wants(g: &Game, i: usize, ap: usize) -> bool {
    !g.held.iter().any(|h| h.airline == i && h.airport == ap)
        && g.routes.iter().filter(|r| r.airline == i).flat_map(|r| [r.a, r.b]).chain([g.airlines[i].home]).any(|h| {
            // Is there a good route here that only lacks this slot?
            h != ap && (h == g.airlines[i].home || AIRPORTS[h].size >= 6.0)
                && g.used_slots(h) < g.slots[h]
                && !g.routes.iter().any(|r| r.airline == i && (r.a, r.b) == (h.min(ap), h.max(ap)))
                && KINDS.iter().zip(g.estimates(i, h, ap)).any(|(k, gain)| distance(h, ap) <= k.spec().range && gain > 35e3)
        })
}

/// Make the best investment available. Returns whether anything was bought.
fn expand(g: &mut Game, i: usize) -> bool {
    let me = &g.airlines[i];
    let started = g.day() < 40;
    let reserve = if started { 3e6 } else { 8e6 };
    let home = me.home;
    // Score = payback speed. New routes must touch the network.
    let mut best: Option<(f64, Command, f64)> = None;
    let mut blocked: Option<(f64, usize)> = None;
    let mut hubs: Vec<usize> = vec![home];
    for r in g.routes.iter().filter(|r| r.airline == i) {
        for ap in [r.a, r.b] { if !hubs.contains(&ap) && AIRPORTS[ap].country == AIRPORTS[home].country { hubs.push(ap); } }
    }
    // Once established, build bases at big airports already served.
    if g.routes.iter().filter(|r| r.airline == i).count() >= 4 {
        for r in g.routes.iter().filter(|r| r.airline == i) {
            for ap in [r.a, r.b] { if AIRPORTS[ap].size >= 6.0 && !hubs.contains(&ap) { hubs.push(ap); } }
        }
    }
    // Use any slot won at auction.
    for h in g.held.iter().filter(|h| h.airline == i) { if !hubs.contains(&h.airport) { hubs.push(h.airport); } }
    hubs.truncate(7);
    for &h in &hubs {
        for b in 0..AIRPORTS.len() {
            // Skip pairs too thin to ever pay for a plane.
            if b == h || demand(h, b) * ref_fare(distance(h, b)) < 40e3 { continue; }
            let (x, y) = (h.min(b), h.max(b));
            let mine = g.routes.iter().find(|r| r.airline == i && r.a == x && r.b == y);
            // Give a fresh route time to prove itself.
            if mine.is_some_and(|r| g.day() < r.opened + 25 || r.load < 0.8) { continue; }
            let fee = if mine.is_some() { Ok(0.0) } else { g.check_open(i, x, y) };
            for (kind, gain) in KINDS.into_iter().zip(g.estimates(i, x, y)) {
                if distance(x, y) > kind.spec().range { continue; }
                if gain < 8e3 { continue; }
                let score = gain / (kind.spec().price.min(g.plane_price(i, kind) + 4e6) + 2e6);
                match &fee {
                    Err(e) if e.contains("non-compete") => {
                        let owner = g.routes.iter().find(|r| r.a == x && r.b == y && r.airline != i && g.has_pact(i, r.airline, Deal::NonCompete)).map(|r| r.airline);
                        if let Some(o) = owner { if blocked.is_none_or(|(s, _)| score > s) { blocked = Some((score, o)); } }
                    }
                    Err(_) => {}
                    Ok(fee) => if best.as_ref().is_none_or(|(s, ..)| score > *s) {
                        let cmd = match mine {
                            Some(r) => Command::AddPlane { route: r.id, kind, borrow: false },
                            None => Command::OpenRoute { a: AIRPORTS[x].code.into(), b: AIRPORTS[y].code.into(), kind, borrow: false },
                        };
                        best = Some((score, cmd, fee + g.plane_price(i, kind)));
                    },
                }
            }
        }
    }
    // Temptation: a protected route much better than anything else.
    if let Some((s, owner)) = blocked {
        let alt = best.as_ref().map_or(0.0, |b| b.0);
        if s > alt * 1.3 && g.rand() < 0.10 * (1.0 - g.airlines[i].loyalty) {
            if g.apply(i, Command::BreakDeal { with: owner, deal: Deal::NonCompete }).is_ok() {
                say(g, i, &["Nothing personal. Well, a little.", "Contracts are just opinions.", "You'd have done it to me."]);
                return false;
            }
        }
    }
    let Some((_, cmd, cost)) = best else { return false };
    let short = cost + reserve - g.airlines[i].cash;
    if short > 0.0 {
        let appetite = 0.4 + 0.6 * g.airlines[i].aggression;
        if g.airlines[i].net < 0.0 && !started || short > g.credit(i) * appetite { return false; }
        if g.apply(i, Command::Borrow { amount: short }).is_err() { return false; }
    }
    g.apply(i, cmd).is_ok()
}
