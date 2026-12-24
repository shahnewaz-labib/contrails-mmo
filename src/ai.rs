//! Scripted rivals. They see the game and act through `Game::apply`, exactly
//! like a human or an LLM agent, so swapping one out later touches nothing else.
use crate::deals::*;
use crate::growth::*;
use crate::sim::*;
use crate::slots::round_price;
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
    slots(g, i);
    invest(g, i);
    for _ in 0..if g.day() < 40 { 2 } else { 1 } { if !expand(g, i) { break; } }

    // Sell planes nobody needs, pay the bank back when flush.
    for kind in KINDS {
        if g.planes.iter().filter(|p| p.airline == i && p.route.is_none()).count() > 1 {
            let _ = g.apply(i, Command::SellPlane { kind, plane: None });
        }
    }
    // Careful ones pay early. Bold ones wait until the bank gets nervous.
    let (cash, debt, nervous) = (g.airlines[i].cash, g.airlines[i].debt, !gambler(g, i) && g.strain(i) > 0.35 + 0.5 * g.airlines[i].aggression);
    if debt > 0.0 && (cash > if gambler(g, i) { 90e6 } else { 45e6 } || cash > 14e6 && nervous) { let _ = g.apply(i, Command::Repay { amount: (cash - 12e6).min(if nervous { 40e6 } else { 10e6 }) }); }
    if g.airlines[i].called.is_some() { called(g, i); }
    if a_broke(g, i) {
        let amount = g.credit(i).min(10e6);
        if amount > 1e6 { let _ = g.apply(i, Command::Borrow { amount }); }
    }
}

/// The boldest airlines run on borrowed money and hope.
fn gambler(g: &Game, i: usize) -> bool { g.airlines[i].aggression > 0.7 }

/// Over the limit: pay with whatever is at hand, then shrink.
fn called(g: &mut Game, i: usize) {
    let over = |g: &Game| g.over(i);
    for _ in 0..4 {
        let pay = (g.airlines[i].cash - 2e6).min(over(g) + 1e6);
        if pay > 0.0 { let _ = g.apply(i, Command::Repay { amount: pay }); }
        if over(g) <= 0.0 { return; }
        if let Some(kind) = KINDS.into_iter().find(|&k| g.planes.iter().any(|p| p.airline == i && p.kind == k && p.route.is_none() && p.ready <= g.day())) {
            let _ = g.apply(i, Command::SellPlane { kind, plane: None });
            continue;
        }
        let worst = g.routes.iter().filter(|r| r.airline == i).min_by(|x, y| x.profit.total_cmp(&y.profit)).map(|r| r.id);
        let Some(route) = worst else { return };
        let _ = g.apply(i, Command::CloseRoute { route });
    }
}

fn a_broke(g: &Game, i: usize) -> bool { g.airlines[i].cash < 1e6 }

/// Answer offers on what they're worth, and name a price when the price is the only problem.
fn offers(g: &mut Game, i: usize) {
    for o in g.offers.iter().filter(|o| o.to == i).cloned().collect::<Vec<_>>() {
        let w = g.worth_of(&g.lookup(), &o);
        let (score, why) = g.verdict(i, o.from, &w, o.pay);
        if score > 0.0 && g.apply(i, Command::Respond { offer: o.id, accept: true }).is_ok() {
            say(g, i, &["Deal. Don't make me regret it.", "To a long and profitable friendship.", "My lawyers love you already."]);
            continue;
        }
        // Would money fix it, and could they afford that?
        let pay = neat(o.pay + 1.25 * -score + 1e3);
        if !o.counter && score > -1e8 && g.verdict(i, o.from, &w, pay).0 > 0.0 && pay < 0.7 * w.net().1 {
            if g.apply(i, Command::Counter { offer: o.id, pay, free: false }).is_ok() { say(g, i, &["Make it worth our while.", "Close. Add some money.", "Nearly. Our accountants want more."]); }
            continue;
        }
        let _ = g.apply(i, Command::Respond { offer: o.id, accept: false });
        say(g, i, &[&why]);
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
        let low = g.routes.iter().filter(|s| s.rivals(&r)).map(|s| s.fare).fold(f64::INFINITY, f64::min);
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
        let started = w.ends.saturating_sub(WAR_DAYS);
        let hurting = g.airlines[i].cash < 6e6 && g.airlines[i].net < 0.0;
        if day > started + 20 && (hurting || g.rand() < 0.03 * (1.0 - g.airlines[i].aggression)) {
            let _ = g.apply(i, Command::Concede { to: foe });
            say(g, i, &["Fine. Have it. I never liked that route.", "Enjoy it while it lasts.", "This isn't over."]);
            continue;
        }
        // They want a slot. Sell it before it costs more than it's worth.
        if let Some(ap) = w.demand.filter(|_| w.b == i && day > started + 15) && !g.slot_asks.iter().any(|a| a.owner == i && a.buyer == foe) && !g.sulking(foe, i, ap) && g.rand() < 0.3
            && let Some((price, _)) = g.slot_price(i, foe, ap) && g.apply(i, Command::SellSlot { to: foe, airport: AIRPORTS[ap].code.into(), pay: price }).is_ok() {
            say(g, i, &["Enough. Here's our price. Then leave us alone.", "You can have it. You can't have it free."]);
        }
    }
    let busy = g.wars.iter().any(|w| w.a == i || w.b == i);
    if busy || day < 90 || g.airlines[i].cash < 20e6 { return; }
    for foe in 0..g.airlines.len() {
        if foe == i || g.airlines[i].relation[foe] > -30.0 || g.shared_pairs(i, foe).is_empty() { continue; }
        if g.rand() < 0.12 * g.airlines[i].aggression && g.apply(i, Command::DeclareWar { on: foe, demand: None }).is_ok() {
            say(g, i, &["You had this coming.", "I can lose money longer than you can.", "Let's see who blinks."]);
            return;
        }
    }
}

