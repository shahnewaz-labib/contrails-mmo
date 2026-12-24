# Airline Game (working title)

Run a real airline on a live world map: 24 airlines to pick from, 247 airports in 191 countries, real aircraft.
Start with two turboprops, end with an A380. Fight rivals, break promises. Highest company value after 3 game years wins (about an hour at normal speed).

    ./airline-game --lan      # then open http://localhost:8787

`./airline-game` is a copy of the built program, so it runs even when the build disk isn't mounted. After changing the
code or anything in `web/`, rebuild and copy it again:

    cargo build --release && cp /mnt/ugreen/build/airline-game/release/airline-game .

If `/mnt/ugreen` is missing, put `CARGO_TARGET_DIR=/tmp/airline-build` in front and copy from there.

`--lan` lets other devices on your network join. Without it, only this machine can. `--port N` changes the port.

## Playing together

Each player takes a seat in one airline; scripted rivals fly the rest. Joining gives your browser a private key, so
nobody else can fly your planes. To switch devices, open Settings and use "Move to another device". The first
player is the host, who can start a new game or free a seat. So can anyone at the machine running the game.

Alone, a dilemma card pauses the game. With company it waits 10 days for an answer. If everyone leaves, the world stops.

The game saves to `save.json` every few seconds, in the folder you start it from. It holds the seat keys, so don't share
it. Starting a new game keeps the old one as `save-previous.json`.

The wiki explains every rule to players. It's part of the game: open http://localhost:8787/wiki, or **More → Wiki**.

## Rules (v2)

**Career.** Six stages: Startup, Regional, International, Major, Global, World-Class. Each has two or three goals and
unlocks bigger aircraft. Major opens freight and a second hub, Global a third, World-Class up to five.

**Hubs.** Every route starts at one of your hubs. You own the terminal there, so your routes need no slot at that end.
Hubs can be upgraded for +4% and then +10% income on every route that touches them.

**Loans.** The bank lends against what your planes would sell for. Interest climbs from 8% to 25% a year as you near your limit, and 2% of the debt falls due each month. Go over the limit and it calls in the loan: 30 days to fix it, or it takes planes. Thirty days in a row below zero is bankruptcy.

**Connecting travellers.** People change planes at your hubs if there are empty seats on both flights, the trip is over
450 km, the detour is under 1.5 times the direct distance, and you don't already fly it direct.

**Fares, service and rating.** Three fare levels (or fine tune), and three service levels at $3, $9 or $20 a seat. Better
service, better cabins, well-kept planes and kept promises raise your star rating, which draws passengers.

**Mastery.** Routes earn Bronze, Silver, Gold and Platinum as they carry people: +2% income each.

**Research.** Twelve upgrades in four branches, one at a time, paid in cash and game days.

**Aircraft.** 31 types. Each plane can get better fuel burn, extra range, or a packed or premium cabin.

**Freight.** Freighters fly their own routes alongside passengers. Contracts pay a bonus for tonnes delivered in time.

**Challenges.** Three a month, the same for every airline. Each pays cash; all three earn Gold Wings.

**Economy.** Each city pair has a limited pool of daily passengers, split by fare, number of flights and
reputation. Profit is tickets minus fuel, upkeep and head office costs. Those grow with
the network, but small planes on short hops pay only a fraction of what a jet route does. There is one
drifting world fuel price. Below zero cash for 30 days means bankruptcy protection: half the routes and all
parked planes go, some debt is forgiven, and you keep playing.

**Airports.** Every route uses one slot at each end that isn't your own hub, and there are few of them. A slot freed at a full
airport is auctioned for 8 days, and packed airports occasionally add one.

**Slots change hands.** You can offer a rival money for a slot, and they can sell, refuse or name a price. If they refuse you can
squeeze them: a fare war that ends when they give up the slot, sell it, or hold out for 90 days. It also undercuts up to three
of their routes where you fly to both ends, and you pay half of what that costs them. Nobody is ever forced to give a slot up.

