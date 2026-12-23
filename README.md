# Airline Game (working title)

Run a real airline on a live map: pick Biman, Emirates, IndiGo and more, and fly real aircraft. Drag routes, fight rivals, break promises.
Highest company value after 3 game years wins (about an hour at normal speed).

    cargo build --release
    /mnt/ugreen/build/airline-game/release/airline-game   # then open http://localhost:8787

Add `--lan` to play from other devices on your network. There are no logins: anyone on the network can play, and every
device controls the same airline.

The game autosaves to `save.json` in the folder you start it from.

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

Humans, scripted rivals and future agents all use the same commands (`Command` in `src/sim.rs`).

    GET  /api/state?airline=1
    GET  /api/quote?airline=1&a=DXB&b=DAC
    POST /api/cmd   {"airline":1,"type":"open_route","a":"DXB","b":"DAC","kind":"a320"}
    POST /api/speed {"speed":0}      # 0 to 3

`--agents 1,2` hands those seats to the API instead of the scripted rivals. `--port N` changes the port.
Without `--lan` the server only listens on this machine. It has no logins yet.

## Code

- `src/world.rs` airports, planes, demand
- `src/sim.rs` all the rules; deterministic for a given seed and commands
- `src/ai.rs` scripted rivals
- `src/main.rs` clock, web server, and `--headless N` to play N scripted games for balance checks
- `web/` the client