/// Look for the airline worth having a deal with, and offer one both would want.
fn diplomacy(g: &mut Game, i: usize) {
    if g.day() < 30 || g.offers.iter().any(|o| o.from == i) || g.rand() > 0.25 { return; }
    let look = g.lookup();
    let mut best: Option<(f64, usize, Deal, f64)> = None;
    for other in 0..g.airlines.len() {
        // Two offers at a time is plenty for anyone.
        if other == i || g.airlines[other].trust < 45.0 || g.offers.iter().filter(|o| o.to == other).count() > 1 { continue; }
        for deal in [Deal::Codeshare, Deal::NonCompete] {
            if g.check_deal(i, other, deal).is_err() || g.snubs.iter().any(|s| s.deal == deal && (s.from, s.to) == (i, other)) { continue; }
            let w = g.worth(&look, i, other, deal);
            let (mine, theirs) = w.net();
            if mine + theirs < 3e3 { continue; }
            // Pay them if they'd need persuading. Ask for a cut if they get far more out of it.
            let pay = if theirs < 4e3 { neat(5e3 - theirs) } else if theirs > 2.0 * mine.max(1.0) { -neat((theirs - mine) * 0.3 * (0.5 + g.airlines[i].aggression)) } else { 0.0 };
            let score = g.verdict(i, other, &w, -pay).0;
            if score > 2e3 && best.as_ref().is_none_or(|b| score > b.0) { best = Some((score, other, deal, pay)); }
        }
    }
    if let Some((_, to, deal, pay)) = best { let _ = g.apply(i, Command::Propose { to, deal, pay }); }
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
    let look = g.lookup();
    g.hub(i, ap).is_none() && !g.held.iter().any(|h| h.airline == i && h.airport == ap)
        && g.airlines[i].hubs.iter().map(|h| h.airport).any(|h| {
            // Is there a good route here that only lacks this slot?
            h != ap && !g.routes.iter().any(|r| r.airline == i && (r.a, r.b) == (h.min(ap), h.max(ap)))
                && KINDS.iter().zip(g.estimates_in(&look, i, h, ap, false, None)).any(|(&k, e)| e.profit > 25e3 && g.check_kind_in(&look, i, k, distance(h, ap)).is_ok())
        })
}

/// Research, hubs, contracts and upgrades.
fn invest(g: &mut Game, i: usize) {
    for c in g.airlines[i].contracts.clone().iter().filter(|c| c.ends.is_none()) { let _ = g.apply(i, Command::Contract { id: c.id, accept: true }); }
    let cash = g.airlines[i].cash;
    let topics: Vec<usize> = (0..TOPICS.len()).filter(|&t| g.check_research(i, t).is_ok_and(|c| c * 2.5 + 8e6 < cash)).collect();
    if !topics.is_empty() { let topic = topics[g.pick(topics.len())]; let _ = g.apply(i, Command::Research { topic }); }
    if g.hub_cost(i).is_some_and(|c| c * 1.15 + 10e6 < g.airlines[i].cash) {
        let mut best: Vec<usize> = g.routes.iter().filter(|r| r.airline == i).flat_map(|r| [r.a, r.b]).filter(|&ap| g.check_hub(i, ap).is_ok()).collect();
        best.sort_by(|&x, &y| AIRPORTS[y].size.total_cmp(&AIRPORTS[x].size).then(x.cmp(&y)));
        if let Some(&ap) = best.first() { let _ = g.apply(i, Command::OpenHub { airport: AIRPORTS[ap].code.into() }); }
    }
    for h in g.airlines[i].hubs.clone() {
        if HUB_LEVELS.get(h.level + 1).is_some_and(|l| l.2 * 1.6 + 15e6 < g.airlines[i].cash) { let _ = g.apply(i, Command::UpgradeHub { airport: AIRPORTS[h.airport].code.into() }); }
    }
    if g.airlines[i].cash > 90e6 {
        let planes: Vec<u32> = g.planes.iter().filter(|p| p.airline == i && p.fuel < 2).take(5).map(|p| p.id).collect();
        if !planes.is_empty() { let _ = g.apply(i, Command::Upgrade { planes, what: Upgrade::Fuel }); }
    }
}