**Politics.** Countries have an opinion of you from -100 to 100. It moves slot prices, and at -60 you are banned from
new routes. Carrying over half of a country's passengers (three quarters at home, once it has 5 routes) builds heat. At 100 you are
fined and lose a route. Lobbying costs $2M a month per country.

**Diplomacy.** Deals run 180 days and can include a daily payment either way. A codeshare lets passengers change
between the two airlines where their routes meet, and draws more people to both; you can have three partners. In a
non-compete each side promises to leave named routes alone, or not to open a hub somewhere. Rivals offer deals that
pay, name a price when the price is the problem, and say why when they refuse. Deals can be renewed in their last 25
days, and letting one run out is free. Fare wars pin shared routes at 65% fares until someone surrenders their best shared
route, or 90 days pass. Breaking a deal early costs 25 trust with everyone.

**Consequences.** Planes wear out, and lean maintenance leads to incidents. Dilemma cards arrive every month or so.

Airline and aircraft names are real; everything they do in the game is made up. Rivals get random personalities each
game. Borders and coastlines are from Natural Earth (disputed borders are dashed).

## API

Humans, scripted rivals and future agents all use the same commands (`Command` in `src/sim.rs`). Everything is JSON.

    GET  /api/lobby                              # who is playing, no key needed
    GET  /api/world                              # airports, countries, aircraft: fetch once
    GET  /api/rules                              # the numbers behind the rules, as the wiki shows them
    GET  /api/calc?a=DAC&b=DXB                   # what each plane would earn there on an empty map; also size, fare, service
    GET  /api/busiest?from=DAC                   # the 12 busiest routes from an airport
    POST /api/join  {"airline":1,"agent":true}   # returns {"key":"...","airline":1}

Send the key with everything else as `Authorization: Bearer <key>`:

    GET  /api/state            # add ?seen=<version> to get just your money back until something changes
    GET  /api/history                            # everyone's company value, day by day, in steps of $100K
    GET  /api/paper                              # this month's front page; ?no=12 for an old one
    GET  /api/ideas                              # best investments within reach
    GET  /api/fits?plane=3                       # where that plane would earn most, and how each hub does for it
    GET  /api/slots?airport=BOM                  # who holds slots there, their price, and what a squeeze costs
    GET  /api/deal?with=1&deal=codeshare         # what a deal would do for each side; or deal=non_compete
    GET  /api/quote?a=DXB&b=DAC                  # also &cargo=1, &fare=1.25&service=premium
    POST /api/cmd   {"type":"open_route","a":"DXB","b":"DAC","kind":"a320","borrow":true}
    POST /api/speed {"speed":0}                  # 0 to 3; people only, unless no people are playing
    POST /api/leave {}

## Code

- `src/world.rs` aircraft, airlines, demand; `src/places.rs` countries and airports (append only)
- `src/sim.rs` all the rules; deterministic for a given seed, commands and handovers
- `src/deals.rs` codeshares and non-competes: what they're worth, terms, answers
- `src/slots.rs` buying, selling and squeezing for airport slots
- `src/bank.rs` loans: limits, interest, payments, seizures, bankruptcy
- `src/growth.rs` career, hubs, connections, research, upgrades, contracts, challenges
- `src/paper.rs` The Contrail: turns each month's events into a front page (`--headless 1 --papers` prints them)
- `src/fits.rs` where one plane would earn most, from every hub
- `src/insight.rs` why a route loses money, and what to try
- `src/ai.rs` scripted rivals
- `src/guide.rs` what the wiki shows: numbers taken from the rules, and the route calculator
- `src/main.rs` seats, clock, web server, and `--headless N` to play N scripted games for balance checks
- `web/app.js` map and panels; `web/art.js` drawings
- `web/wiki.js` the players' wiki. Change its words when a rule changes; most numbers follow by themselves

Map data: Natural Earth. Airport locations: OurAirports. Both public domain. Typeface: Figtree (SIL Open Font License).
