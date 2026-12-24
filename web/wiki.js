'use strict';
// The players' wiki. Words live here; numbers come from the game (/api/rules and /api/world), so a rule change shows up by itself.
let W, R;
const $ = id => document.getElementById(id);
const esc = s => String(s).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const usd = v => { const s = v < 0 ? '−' : '', x = Math.abs(v), t = (n, u) => `${s}$${+n.toFixed(n >= 100 ? 0 : 1)}${u}`; return x >= 999.5e6 ? t(x / 1e9, 'B') : x >= 999.5e3 ? t(x / 1e6, 'M') : x >= 1e4 ? `${s}$${Math.round(x / 1e3)}K` : x >= 1e3 ? t(x / 1e3, 'K') : `${s}$${Math.round(x)}`; };
const num = v => Math.round(v).toLocaleString('en-US'), pct = v => `${+(v * 100).toFixed(1)}%`;
const word = n => ['zero', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten'][n] ?? String(n);
const cap = s => s[0].toUpperCase() + s.slice(1);
/** A table. Columns whose heading starts with # hold numbers. */
const table = (heads, rows, cls = '') => `<div class="scroller"><table class="${cls}"><thead><tr>${heads.map(h => `<th${h[0] === '#' ? ' class="n"' : ''}>${h.replace('#', '')}</th>`).join('')}</tr></thead><tbody>${rows.map(r => `<tr>${r.map((c, i) => `<td${heads[i][0] === '#' ? ' class="n"' : ''}>${c}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;
const tip = (t, warn) => `<div class="tip ${warn ? 'warn' : ''}">${icon(warn ? 'alert' : 'bulb')}<div>${t}</div></div>`;
const formula = t => `<p class="formula">${t}</p>`;
const plane = (k, w = 96) => sideview(k.kind, '#1f5fe0', w);
const CLASS = { regional: 'Regional', narrowbody: 'Narrowbody', widebody: 'Widebody', flagship: 'Flagship', freighter: 'Freighter' };
const load = k => k.class === 'freighter' ? `${k.seats} t` : num(k.seats);
const airport = i => `<a href="#/airport/${W.airports[i].code}">${W.airports[i].code}</a>`;
const carrier = code => W.carriers.find(c => c.code === code);

// ---- articles -----------------------------------------------------------------
// [slug, title, icon, one-line summary, body]. Links are written {{slug}} or {{slug|words}}.
const GROUPS = [
  ['Getting started', [
    ['start', 'Your first year', 'flag', 'From two turboprops to a real airline, step by step', () => `
      <p>You begin with ${usd(R.cash)}, two ATR 72 turboprops, one hub and no debt. The most valuable airline after ${Math.round(R.days / 365)} years wins. This is a good way to spend the first of them.</p>
      <h2>Day one</h2>
      <ol>
        <li><b>Pause.</b> Press <kbd>Space</kbd>. Nothing is lost by thinking while the clock is stopped.</li>
        <li><b>Open two short routes from your hub.</b> Your turboprops reach ${num(W.kinds[1].range)} km. Choose <b>Routes</b>, then a city. The game shows what each aircraft should earn there before you pay.</li>
        <li><b>Use the planes you own.</b> A parked plane still costs ${pct(R.idle)} of its upkeep, so get both flying before you buy a third.</li>
        <li><b>Press play</b> and give each route a week or two. Results take a few days to settle.</li>
      </ol>
      <h2>The first months</h2>
      <ol>
        <li><b>Let your planners help.</b> <b>More → Do this next</b> lists the best investments you can reach today.</li>
        <li><b>Watch how full the planes are.</b> Nearly full means you can charge more or add a plane. Half empty means a smaller plane, a lower fare or a different city.</li>
        <li><b>Borrow a little, on purpose.</b> A loan that buys a plane earning more than its interest is a good loan. Read {{loans}} before you take a big one.</li>
        <li><b>Climb the {{career|career ladder}}.</b> The second and third stages bring jets, and jets are where the money is.</li>
      </ol>
      <h2>By the end of the year</h2>
      <ul>
        <li>Take the {{slots}} you want before everyone else does. Popular airports fill up from about the end of year one, and after that you have to buy, bid or fight for a place.</li>
        <li>Fill the lab. Early {{research}} is cheap and lasts all game.</li>
        <li>Sign a {{deals|codeshare}} with someone whose routes meet yours.</li>
        <li>Save for a {{hubs|second hub}}. It opens at the ${W.stages[W.stage_hubs.indexOf(2)]} stage and costs ${usd(R.hub_costs[0])}.</li>
      </ul>
      ${tip('Lost money on a route? Open it. A blue banner tells you why, and {{losing}} explains each reason.')}`],
    ['screen', 'Finding your way around', 'map', 'What’s on screen, and the keys that save time', () => `
      <p>The map is the game. Everything else opens on top of it.</p>
      ${table(['Part of the screen', 'What it’s for'], [
        ['Your airline, top left', 'Cash, what you earn a day, your star rating and progress to the next stage. Click it for finances.'],
        ['Next move, top middle', 'The one thing most worth doing now.'],
        ['The clock, top right', 'Pause and three speeds. A day takes 3 seconds at normal speed, 1 second fast, and about a third of a second at the fastest.'],
        ['The bell', 'News: who opened what, wars, incidents, offers.'],
        ['Bottom bar', 'Routes, Fleet, Airline, Rivals, and More for everything else.'],
        ['Bottom left', 'Mail. Offers from rivals wait here for an answer.'],
      ])}
      <h2>Keys</h2>
      ${table(['Key', 'Does'], [['<kbd>Space</kbd>', 'Pause and carry on'], ['<kbd>1</kbd> <kbd>2</kbd> <kbd>3</kbd>', 'Normal, fast, fastest'], ['<kbd>Esc</kbd>', 'Close what’s open'], ['<kbd>←</kbd> <kbd>→</kbd>', 'Turn to another issue while reading the newspaper']])}
      <h2>The Contrail</h2>
      <p>The newspaper comes out every month and turns what happened into a front page. Rivals’ wars, bankruptcies and bargains are all in there, so it’s the quickest way to see who is in trouble.</p>
      <h2>Playing with others</h2>
      <p>Anyone on the same Wi-Fi can open the address shown in Settings and take over an airline. The first player is the host and can start a new game. To switch to another device, use <b>Settings → Move to another device</b>.</p>
      <p>When you play alone, a {{cards|dilemma card}} stops the clock. With company, the clock keeps going and you have 10 days to answer.</p>`],
    ['winning', 'How to win', 'trophy', 'What your airline is worth, and what adds to it', () => `
      <p>The game lasts ${num(R.days)} days, about an hour at normal speed. Whoever runs the most valuable airline on the last day wins.</p>
      ${formula(`Value = cash − debt + what your planes would sell for + ${R.worth_days} days of route profit`)}
      <h2>What that means</h2>
      <ul>
        <li><b>Profit counts many times over.</b> A route that makes $100K a day adds ${usd(1e5 * R.worth_days)} to your value the moment it settles, on top of the cash it brings in.</li>
        <li><b>Losing routes count as zero, not less.</b> They still drain your cash every day.</li>
        <li><b>Planes hold part of their price.</b> A new plane is worth about ${pct(R.planes[13][0] / W.kinds[13].price)} of what you paid, and a worn one far less. See {{care}}.</li>
        <li><b>Debt comes straight off.</b> Borrowing never raises your value by itself. What you buy with it can.</li>
      </ul>
      ${tip(`A plane bought near the end has to earn back what it loses in resale. At ${R.worth_days} days of profit per route, most good routes still pay until the final weeks.`)}`],
  ]],
  ['Money', [
    ['routes', 'Routes and passengers', 'route', 'Where passengers come from and how they choose an airline', () => `
      <p>Every route starts at one of your {{hubs}}. Planes fly it on their own, back and forth, for as long as you keep it open.</p>
      <h2>How many people want to fly</h2>
      <p>Each pair of cities has a daily pool of travellers. Big cities have more, very short trips have fewer, and demand thins out slowly beyond 1,500 km. Workers’ traffic between South Asia and the Gulf is much heavier than the map suggests. The pool grows ${pct(R.growth)} a year.</p>
      <p>Look up any city in {{airports}} to see its busiest routes, or try a pair in the {{calculator|route calculator}}.</p>
      <h2>Who they fly with</h2>
      <p>All airlines on a pair share its pool, and some people always stay home. Your share grows with:</p>
      <ul>
        <li><b>your fare</b>, by far the strongest lever</li>
        <li><b>your {{rating}}</b></li>
        <li><b>how often you fly</b>. Four times the flights draws twice the people, so each extra plane adds less than the one before</li>
        <li><b>{{fares|cabin service}}</b></li>
        <li><b>your network</b>. Each other route you have at either end adds 4%, up to six routes</li>
        <li><b>{{deals|codeshare partners}}</b>. Each of their routes at either end adds 8%, up to four</li>
      </ul>
      <p>People turned away from a full plane try the other airlines once.</p>
      <h2>Mastery</h2>
      <p>Routes get better with age. Each medal adds 2% to what the route brings in, for good.</p>
      ${table(['Medal', '#Passengers carried', '#Extra income'], W.mastery.map((m, i) => [m.name, num(m.need), `+${(i + 1) * 2}%`]))}
      ${tip('Closing a route throws its medals away. If you only need the plane elsewhere for a while, move a spare one instead.')}`],
    ['fares', 'Fares and service', 'coin', 'Pricing a ticket, and what each cabin costs', () => `
      <p>Every distance has a standard fare. You set yours as a share of it, from half to 160%.</p>
      ${table(['Distance', '#Standard fare', '#Freight, per tonne'], R.tickets.map(([km, f, t]) => [`${num(km)} km`, usd(f), usd(t)]))}
      <h2>What a fare does to demand</h2>
      <p>This is how strongly you pull passengers compared with charging the standard fare.</p>
      ${table(['Your fare', '#Pull'], R.fares.map(([f, p]) => [pct(f), `${p.toFixed(2)}×`]))}
      <p>Cheap tickets only help if you have empty seats for the people they bring. On a full plane they just give money away, so raise the fare until a few seats go empty.</p>
      <h2>Fares that set themselves</h2>
      <ul>
        <li><b>Match the cheapest rival</b> follows the lowest price on the route, but never goes under 70%.</li>
        <li><b>Automatic fares</b> move the price up when planes run over 95% full and down when they’re under 78%. This needs the Route strategy {{research}}.</li>
      </ul>
      <h2>Cabin service</h2>
      ${table(['Service', '#Cost per seat flown', '#Pull', '#Effect on rating'], R.services.map(s => [cap(s.name), usd(s.cost), `${s.draw.toFixed(2)}×`, s.rating > 0 ? `+${s.rating}` : s.rating || 'none']))}
      <p>You pay for every seat that flies, sold or not. Premium suits long routes, where the ticket is worth many times the service. On short hops it can eat the whole profit.</p>`],
    ['rating', 'Reputation and stars', 'star', 'Why people prefer you, and how to earn it', () => `
      <p>Your reputation runs from 0 to 100, shown as up to five stars. It draws passengers on every route, wins over {{politics|governments}}, brings in {{connections|connecting travellers}}, and two {{career|career stages}} ask for it.</p>
      <h2>What it’s made of</h2>
      <p>Your reputation drifts slowly towards a level set by:</p>
      <ul>
        <li><b>The condition of your planes.</b> This matters most. Better {{care|maintenance}} lifts it across the whole airline.</li>
        <li><b>Service.</b> ${R.services.map(s => `${cap(s.name)} is ${s.rating > 0 ? '+' : ''}${s.rating}`).join(', ')}, averaged over all your seats.</li>
        <li><b>Cabins.</b> A premium cabin is +${R.cabins[2].rating}, a packed one is ${R.cabins[1].rating}.</li>
        <li><b>Trust.</b> Airlines that break {{deals}} lose trust, and their reputation follows.</li>
      </ul>
      <p>It closes about 1% of the gap each day, so a change takes a few months to show.</p>
      <h2>What moves it at once</h2>
      ${table(['Event', '#Reputation'], [['A plane is written off', '−25'], ['Bankruptcy protection', '−20'], ['An emergency landing', '−9'], ['The bank seizes planes', '−8'], ['All three monthly {{challenges}}', '+3'], ['A new career stage', '+2'], ['{{cards|Dilemma cards}}', '−14 to +8']])}`],
    ['costs', 'Costs and head office', 'trend', 'Where the money goes, and why size gets expensive', () => `
      <p>A route’s profit is its ticket income minus five things.</p>
      ${table(['Cost', 'How it works'], [
        ['Fuel', 'Depends on the aircraft, the distance and the world fuel price, which drifts and sometimes {{events|jumps}}.'],
        ['Upkeep', 'Crew and parts, a fixed amount a day for each plane. Set by your {{care|maintenance level}}.'],
        ['Service', 'Paid for every seat flown. See {{fares}}.'],
        ['Handling', `${usd(R.handling)} for each passenger.`],
        ['Head office', 'The route’s share of running a big company.'],
      ])}
      <h2>Head office</h2>
      <p>This is the cost that catches people out. It grows faster than your network does, so each new route has to be better than the last.</p>
      ${table(['#Full jet routes', '#Head office a day', '#Cost of adding one more'], R.office.map(([n, a, b]) => [n, usd(a), `${usd(b)} a day`]))}
      <p>Small planes on short hops count for a fraction of a route. Several planes on one route still count as one, so a second plane on a busy route is often cheaper than a new city.</p>
      ${tip('When your network is big, closing your weakest routes can raise your profit, because the head office bill shrinks too. The estimates in the game already include this cost.')}`],
    ['loans', 'Loans and bankruptcy', 'capitol', 'What the bank lends, what it wants back, and when it comes for your planes', () => `
      <p>The bank lends ${usd(R.bank.base)} to anyone, plus ${pct(R.bank.share)} of what your planes would sell for today. More planes means more credit, and worn planes mean less.</p>
      <h2>Interest</h2>
      <p>The rate depends on how much of your limit you use, and it applies to the whole debt. Your last million is much dearer than your first.</p>
      ${table(['#Limit used', '#Interest a year'], R.bank.rates.map(([u, r]) => [pct(u), pct(r)]))}
      <p>Every 30 days, ${pct(R.bank.due)} of what you owe falls due and is taken from your cash.</p>
      <h2>When the bank calls</h2>
      <ol>
        <li>If your debt passes ${pct(R.bank.alarm)} of the limit, the bank calls in the loan. This can happen without borrowing more, because the limit falls as planes age or are sold.</li>
        <li>You have ${R.bank.notice} days to get back under ${pct(R.bank.calm)}.</li>
        <li>If you don’t, it takes planes and sells them at ${pct(R.bank.haste)} of their value. Parked ones go first, then those on your weakest routes, up to half the fleet at once.</li>
      </ol>
      <h2>Going bankrupt</h2>
      <p>With less than nothing in the bank for ${R.bank.notice} days in a row, you file for bankruptcy protection:</p>
      <ul>
        <li>the worse half of your routes closes, and every parked plane is sold</li>
        <li>debt your remaining planes can’t carry is forgiven</li>
        <li>you lose 20 reputation and 15 trust</li>
        <li>nobody lends to you for ${R.bank.frozen} days</li>
      </ul>
      <p>You keep flying with $5M. It’s a heavy blow, but airlines do come back from it.</p>
      ${tip('Keep some credit unused. A fuel shock or a fare war is easy to sit out with room to borrow, and dangerous without it.')}`],
    ['losing', 'Why is my route losing money?', 'alert', 'The usual reasons and what to try', () => `
      <p>Open the route. The blue banner lists its own reasons, worst first. This is what they mean.</p>
      ${table(['Reason', 'What to try'], [
        ['<b>Too many empty seats.</b> Few people want this trip, or rivals take them.', 'A smaller plane, one plane fewer, or a lower fare.'],
        ['<b>The fare is too low.</b>', 'Go back to the standard fare. If the plane is nearly full, go higher.'],
        ['<b>A rival is cheaper.</b>', 'Match them, offer better service, or make a {{deals|non-compete}} before they arrive next time.'],
        ['<b>A fare war or a squeeze.</b>', 'Wait it out, or settle. See {{wars}} and {{squeeze}}.'],
        ['<b>Service costs more than it brings in.</b>', 'Basic service on short or full routes.'],
        ['<b>Fuel is expensive.</b>', 'Prices drift back to normal. Fuel upgrades help for good.'],
        ['<b>Head office.</b> The route makes money, but less than it costs to manage.', 'Close it and use the plane somewhere better. See {{costs}}.'],
      ])}
      <h2>When a loss is fine</h2>
      <p>A route that brings people to your hub may lose money itself and earn it back on your other flights. The banner says so when that’s the case. See {{connections}}.</p>
      ${tip('Short regional hops with a turboprop are hard to make pay once your airline is large. They’re best early, or as feeders to a hub.')}`],
  ]],
  ['Growing', [
    ['career', 'Career stages', 'flag', 'Six stages, what each asks and what it unlocks', () => `
      <p>Every airline climbs the same six stages. Reach all the goals and you move up at once.</p>
      ${table(['Stage', 'To move up', '#Hubs allowed', 'New aircraft'], W.stages.map((s, i) => [`<b>${s}</b>`, `<div class="goals">${R.goals[i].join('<br>') || 'Nowhere higher to go'}</div>`, W.stage_hubs[i], W.kinds.filter(k => k.stage === i).map(k => `<a href="#/aircraft/${k.kind}">${k.name}</a>`).join(', ')]))}
      <p>{{freight|Freight}} opens with the first freighters, at the ${W.stages[Math.min(...W.kinds.filter(k => k.class === 'freighter').map(k => k.stage))]} stage.</p>
      <p>You never drop back a stage, even if you close routes later.</p>`],
    ['hubs', 'Hubs', 'hub', 'Your own terminals, where every route begins', () => `
      <p>All your routes start or end at one of your hubs. You own the terminal there, so your flights never need {{slots|a slot}} at that end, however crowded the airport is.</p>
      <h2>Opening another</h2>
      <p>You need to have reached the right {{career|stage}}, fly there already, and the country mustn’t dislike you.</p>
      ${table(['Hub', 'Allowed from', '#Price'], R.hub_costs.map((c, i) => [cap(['second', 'third', 'fourth', 'fifth'][i]), W.stages[W.stage_hubs.findIndex(n => n >= i + 2)], usd(c)]))}
      <h2>Improving one</h2>
      ${table(['Level', '#Extra income on its routes', '#Price'], W.hub_levels.map(l => [l.name, l.bonus ? `+${pct(l.bonus)}` : 'none', l.cost ? usd(l.cost) : 'included']))}
      <p>A route between two upgraded hubs gets both bonuses.</p>
      <h2>Choosing a place</h2>
      <ul>
        <li><b>A full airport</b> is worth more as a hub than anywhere else, because you stop needing slots there and free the ones you had.</li>
        <li><b>Somewhere between big cities</b> brings {{connections|connecting travellers}}.</li>
        <li><b>A different part of the world</b> opens cities your first hub can’t reach.</li>
      </ul>`],
    ['connections', 'Connecting travellers', 'link', 'How a hub fills the empty seats', () => `
      <p>If you fly A to your hub and your hub to B, some people will buy A to B and change planes. They take seats that would have flown empty, so what they pay is almost all profit.</p>
      <h2>It happens when</h2>
      <ul>
        <li>both flights have empty seats</li>
        <li>the whole trip is over 450 km</li>
        <li>going through your hub is less than 1.5 times the direct distance</li>
        <li>you don’t already fly A to B direct</li>
      </ul>
      <p>They pay 10% less than the standard fare for the whole trip, whatever your own fares are. The money is split between the two flights by distance. A better {{rating}} brings more of them, and the Network architect {{research}} adds half as many again.</p>
      <p>With a {{deals|codeshare}}, people also change between your planes and your partner’s.</p>
      ${tip('Every new city at a hub connects with all the others there. That’s why the tenth route from one hub is often better than the first from a new one.')}`],
    ['research', 'Research', 'flask', 'Twelve upgrades in four branches', () => `
      <p>Your lab works on one thing at a time. Each branch goes in order, and everything you finish lasts for the rest of the game.</p>
      ${[0, 3, 6, 9].map(b => `<h2>${W.topics[b].branch}</h2>` + table(['Research', 'What it does', '#Price', '#Days'], W.topics.slice(b, b + 3).map(t => [`<b>${t.name}</b>`, t.text, usd(t.cost), t.days]))).join('')}
      ${tip('Faster turnarounds and Route discovery are cheap and useful from the first weeks. The last step of each branch is dear, and the earlier you get it the longer it pays.')}`],
    ['care', 'Looking after your fleet', 'wrench', 'Maintenance, wear, accidents and upgrades', () => `
      <p>Planes wear with time. How far depends on the maintenance level you choose for the whole airline.</p>
      ${table(['Maintenance', '#Cost', '#Condition settles at', '#Yearly chance of an incident, per plane'], R.upkeeps.map(u => [cap(u.name), pct(u.cost), `${u.cond}%`, pct(u.risk)]))}
      <p>Above 60% condition, incidents are rare. Below that, the risk climbs quickly.</p>
      <h2>When something goes wrong</h2>
      <ul>
        <li><b>An emergency landing</b>, four times out of five. The plane is grounded for 10 days and you lose reputation.</li>
        <li><b>A write-off</b>, one in five. The plane is gone, it costs $5M, and both countries on the route think much less of you. Everyone gets out.</li>
      </ul>
      <h2>Upgrades for one plane</h2>
      ${table(['Upgrade', 'What it does', '#Price'], [
        ['Better engines', 'Burns 6% less fuel. Can be done three times.', '5% of a new plane'],
        ['Extra tanks', 'Flies 8% further and burns 2% more. Can be done twice.', '4%'],
        ['Packed cabin', `${pct(R.cabins[1].seats - 1)} more seats, fares ${pct(1 - R.cabins[1].fare)} lower, slightly worse rating`, '3%'],
        ['Premium cabin', `${pct(1 - R.cabins[2].seats)} fewer seats, fares ${pct(R.cabins[2].fare - 1)} higher, better rating`, '3%'],
      ])}
      <p>A premium cabin suits thin routes you can’t fill. A packed one suits routes that turn people away.</p>
      <h2>Buying and selling</h2>
      <p>New planes arrive after ${R.delivery} days. You can sell any parked plane, for between 35% and 75% of its price depending on condition. Moving a plane between your own routes takes a day.</p>`],
    ['freight', 'Freight and contracts', 'box', 'Flying cargo, and jobs that pay a bonus', () => `
      <p>Freighters fly their own routes. You can run a passenger route and a freight route between the same two airports, but each needs slots of its own.</p>
      <p>Freight cares about distance less than people do. Long routes between big cities have the most of it, and very short ones have little. There’s no service level to choose and no mastery to earn, but {{hubs|hub}} bonuses count.</p>
      <h2>Freighters</h2>
      ${table(['Aircraft', '#Carries', '#Range', '#Price', 'Stage'], W.kinds.filter(k => k.class === 'freighter').map(k => [`<a href="#/aircraft/${k.kind}">${k.name}</a>`, load(k), `${num(k.range)} km`, usd(k.price), W.stages[k.stage]]))}
      <h2>Contracts</h2>
      <p>Once you fly freight, customers offer jobs: move this many tonnes between two of your airports in two to four weeks. The bonus is worth about a third of what the freight itself pays, on top of the normal price.</p>
      <ul>
        <li>An offer stays open for 20 days.</li>
        <li>You can run two at once, or three with Smart logistics.</li>
        <li>Missing one costs nothing but the bonus.</li>
        <li>Some need more than you carry today, so check before you count on the money.</li>
      </ul>`],
    ['challenges', 'Monthly challenges', 'trophy', 'Three goals a month, the same for everyone', () => `
      <p>Every 30 days, all airlines get the same three challenges out of these six. Each pays $500K plus two days of your profit. Finish all three for Gold Wings and 3 reputation.</p>
      ${table(['Challenge', 'What to do'], [
        ['New market', 'Open a route this month and get it 85% full'], ['Full house', 'Average 85% full across at least three routes'], ['People mover', 'Carry 15% more passengers than last month'],
        ['Five-star route', 'Fill a Premium service route to 90% and still make a profit'], ['Explorer', 'Fly to a country you’ve never served'], ['Clean sheet', 'Have at least three routes, all making money']])}
      <p>A route has to be eight days old to count.</p>`],
  ]],
  ['Rivals', [
    ['slots', 'Slots', 'gavel', 'Room at an airport, and five ways to get it', () => `
      <p>A slot is permission to use an airport. Every route needs one at each end, except at {{hubs|your own hubs}}. Airports have few of them: even the biggest start with only ${word(Math.max(...R.airports.map(a => a[0])))}. When they’re gone, somebody has to lose one before you can fly there.</p>
      <h2>Getting one</h2>
      <h3>1. Be early</h3>
      <p>While an airport has room, opening a route buys the slot. Big airports cost more, and the price rises up to two and a half times as they fill. A friendly country charges up to half less, an unfriendly one more. Route discovery {{research}} takes 30% off.</p>
      <h3>2. Win an auction</h3>
      <p>When someone closes a route at a full airport, their slot is auctioned for ${R.slot.bidding} days. Every 45 days, one full airport somewhere also adds a slot and auctions it. You pay when you bid and get it back if you’re outbid. Each bid must be 10% higher, and a late bid keeps the auction open for two more days.</p>
      <h3>3. Buy one from a rival</h3>
      <p>Open a full airport and look under <b>Get someone’s slot</b>. You’ll see who holds slots, roughly what each would take, and what a slot is worth to you. Make an offer. They can accept, refuse or name a price of their own.</p>
      <h3>4. Squeeze someone</h3>
      <p>If they won’t sell, you can make keeping it expensive. See {{squeeze}}.</p>
      <h3>5. Open a hub there</h3>
      <p>If you already fly to an airport, a hub ends your need for slots. It’s the dearest way in and the only permanent one.</p>
      <h2>What makes a rival sell</h2>
      ${table(['They ask for less when', 'They ask for more when'], [
        ['the slot isn’t used, or its route earns little', 'the route earns well. They want months of its profit'],
        ['they like you', 'they can’t stand you'],
        ['they’re short of cash, or deep in debt', 'they’re a bold airline'],
        ['your fare war has been wearing them down', 'it’s a big airport'],
      ])}
      <p>Other players set their own price.</p>
      <h2>Selling yours</h2>
      <p>Offers for your slots arrive in the mail. Each one tells you which route you’d close and what it earns. Say yes, say no, or ask for more. Your planes stay yours, parked and ready for another route.</p>
      <p>You can’t be made to sell. A refusal stands for ${R.slot.sulk} days, and an offer you don’t answer within ${R.slot.answer} days counts as a no.</p>
      ${tip(`A slot you bought or won has to be used within ${R.slot.hold} days, or you lose it.`, true)}`],
    ['squeeze', 'Squeezing a rival', 'flame', 'Making a slot too expensive to keep, and what to do when it’s yours', () => `
      <p>A squeeze is a fare war with a demand: give me a slot at this airport. Nobody is ever forced to hand one over. It only gets more expensive to say no.</p>
      <h2>What happens</h2>
      <ul>
        <li>On every route you both fly, both of you sell at ${pct(R.war.fare)} of the standard fare at most.</li>
        <li>You also undercut up to three of their other routes with cheap connections. For that you need to fly to both ends of the route, though not the route itself. Their fares there drop to ${pct(R.war.fare)} too, and you pay ${pct(R.slot.dump)} of what they lose.</li>
        <li>It lasts until they give up the slot, sell it, or ${R.war.days} days go by.</li>
      </ul>
      <p>Before you start, the game shows what it costs each side a day. If you share no routes and can’t reach any of theirs, you can’t squeeze them yet.</p>
      <h2>How it ends</h2>
      ${table(['Ending', 'What each side gets'], [
        ['They hand over the slot', 'You get it for nothing. They lose their least useful route there.'],
        ['They sell it to you', 'You pay the price you agreed, and the war is over. Rivals ask less the longer it lasts.'],
        [`${R.war.days} days go by`, 'You get nothing, and both sides paid for it.'],
      ])}
      <p>After any of these, a truce rules out another fare war between you for ${R.war.truce} days.</p>
      <h2>What it costs you besides money</h2>
      <p>They’ll remember it. If you had {{deals}} with them, starting a war tears them up, and that costs you ${R.deal.betrayal} trust with everyone.</p>
      <h2>If you’re the one being squeezed</h2>
      <ol>
        <li><b>Work out what it costs.</b> Compare what you lose a day, for the days that are left, with what the slot earns you.</li>
        <li><b>Check their purse.</b> They’re paying too. An airline deep in debt may not last ${R.war.days} days.</li>
        <li><b>Sell instead of surrendering.</b> If you’re going to lose the slot anyway, name a price first. You can do that from their page while the war is on.</li>
        <li><b>Or hold out.</b> At ${R.war.days} days they get nothing.</li>
      </ol>
      ${tip('Pick someone who loses a lot more than you do, with little cash and a lot of debt. Bold airlines hold out longest.')}`],
    ['wars', 'Fare wars', 'flame', 'Fighting over the routes you share', () => `
      <p>You can declare a fare war on anyone you share a route with. Every route you both fly drops to ${pct(R.war.fare)} of the standard fare at most, on both sides, until someone gives in.</p>
      <ul>
        <li><b>Surrender</b> means pulling out of your busiest shared route.</li>
        <li>After <b>${R.war.days} days</b> it ends with no winner.</li>
        <li>Either way there’s a <b>${R.war.truce}-day truce</b>.</li>
        <li>Starting one cancels any deals between you, which costs trust.</li>
      </ul>
      <h2>Who wins</h2>
      <p>Whoever can afford it longer. Fight when shared routes are a small part of your income and a big part of theirs, and when you have cash. Planes that were half empty fill up at the low fare, so the side with the emptier planes loses less.</p>
      <p>Want a slot rather than a route? Attach a demand. See {{squeeze}}.</p>`],
    ['deals', 'Codeshares and non-competes', 'link', 'Two kinds of deal, what they’re worth and what breaking one costs', () => `
      <p>Deals run for ${R.deal.term} days. Either side can add a daily payment, up to ${usd(R.deal.most)} a day.</p>
      <h2>Codeshare</h2>
      <p>You sell seats on each other’s flights. It draws more people to both of you where your routes meet, and lets travellers change from your planes to theirs. It’s worth most with an airline that starts where you stop. You can have ${word(R.deal.partners)} partners.</p>
      <h2>Non-compete</h2>
      <p>Each side promises to stay off up to three of the other’s routes, and not to open a hub at one of its airports. It protects your best routes from someone who could copy them.</p>
      <h2>How rivals decide</h2>
      <p>They work out what the deal earns them and sign if it’s worth it. They ask for money when it helps you more, and they turn down people they dislike or don’t trust. Under 35 trust, nobody signs anything with you.</p>
      <h2>Ending one</h2>
      <ul>
        <li><b>Let it run out.</b> Free. You get a reminder ${R.deal.renew} days before the end and can renew from then on.</li>
        <li><b>Break it.</b> You lose ${R.deal.betrayal} trust with everyone, and the other airline won’t forget. Trust comes back at about 1 point every 20 days.</li>
      </ul>
      ${tip('A non-compete only covers the routes named in it. Read what you’re promising: it may be the route you wanted next.')}`],
    ['rivals', 'Reading your rivals', 'person', 'How the scripted airlines think', () => `
      <p>There are ${word(R.seats)} airlines in every game. Any that aren’t flown by a person or an AI agent are run by the game, and each one gets a new personality every time.</p>
      ${table(['Trait', 'What it does', 'How to spot it'], [
        ['Boldness', 'Bold airlines borrow more, undercut, start fare wars and squeeze people for slots. They also ask more for their own.', 'Basic service, a lot of debt, wars in the news'],
        ['Loyalty', 'Loyal airlines keep their deals. Disloyal ones break them when something better comes along.', 'Premium service, high trust, long partnerships'],
        ['Thrift', 'Decides how well they maintain their planes.', 'Incidents and a falling star rating'],
      ])}
      <h2>How they feel about you</h2>
      <p>Every airline keeps an opinion of you. Signing and renewing deals warms it. Opening a route on top of one of theirs, refusing offers and starting wars cools it. It fades back to neutral over a few months.</p>
      <p>It matters: friends sell slots cheaper, sign more easily and are less likely to come after you.</p>
      <h2>Who’s in the game</h2>
      <p>You pick from ${W.carriers.length} airlines. The rest of the seats go to the first free names on this list: ${R.cast.map(c => carrier(c).name).join(', ')}. All ${W.carriers.length} start equal, so choose for the {{airlines|home airport}}.</p>`],
  ]],
  ['The world', [
    ['politics', 'Countries and politics', 'capitol', 'Opinion, monopoly heat and lobbying', () => `
      <p>Every country has an opinion of you, from −100 to 100. You start at ${R.home_opinion} at home and 0 everywhere else.</p>
      <h2>Opinion</h2>
      <ul>
        <li><b>It moves the price of slots</b>, down to half at 100.</li>
        <li><b>Below 0</b>, you can’t open a hub there.</li>
        <li><b>At ${R.politics.ban}</b>, you’re banned from new routes there. The ones you have stay.</li>
      </ul>
      <p>Good service wins a country over slowly. Incidents and some {{cards|dilemma cards}} cost you.</p>
      <h2>Monopoly heat</h2>
      <p>Governments don’t like one airline carrying everyone. Heat builds when you carry more than ${pct(R.politics.share)} of a country’s passengers, or ${pct(R.politics.home)} at home, once at least five routes touch that country. The further over, the faster.</p>
      <p>At 100, the government fines you a tenth of your cash, at least $3M, and closes one of your routes there. Under the limit, heat cools off by itself.</p>
      <h2>Lobbying</h2>
      <p>For ${usd(R.politics.lobby[0])} you gain ${R.politics.lobby[1]} opinion and lose ${R.politics.lobby[2]} heat. You can do it every ${R.politics.lobby[3]} days in each country. Embassy row {{research}} makes it work better.</p>
      ${tip('If heat is climbing somewhere and you can’t get under the limit, lobby every month. It’s far cheaper than the fine.')}`],
    ['events', 'World events', 'globe', 'Fuel shocks, storms and festivals', () => `
      <p>About once a month, something happens to the whole world or to one city that somebody flies to.</p>
      ${table(['Event', 'What it does'], [
        ['Fuel shock', 'Fuel jumps 45%. It drifts back to normal over several months.'],
        ['Cheap fuel', 'Fuel falls 28%, then climbs back the same way.'],
        ['Storms', 'One airport shuts for a week. Its routes earn nothing, and the planes still cost part of their upkeep.'],
        ['Festival season', 'Demand at one city is up 60% for 25 days. A good time to raise fares there.'],
      ])}
      <p>Fuel never goes below 55% of normal or above 240%. When it’s high, long flights with thirsty old planes suffer first.</p>`],
    ['cards', 'Dilemma cards', 'mail', 'All eight, and what each choice does', () => `
      <p>Every month or so, something lands on your desk. If you don’t answer within 10 days, your staff take the second option.</p>
      ${tip('This page gives away what each card does. Skip it if you’d rather find out.', true)}
      ${R.cards.map((c, i) => `<div class="card" style="--c:${SCENES[i][1]}">${icon(SCENES[i][0])}<div><h3>${esc(c.title)}</h3><p>${esc(c.text)}</p><ul>${c.options.map((o, k) => `<li><b>${esc(o)}</b>: ${esc(c.hints[k])}</li>`).join('')}</ul></div></div>`).join('')}`],
  ]],
  ['Look it up', [
    ['calculator', 'Route calculator', 'target', 'Try any two cities with any plane', () => `
      <p class="intro">What the first plane of each type would earn between two airports, worked out by the game’s own economy.</p>
      <datalist id="codes">${W.airports.map(a => `<option value="${a.code}">${esc(a.city)}, ${esc(W.countries[a.country])}</option>`).join('')}</datalist>
      <div class="tools wide"><label>From<input id="ca" list="codes" size="6" autocapitalize="characters"></label><label>To<input id="cb" list="codes" size="6" autocapitalize="characters"></label>
        <label>Fare<select id="cf">${[0.8, 0.9, 1, 1.1, 1.2, 1.3, 1.4].map(f => `<option value="${f}" ${f === 1 ? 'selected' : ''}>${f === 1 ? 'Standard' : pct(f)}</option>`).join('')}</select></label>
        <label>Service<select id="cs">${R.services.map(s => `<option value="${s.name}" ${s.name === 'comfort' ? 'selected' : ''}>${cap(s.name)}</option>`).join('')}</select></label>
        <label>Full routes you already run<select id="cn">${[0, 5, 10, 20, 30, 50, 80].map(n => `<option>${n}</option>`).join('')}</select></label></div>
      <div id="sums" class="wide" aria-live="polite"></div>
      <p class="dim">Assumes no rivals on the route, no connecting travellers, a new airline’s reputation and normal fuel. In a game, use the estimates on the route page, which know about all of those.</p>`],
    ['aircraft', 'Aircraft', 'plane', 'All of them, side by side', () => `
      <p class="intro">${W.kinds.length} aircraft, from a 48-seat turboprop to the A380. Choose a heading to sort.</p><div id="fleet" class="wide"></div>`],
    ['airports', 'Airports', 'map', `Every airport in the game, by city or country`, () => `
      <p class="intro">${W.airports.length} airports in ${W.countries.length} countries. Size runs from about 1 to 10 and drives how many people fly.</p>
      <div class="tools"><label class="grow">Find a city, code or country<input id="af" type="search"></label></div><div id="places" class="wide"></div>`],
    ['airlines', 'Airlines', 'flag', 'The 24 you can fly, and where they start', () => `
      <p class="intro">They all begin with the same money and planes. What differs is the home airport, and how many people want to fly from it.</p>
      ${table(['Airline', 'Home', 'Country', '#Size'], [...W.carriers].sort((a, b) => home(b).size - home(a).size).map(c => [`<span class="who">${tail(c, 30)}<b>${c.name}</b></span>`, `<a href="#/airport/${c.home}">${c.home}</a> ${esc(home(c).city)}`, esc(W.countries[home(c).country]), home(c).size]), 'mid')}
      ${tip('A big home airport makes the early game easier. A small one means your best routes fly to other people’s cities, where you’ll need slots.')}`],
    ['glossary', 'Glossary', 'bulb', 'The words, in one line each', () => `
      ${table(['Word', 'Meaning'], [
        ['Codeshare', 'A deal to sell seats on each other’s flights. {{deals}}'], ['Condition', 'How worn a plane is, from 0 to 100%. {{care}}'], ['Connecting traveller', 'Someone who changes planes at your hub. {{connections}}'],
        ['Fare war', 'Both sides stuck at very low fares until one gives in. {{wars}}'], ['Head office', 'The cost of managing your network. {{costs}}'], ['Heat', 'How close a government is to breaking you up. {{politics}}'],
        ['Hub', 'An airport where you own the terminal. {{hubs}}'], ['Load', 'How full a route’s planes are.'], ['Mastery', 'Medals a route earns for passengers carried. {{routes}}'],
        ['Non-compete', 'A promise to stay off each other’s routes. {{deals}}'], ['Slot', 'Permission to use an airport. {{slots}}'], ['Squeeze', 'A fare war that ends if they give you a slot. {{squeeze}}'],
        ['Standard fare', 'The normal ticket price for a distance. {{fares}}'], ['Trust', 'How far other airlines believe your promises. {{deals}}'], ['Value', 'What your airline is worth, and the final score. {{winning}}'],
      ])}`],
  ]],
  ['For builders', [
    ['api', 'Playing by code', 'chat', 'The API that people, scripts and AI agents share', () => `
      <p>The game’s own screen uses this API, and so can your program. An agent can do everything a person can, and nothing more. Everything is JSON.</p>
      <h2>Take a seat</h2>
      <pre><code>GET  /api/lobby
POST /api/join   {"airline": 1, "agent": true}
             →   {"key": "…", "airline": 1}</code></pre>
      <p>Send the key with every other request as <code>Authorization: Bearer &lt;key&gt;</code>. It’s your seat, so keep it private.</p>
      <h2>Look</h2>
      ${table(['Request', 'What you get'], [
        ['<code>GET /api/world</code>', 'Airports, aircraft, research. Never changes. No key needed.'], ['<code>GET /api/rules</code>', 'The numbers behind this wiki. No key needed.'], ['<code>GET /api/calc?a=DAC&amp;b=DXB</code>', 'The {{calculator}}. Also <code>size</code>, <code>fare</code>, <code>service</code>. No key needed.'], ['<code>GET /api/busiest?from=DAC</code>', 'The 12 busiest routes from an airport. No key needed.'],
        ['<code>GET /api/state</code>', 'Everything you can see now. Add <code>?seen=VERSION</code> to get only your money until something changes.'], ['<code>GET /api/ideas</code>', 'The best investments within reach.'],
        ['<code>GET /api/quote?a=DXB&amp;b=DAC</code>', 'What a route should earn. Also <code>cargo=1</code>, <code>fare</code>, <code>service</code>.'], ['<code>GET /api/fits?plane=3</code>', 'Where that plane would earn most.'], ['<code>GET /api/deal?with=1&amp;deal=codeshare</code>', 'What a deal would do for each side.'],
        ['<code>GET /api/slots?airport=BOM</code>', 'Who holds slots there, what they’d take, and what a squeeze would cost.'], ['<code>GET /api/history</code>', 'Everyone’s value, day by day.'], ['<code>GET /api/paper</code>', 'This month’s front page.'],
      ])}
      <h2>Act</h2>
      <pre><code>POST /api/cmd   {"type": "open_route", "a": "DXB", "b": "DAC", "kind": "a320", "borrow": true}</code></pre>
      <p>A refused command changes nothing and says why in <code>error</code>. Airports are codes, airlines are their number in <code>state.airlines</code>, and money is in dollars.</p>
      ${table(['Command', 'Fields'], COMMANDS.map(([c, f]) => [`<code>${c}</code>`, f]))}
      <h2>Time</h2>
      <p><code>POST /api/speed {"speed": 0}</code> pauses, and 1 to 3 set the pace. People decide the speed when any are playing.</p>`],
  ]],
];
const COMMANDS = [
  ['open_route', 'a, b, kind; optional borrow, fare, service'], ['close_route', 'route'], ['add_plane', 'route, kind; optional borrow'], ['remove_plane', 'route'], ['buy_planes', 'kind, count; optional borrow'], ['sell_plane', 'kind; optional plane'],
  ['assign', 'plane, route. A null route parks it'], ['upgrade', 'planes, what: fuel, range, balanced, dense or premium'], ['set_fare', 'route, fare from 0.5 to 1.6'], ['set_match', 'route, on'], ['set_auto', 'route, on'], ['set_service', 'route, service: basic, comfort or premium'], ['set_upkeep', 'level: lean, standard or premium'],
  ['open_hub', 'airport'], ['upgrade_hub', 'airport'], ['research', 'topic, from 0 to 11'], ['contract', 'id, accept'], ['borrow', 'amount'], ['repay', 'amount'],
  ['propose', 'to, deal: codeshare or non_compete; optional pay, dollars a day'], ['counter', 'offer, pay; optional free'], ['respond', 'offer, accept'], ['break_deal', 'with, deal'],
  ['ask_slot', 'from, airport, pay'], ['sell_slot', 'to, airport, pay'], ['price_slot', 'ask, pay'], ['answer_slot', 'ask, accept'], ['bid', 'airport, amount'],
  ['declare_war', 'on; optional demand, an airport code'], ['concede', 'to'], ['lobby', 'country'], ['choose', 'option: 0 or 1'],
];
const PAGES = GROUPS.flatMap(([group, list]) => list.map(([slug, title, ico, sum, body]) => ({ slug, title, ico, sum, body, group })));
const find = slug => PAGES.find(p => p.slug === slug);
const home = c => W.airports.find(a => a.code === c.home);
/** Turn {{slug|words}} into links. */
const link = html => html.replace(/\{\{([a-z]+)(?:\|([^}]+))?\}\}/g, (_, s, t) => { const p = find(s); if (!p) throw Error(`no page called ${s}`); return `<a href="#/${s}">${t || (/[?]/.test(p.title) ? p.title : p.title[0].toLowerCase() + p.title.slice(1))}</a>`; });
const words = html => link(html).replace(/<(datalist|select)[^]*?<\/\1>/g, ' ').replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ');

// ---- pages made from the game's lists ---------------------------------------------
const facts = (list, top = '') => `<aside class="facts">${top}<dl>${list.map(([k, v]) => `<div class="f"><dt>${k}</dt><dd>${v}</dd></div>`).join('')}</dl></aside>`;
function aircraftPage(kind) {
  const i = W.kinds.findIndex(k => k.kind === kind); if (i < 0) return null;
  const k = W.kinds[i], cargo = k.class === 'freighter', like = W.kinds.filter(o => o !== k && (o.class === 'freighter') === cargo).sort((a, b) => Math.abs(Math.log(a.seats / k.seats)) + Math.abs(Math.log(a.range / k.range)) - Math.abs(Math.log(b.seats / k.seats)) - Math.abs(Math.log(b.range / k.range))).slice(0, 4);
  const per = o => o.burn / o.seats * 100;
  return { title: k.name, up: 'aircraft', html: `<div class="photo big">${sideview(k.kind, '#1f5fe0', 420)}</div><h1 style="margin-top:22px">${k.name}</h1><p class="intro">${k.best}.</p>
    ${facts([['Type', CLASS[k.class]], ['Unlocks at', W.stages[k.stage]], [cargo ? 'Carries' : 'Seats', load(k)], ['Range', `${num(k.range)} km`], ['Speed', `${num(k.speed)} km/h`], ['Price', usd(k.price)], ['Upkeep', `${usd(k.upkeep)} a day`], ['Sells for, new', usd(R.planes[i][0])], ['Sells for, worn', usd(R.planes[i][2])]])}
    <p>The ${k.name} opens at the {{career|${W.stages[k.stage]} stage}}. It burns ${usd(k.burn * 1000)} of fuel per 1,000 km at normal prices, or ${`$${(per(k) * 10).toFixed(2)}`} per ${cargo ? 'tonne' : 'seat'}.</p>
    ${k.kind === 'conc' ? '<p>Its passengers pay 2.6 times the normal fare to get there in less than half the time.</p>' : ''}
    <p>A plane flies about 16 hours a day. With turnarounds, that makes ${[0.3, 0.65, 1].map(f => Math.round(k.range * f / 100) * 100).map(km => `${(16 / (2 * (km / k.speed + 0.9))).toFixed(1)} round trips over ${num(km)} km`).join(', ')}.</p>
    <h2>Similar aircraft</h2>${table(['Aircraft', cargo ? '#Tonnes' : '#Seats', '#Range', '#Price', cargo ? '#Fuel per tonne, 1,000 km' : '#Fuel per seat, 1,000 km'], [k, ...like].map(o => [o === k ? `<b>${o.name}</b>` : `<a href="#/aircraft/${o.kind}">${o.name}</a>`, num(o.seats), `${num(o.range)} km`, usd(o.price), `$${(per(o) * 10).toFixed(2)}`]))}` };
}
function airportPage(code) {
  const i = W.airports.findIndex(a => a.code === code); if (i < 0) return null;
  const a = W.airports[i], here = W.carriers.filter(c => c.home === code), land = W.airports.filter(o => o.country === a.country && o !== a);
  return { title: `${a.code}, ${a.city}`, up: 'airports', html: `<h1>${a.code}, ${esc(a.city)}</h1><p class="intro">${esc(W.countries[a.country])}</p>
    ${facts([['Size', a.size], ['Slots at the start', R.airports[i][0]], ['First slot costs', usd(R.airports[i][1])], ...here.map(c => ['Home of', c.name])])}
    <p>Slot prices rise as the airport fills, and depend on what ${esc(W.countries[a.country])} thinks of you. See {{slots}}.</p>${land.length ? `<p>Also in ${esc(W.countries[a.country])}: ${land.map(o => `<a href="#/airport/${o.code}">${o.code}</a> ${esc(o.city)}`).join(', ')}.</p>` : ''}
    <h2>Busiest routes</h2><div id="busy"><p class="dim">Counting passengers…</p></div>`,
    after: async () => { const list = await (await fetch(`/api/busiest?from=${code}`)).json(); if ($('busy')) $('busy').innerHTML = table(['To', '#Distance', '#People a day', '#Standard fare', ''], list.map(r => [`${airport(r.to)} ${esc(W.airports[r.to].city)}`, `${num(r.km)} km`, num(r.people), usd(r.fare), `<a href="#/calculator/${code}-${W.airports[r.to].code}">Try it</a>`])); } };
}
/** A table you can sort by its headings. */
function sortable(box, cols, rows, by, up = false) {
  const draw = () => {
    const v = r => cols[by].v(r), list = [...rows()].sort((a, b) => (typeof v(a) === 'string' ? v(a).localeCompare(v(b)) : v(a) - v(b)) * (up ? 1 : -1));
    box.innerHTML = list.length ? `<div class="scroller"><table class="mid"><thead><tr>${cols.map((c, i) => `<th class="${c.n ? 'n' : ''}"><button data-i="${i}" ${i === by ? `aria-sort="${up ? 'ascending' : 'descending'}"` : ''}>${c.h}${i === by ? (up ? ' ↑' : ' ↓') : ''}</button></th>`).join('')}</tr></thead><tbody>${list.map(r => `<tr class="link">${cols.map(c => `<td class="${c.n ? 'n' : ''}">${c.f(r)}</td>`).join('')}</tr>`).join('')}</tbody></table></div>` : '<p>Nothing matches.</p>';
    for (const b of box.querySelectorAll('th button')) b.onclick = () => { const i = +b.dataset.i; if (i === by) up = !up; else { by = i; up = !cols[i].n; } draw(); box.querySelector(`th button[data-i="${i}"]`).focus(); };
  };
  draw(); return draw;
}
const AFTER = {
  aircraft: () => sortable($('fleet'), [
    { h: 'Aircraft', v: k => k.name, f: k => `<span class="who">${plane(k)}<a href="#/aircraft/${k.kind}">${k.name}</a></span>` }, { h: 'Stage', v: k => k.stage + k.price / 1e9, f: k => W.stages[k.stage] },
    { h: 'Seats', n: 1, v: k => k.class === 'freighter' ? k.seats / 1e3 : k.seats, f: load }, { h: 'Range', n: 1, v: k => k.range, f: k => `${num(k.range)} km` }, { h: 'Speed', n: 1, v: k => k.speed, f: k => `${num(k.speed)} km/h` },
    { h: 'Price', n: 1, v: k => k.price, f: k => usd(k.price) }, { h: 'Upkeep a day', n: 1, v: k => k.upkeep, f: k => usd(k.upkeep) }], () => W.kinds, 1, true),
  airports: () => {
    const q = $('af'), at = new Map(W.airports.map((a, i) => [a, i]));
    const draw = sortable($('places'), [
      { h: 'Airport', v: a => a.code, f: a => `<a href="#/airport/${a.code}">${a.code}</a>` }, { h: 'City', v: a => a.city, f: a => esc(a.city) }, { h: 'Country', v: a => W.countries[a.country], f: a => esc(W.countries[a.country]) },
      { h: 'Size', n: 1, v: a => a.size, f: a => a.size }, { h: 'Slots at the start', n: 1, v: a => R.airports[at.get(a)][0], f: a => R.airports[at.get(a)][0] }, { h: 'First slot', n: 1, v: a => R.airports[at.get(a)][1], f: a => usd(R.airports[at.get(a)][1]) }],
      () => { const t = plain(q.value); return W.airports.filter(a => !t || plain(`${a.code} ${a.city} ${W.countries[a.country]}`).includes(t)); }, 3);
    q.oninput = draw;
  },
  calculator: arg => {
    const [a, b] = (arg || 'DAC-DXB').split('-'); $('ca').value = a; $('cb').value = b;
    let turn = 0;
    const run = async () => {
      const mine = ++turn, [x, y] = ['ca', 'cb'].map(i => $(i).value.trim().toUpperCase()), known = c => W.airports.some(a => a.code === c), box = $('sums');
      if (!known(x) || !known(y) || x === y) { box.innerHTML = '<p>Enter two different airport codes, like DAC and DXB.</p>'; return; }
      history.replaceState(null, '', `#/calculator/${x}-${y}`);
      const r = await (await fetch(`/api/calc?a=${x}&b=${y}&fare=${$('cf').value}&service=${$('cs').value}&size=${$('cn').value}`)).json();
      if (mine !== turn || !$('sums')) return;
      const rows = r.kinds.map((e, i) => e && { ...e, k: W.kinds[i] }).filter(Boolean).sort((p, q) => q.profit - p.profit);
      const part = cargo => table(['Aircraft', '#Round trips a day', cargo ? '#Tonnes carried' : '#Passengers', '#Full', '#Fuel and upkeep', '#Head office', '#Profit a day'], rows.filter(e => (e.k.class === 'freighter') === cargo).map(e => [`<span class="who">${plane(e.k, 84)}<a href="#/aircraft/${e.k.kind}">${e.k.name}</a></span>`, e.trips.toFixed(1), num(e.pax), pct(Math.round(e.load * 100) / 100), usd(e.cost), usd(e.office), `<b class="${e.profit > 0 ? 'good' : 'bad'}">${usd(e.profit)}</b>`]), 'mid');
      const none = rows.every(e => e.k.class === 'freighter');
      box.innerHTML = `<div class="sums"><div><small>Distance</small><b>${num(r.km)} km</b></div><div><small>People a day, both ways</small><b>${num(r.people)}</b></div><div><small>Your ticket</small><b>${usd(r.fare)}</b></div><div><small>Freight a day</small><b>${num(r.tonnes)} t</b></div></div>`
        + (none ? '<p>No passenger plane reaches that far.</p>' : `<h2>Passengers</h2>${part(false)}`) + (rows.some(e => e.k.class === 'freighter') ? `<h2>Freight</h2>${part(true)}` : '');
    };
    for (const i of ['ca', 'cb', 'cf', 'cs', 'cn']) $(i).onchange = run;
    for (const i of ['ca', 'cb']) $(i).oninput = () => { if ($(i).value.trim().length === 3) run(); };
    run();
  },
};