/// Make the best investment available. Returns whether anything was bought.
fn expand(g: &mut Game, i: usize) -> bool {
    let me = &g.airlines[i];
    let started = g.day() < 40;
    let reserve = if started { 3e6 } else { 8e6 };
    // Score = payback speed. New routes must touch the network.
    let mut best: Option<(f64, Command, f64)> = None;
    let mut blocked: Option<(f64, usize)> = None;
    // Nothing changes until the purchase at the end.
    let look = g.lookup();
    let hubs: Vec<usize> = me.hubs.iter().map(|h| h.airport).collect();
    // Loyal airlines pamper passengers; aggressive ones pack them in.
    let service = if me.loyalty > 0.7 { Service::Premium } else if me.aggression > 0.7 { Service::Basic } else { Service::Comfort };
    for &h in &hubs {
        for b in 0..AIRPORTS.len() {
            // Skip pairs too thin to ever pay for a plane.
            if b == h || demand(h, b) * ref_fare(distance(h, b)) < 20e3 { continue; }
            let (x, y) = (h.min(b), h.max(b));
            for cargo in [false, true] {
                if cargo && g.stage(i) < 3 { continue; }
                let mine = look.routes_of(i).iter().map(|&k| &g.routes[k]).find(|r| r.same(x, y, cargo));
                // Give a fresh route time to prove itself.
                if mine.is_some_and(|r| g.day() < r.opened + 25 || r.load < 0.8) { continue; }
                let fee = if mine.is_some() { Ok(0.0) } else { g.check_open_in(&look, i, x, y, cargo) };
                let km = distance(x, y);
                for (kind, e) in KINDS.into_iter().zip(g.estimates_in(&look, i, x, y, cargo, None)) {
                    if e.profit < 5e3 || g.check_kind_in(&look, i, kind, km).is_err() { continue; }
                    let price = g.plane_price_in(&look, i, kind, km);
                    let score = e.profit / (kind.spec().price.min(price + 4e6) + 2e6);
                    match &fee {
                        Err(e) if e.contains("non-compete") => {
                            let owner = g.barred(i, x, y);
                            if let Some(o) = owner && blocked.is_none_or(|(s, _)| score > s) { blocked = Some((score, o)); }
                        }
                        Err(_) => {}
                        Ok(fee) => if best.as_ref().is_none_or(|(s, ..)| score > *s) {
                            let cmd = match mine {
                                Some(r) => Command::AddPlane { route: r.id, kind, borrow: false },
                                None => Command::OpenRoute { a: AIRPORTS[x].code.into(), b: AIRPORTS[y].code.into(), kind, borrow: false, fare: None, service },
                            };
                            best = Some((score, cmd, fee + price));
                        },
                    }
                }
            }
        }
    }
    // Temptation: a protected route much better than anything else.
    if let Some((s, owner)) = blocked {
        let alt = best.as_ref().map_or(0.0, |b| b.0);
        if s > alt * 1.5 && g.rand() < 0.04 * (1.0 - g.airlines[i].loyalty) {
            if g.apply(i, Command::BreakDeal { with: owner, deal: Deal::NonCompete }).is_ok() {
                say(g, i, &["Nothing personal. Well, a little.", "Contracts are just opinions.", "You'd have done it to me."]);
                return false;
            }
        }
    }
    let Some((_, cmd, cost)) = best else { return false };
    let short = cost + reserve - g.airlines[i].cash;
    if short > 0.0 {
        let appetite = if gambler(g, i) { 1.0 } else { 0.4 + 0.6 * g.airlines[i].aggression };
        if g.airlines[i].net < 0.0 && !started || g.airlines[i].debt + short > g.limit(i) * appetite || g.airlines[i].called.is_some() { return false; }
        if g.apply(i, Command::Borrow { amount: short }).is_err() { return false; }
    }
    g.apply(i, cmd).is_ok()
}

