# Airline Game (working title)

Run a real airline on a live world map: 24 airlines to pick from, 221 airports in 191 countries, real aircraft.
Drag routes, fight rivals, break promises. Highest company value after 3 game years wins (about an hour at normal speed).

    cargo build --release
    /mnt/ugreen/build/airline-game/release/airline-game --lan   # then open http://localhost:8787

`--lan` lets other devices on your network join. Without it, only this machine can. `--port N` changes the port.

## Playing together

Each player takes a seat in one airline; scripted rivals fly the rest. Joining gives your browser a private key, so
nobody else can fly your planes. To switch devices, open your company panel and use "Move to another device". The first
player is the host, who can start a new game or free a seat. So can anyone at the machine running the game.

Alone, a dilemma card pauses the game. With company it waits 10 days for an answer. If everyone leaves, the world stops.

The game saves to `save.json` every few seconds, in the folder you start it from. It holds the seat keys, so don't share
it. Starting a new game keeps the old one as `save-previous.json`.

## Rules (v1)

**Economy.** Each city pair has a limited pool of daily passengers, split by fare, number of flights and
reputation. Profit is tickets minus fuel, upkeep and office costs (which grow with the network). There is one
drifting world fuel price. Below zero cash for 30 days means bankruptcy protection: half the routes and all
parked planes go, some debt is forgiven, and you keep playing.

**Airports.** Every route uses one slot at both ends. A slot freed at a full airport is auctioned for 8 days, and
packed airports occasionally add one.

**Politics.** Countries have an opinion of you from -100 to 100. It moves slot prices, and at -60 you are banned from
new routes. Carrying over half of a country's passengers (once it has 5 routes) builds heat. At 100 you are
fined and lose a route. Lobbying costs $2M a month per country.

**Diplomacy.** Codeshares make both airlines more attractive where networks touch. Non-competes block new routes on
top of each other. Fare wars pin shared routes at 65% fares until someone surrenders their best shared
route, or 90 days pass. Breaking a deal costs 25 trust with everyone.

**Consequences.** Planes wear out, and lean maintenance leads to incidents. Dilemma cards arrive every month or so.

Airline and aircraft names are real; everything they do in the game is made up. Rivals get random personalities each
game. Borders and coastlines are from Natural Earth (disputed borders are dashed).

## API

Humans, scripted rivals and future agents all use the same commands (`Command` in `src/sim.rs`). Everything is JSON.

    GET  /api/lobby                              # who is playing, no key needed
    GET  /api/world                              # airports, countries, aircraft: fetch once
    POST /api/join  {"airline":1,"agent":true}   # returns {"key":"...","airline":1}

Send the key with everything else as `Authorization: Bearer <key>`:

    GET  /api/state
    GET  /api/ideas                              # best investments within reach
    GET  /api/quote?a=DXB&b=DAC
    POST /api/cmd   {"type":"open_route","a":"DXB","b":"DAC","kind":"a320","borrow":true}
    POST /api/speed {"speed":0}                  # 0 to 3; people only, unless no people are playing
    POST /api/leave {}

## Code

- `src/world.rs` aircraft, airlines, demand; `src/places.rs` countries and airports (append only)
- `src/sim.rs` all the rules; deterministic for a given seed, commands and handovers
- `src/ai.rs` scripted rivals
- `src/main.rs` seats, clock, web server, and `--headless N` to play N scripted games for balance checks
- `web/app.js` map and panels; `web/art.js` drawings

Map data: Natural Earth. Airport locations: OurAirports. Both public domain.