const frontPage = () => ({ title: '', html: `<div class="hero wide"><h1>Airline Game wiki</h1><p>How everything works, from your first turboprop to talking a rival out of a slot at Heathrow.</p><div class="fleet">${[['atr72', '#c2410c'], ['a320', '#1f5fe0'], ['a388', '#00704a']].map(([k, c]) => sideview(k, c, 300)).join('')}</div></div>
  ${GROUPS.map(([g, list]) => `<h2>${g}</h2><div class="doors wide">${list.map(([s, t, i, sum]) => `<a href="#/${s}">${icon(i)}<span><b>${t}</b><small>${sum}</small></span></a>`).join('')}</div>`).join('')}` });
function article(slug, arg) {
  const n = PAGES.findIndex(p => p.slug === slug); if (n < 0) return null;
  const p = PAGES[n], [prev, next] = [PAGES[n - 1], PAGES[n + 1]], body = p.body();
  return { title: p.title, up: slug, html: `<h1>${p.title}</h1>${body}<div class="turn">${prev ? `<a href="#/${prev.slug}">← ${prev.title}</a>` : ''}${next ? `<a href="#/${next.slug}">${next.title} →</a>` : ''}</div>`, after: () => AFTER[slug]?.(arg) };
}
let first = true;
function route() {
  const [slug = '', arg] = decodeURIComponent(location.hash.replace(/^#\/?/, '')).split('/');
  const p = (!slug ? frontPage() : slug === 'aircraft' && arg ? aircraftPage(arg) : slug === 'airport' && arg ? airportPage(arg.toUpperCase()) : article(slug, arg)) || { title: 'No such page', html: '<h1>No such page</h1><p>That link goes nowhere. Try the search, or <a href="#/">start from the front page</a>.</p>' };
  document.title = p.title ? `${p.title} · Airline Game wiki` : 'Airline Game wiki';
  $('page').innerHTML = link(p.html);
  for (const a of $('nav').querySelectorAll('a')) { const on = a.hash === `#/${p.up}`; a.classList.toggle('on', on); if (on) { a.setAttribute('aria-current', 'page'); a.scrollIntoView({ block: 'nearest' }); } else a.removeAttribute('aria-current'); }
  menu(false); $('hits').hidden = true; p.after?.();
  if (!first) { scrollTo(0, 0); $('page').focus({ preventScroll: true }); } first = false;
}
const menu = on => { document.body.classList.toggle('menu', on); $('menu').setAttribute('aria-expanded', on); };

// ---- search -----------------------------------------------------------------------
const plain = s => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
let index;
/** A few words either side of a match. */
const around = (t, at) => { const from = at > 30 ? t.indexOf(' ', at - 30) + 1 : 0; return `${from ? '…' : ''}${t.slice(from, at + 70).replace(/ \S*$/, '')}…`; };
function search(text) {
  const q = plain(text).trim(); if (!q) return [];
  index ||= [...PAGES.map(p => { const t = words(p.body()); return { t: p.title, sub: p.sum, href: `#/${p.slug}`, text: t, low: plain(t), k: 0 }; }),
    ...W.kinds.map(k => ({ t: k.name, sub: `Aircraft, ${load(k)}${k.class === 'freighter' ? '' : ' seats'}`, href: `#/aircraft/${k.kind}`, low: '', k: 1 })),
    ...W.airports.map(a => ({ t: `${a.code}, ${a.city}`, sub: `Airport, ${W.countries[a.country]}`, href: `#/airport/${a.code}`, low: plain(W.countries[a.country]), k: 1 }))].map(e => ({ ...e, name: plain(e.t) }));
  return index.map(e => {
    const n = e.name.indexOf(q), at = e.low.indexOf(q);
    const s = n === 0 ? 100 : n > 0 ? /[a-z0-9]/.test(e.name[n - 1]) ? 40 : 80 : at >= 0 ? (e.k ? 10 : 20 + Math.min(e.low.split(q).length, 15)) : 0;
    return { ...e, s: s && s - e.k, sub: s < 40 && at >= 0 && e.text ? around(e.text, at) : e.sub };
  }).filter(e => e.s).sort((a, b) => b.s - a.s).slice(0, 9);
}
let pick = 0;
function hits() {
  const list = search($('q').value); pick = Math.min(pick, Math.max(0, list.length - 1));
  $('hits').hidden = !$('q').value.trim();
  $('hits').innerHTML = list.length ? list.map((e, i) => `<a href="${e.href}" class="${i === pick ? 'on' : ''}"><b>${esc(e.t)}</b><small>${esc(e.sub)}</small></a>`).join('') : '<p>Nothing found. Try another word.</p>';
}
const leave = () => { $('q').value = ''; $('hits').hidden = true; pick = 0; };
$('q').oninput = () => { pick = 0; hits(); };
$('q').onkeydown = e => {
  const all = $('hits').querySelectorAll('a');
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); if (all.length) { pick = (pick + (e.key === 'ArrowDown' ? 1 : all.length - 1)) % all.length; hits(); $('hits').querySelector('.on').scrollIntoView({ block: 'nearest' }); } }
  else if (e.key === 'Enter' && all[pick]) { location.hash = all[pick].hash; leave(); $('q').blur(); }
  else if (e.key === 'Escape') { leave(); $('q').blur(); }
};
$('hits').onclick = e => { if (e.target.closest('a')) leave(); };
document.addEventListener('click', e => { if (!e.target.closest('#find')) $('hits').hidden = true; });
addEventListener('keydown', e => { if (e.key === '/' && !/INPUT|SELECT/.test(e.target.tagName)) { e.preventDefault(); $('q').focus(); } else if (e.key === 'Escape') menu(false); });
$('menu').onclick = () => menu(!document.body.classList.contains('menu'));

(async () => {
  $('brand').innerHTML = `${icon('plane')}<span>Airline Game wiki</span>`; $('brand').setAttribute('aria-label', 'Airline Game wiki, front page');
  $('menu').innerHTML = '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M4 12h16M4 17h16"/></svg>';
  try { [W, R] = await Promise.all(['/api/world', '/api/rules'].map(async u => (await fetch(u)).json())); } catch { $('page').innerHTML = '<h1>The game isn’t running</h1><p>The wiki is part of the game. Start it, then reload this page.</p>'; return; }
  $('nav').innerHTML = GROUPS.map(([g, list]) => `<b>${g}</b>${list.map(([s, t]) => `<a href="#/${s}">${t}</a>`).join('')}`).join('');
  addEventListener('hashchange', route); route();
})();