/// Answer people who want our slots, and go after the ones we want.
fn slots(g: &mut Game, i: usize) {
    for a in g.slot_asks.iter().filter(|a| a.turn == i).cloned().collect::<Vec<_>>() {
        if a.buyer == i {
            // They named a price. Is it worth it?
            let worth = g.slot_worth(&g.lookup(), i, a.airport);
            let yes = a.pay < worth && a.pay < g.airlines[i].cash * 0.6 && g.apply(i, Command::AnswerSlot { ask: a.id, accept: true }).is_ok();
            if !yes { let _ = g.apply(i, Command::AnswerSlot { ask: a.id, accept: false }); }
            continue;
        }
        let Some((price, _)) = g.slot_price(i, a.buyer, a.airport) else { let _ = g.apply(i, Command::AnswerSlot { ask: a.id, accept: false }); continue };
        if a.pay >= price && g.apply(i, Command::AnswerSlot { ask: a.id, accept: true }).is_ok() { continue; }
        // Close enough to talk, and there's more to be had.
        if a.pay >= price * 0.35 && g.apply(i, Command::PriceSlot { ask: a.id, pay: round_price(price * 1.1) }).is_ok() {
            say(g, i, &["You're in the right building. Wrong floor.", "That's a start. Here's a real number.", "We'd need rather more than that."]);
            continue;
        }
        let _ = g.apply(i, Command::AnswerSlot { ask: a.id, accept: false });
        say(g, i, &["That slot isn't for sale. Not at that price.", "Is that a price or a tip?", "We like it here, thanks."]);
    }

    let (day, cash, bold) = (g.day(), g.airlines[i].cash, g.airlines[i].aggression);
    if day < 60 || cash < 15e6 || g.slot_asks.iter().any(|a| a.buyer == i) { return; }

    // Refused? The bold ones reach for a hammer.
    let busy = g.wars.iter().any(|w| w.a == i || w.b == i);
    if !busy && cash > 25e6 && g.airlines[i].called.is_none() {
        for r in g.refusals.iter().filter(|r| r.buyer == i).cloned().collect::<Vec<_>>() {
            if !can_squeeze(g, i, r.owner) || g.spare_slot(r.owner, r.airport).is_none() { continue; }
            let (them, us, _) = g.squeeze_cost(i, r.owner);
            if them < 15e3 || us > them || us * 60.0 > cash * 0.5 { continue; }
            if g.rand() < 0.9 * bold && g.apply(i, Command::DeclareWar { on: r.owner, demand: Some(AIRPORTS[r.airport].code.into()) }).is_ok() {
                say(g, i, &["We asked nicely.", "You should have taken the money.", "The slot, or your fares. Pick one."]);
                return;
            }
        }
    }

    // Somewhere full that we'd like to fly to.
    if g.rand() > 0.3 { return; }
    let look = g.lookup();
    let full: Vec<usize> = (0..AIRPORTS.len()).filter(|&ap| g.used_slots(ap) >= g.slots[ap] && !g.auctions.iter().any(|a| a.airport == ap)).collect();
    if full.is_empty() { return; }
    let ap = full[g.pick(full.len())];
    let worth = g.slot_worth(&look, i, ap).min(cash * 0.5);
    let mut owners: Vec<(f64, usize)> = (0..g.airlines.len()).filter(|&o| o != i && !g.sulking(i, o, ap)).filter_map(|o| g.slot_price(o, i, ap).map(|p| (p.0, o))).collect();
    owners.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
    // Bold airlines pick on someone they could hurt, and open low.
    let victim = if bold > 0.45 { owners.iter().copied().find(|o| can_squeeze(g, i, o.1) && { let (them, us, _) = g.squeeze_cost(i, o.1); them > 40e3 && us < them }) } else { None };
    if let Some((price, owner)) = victim.or(owners.first().copied()) && price * 0.6 < worth {
        let pay = round_price((price * if victim.is_some() { 0.3 + 0.3 * g.rand() } else { 0.95 - 0.35 * bold }).min(worth));
        let _ = g.apply(i, Command::AskSlot { from: owner, airport: AIRPORTS[ap].code.into(), pay });
    }
}

/// Nobody turns on a partner, unless they're the sort who would.
fn can_squeeze(g: &Game, i: usize, on: usize) -> bool {
    let me = &g.airlines[i];
    let tied = g.has_pact(i, on, Deal::Codeshare) || g.has_pact(i, on, Deal::NonCompete) && me.loyalty > 0.5;
    !tied && !g.truce(i, on) && !g.wars.iter().any(|w| w.b == on || w.a == i || w.b == i) && me.relation[on] < 40.0
}
