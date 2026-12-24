//! Static world data: airports, countries, plane types.
use crate::places::MORE;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Copy)]
pub struct Airport {
    pub code: &'static str,
    pub city: &'static str,
    pub country: usize,
    pub lat: f64,
    pub lon: f64,
    /// Relative size; drives demand and slot prices.
    pub size: f64,
    pub slots: u32,
}

pub use crate::places::COUNTRIES;

pub const fn ap(code: &'static str, city: &'static str, country: usize, lat: f64, lon: f64, size: f64, slots: u32) -> Airport {
    Airport { code, city, country, lat, lon, size, slots }
}

const FIRST: [Airport; 20] = [
    ap("DAC", "Dhaka", 0, 23.84, 90.40, 6.5, 9),
    ap("CGP", "Chattogram", 0, 22.25, 91.81, 2.5, 5),
    ap("CCU", "Kolkata", 1, 22.65, 88.45, 5.0, 7),
    ap("DEL", "Delhi", 1, 28.57, 77.10, 10.0, 12),
    ap("BOM", "Mumbai", 1, 19.09, 72.87, 9.0, 10),
    ap("MAA", "Chennai", 1, 12.99, 80.17, 5.5, 7),
    ap("BLR", "Bengaluru", 1, 13.20, 77.71, 6.5, 8),
    ap("CMB", "Colombo", 2, 7.18, 79.88, 4.5, 7),
    ap("MLE", "Malé", 3, 4.19, 73.53, 3.0, 5),
    ap("KTM", "Kathmandu", 4, 27.70, 85.36, 3.5, 5),
    ap("KHI", "Karachi", 5, 24.91, 67.16, 6.0, 8),
    ap("LHE", "Lahore", 5, 31.52, 74.40, 5.0, 7),
    ap("ISB", "Islamabad", 5, 33.55, 72.83, 3.5, 6),
    ap("DXB", "Dubai", 6, 25.25, 55.36, 10.0, 12),
    ap("AUH", "Abu Dhabi", 6, 24.43, 54.65, 5.0, 8),
    ap("DOH", "Doha", 7, 25.27, 51.61, 6.5, 8),
    ap("RUH", "Riyadh", 8, 24.96, 46.70, 6.5, 8),
    ap("JED", "Jeddah", 8, 21.68, 39.16, 7.0, 9),
    ap("MCT", "Muscat", 9, 23.59, 58.28, 4.0, 6),
    ap("KWI", "Kuwait City", 10, 29.23, 47.97, 4.5, 6),
];

const COUNT: usize = FIRST.len() + MORE.len();
pub static AIRPORTS: [Airport; COUNT] = {
    let mut all = [FIRST[0]; COUNT];
    let mut i = 0;
    while i < COUNT {
        all[i] = if i < FIRST.len() { FIRST[i] } else { MORE[i - FIRST.len()] };
        i += 1;
    }
    all
};

pub fn airport(code: &str) -> Option<usize> {
    AIRPORTS.iter().position(|a| a.code == code)
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Atr42, Atr72, Dh8d, E175, Crj9, E190, E195, Bcs1, Bcs3, A319, B737, B738, B38m, A320, A321, B752, B763, A343, B788, A339, B789, B78x, A359, B77w, Conc, B748, A388, At7f, B73f, B76f, B77f,
}

pub const KINDS: [Kind; 31] = {
    use Kind::*;
    [Atr42, Atr72, Dh8d, E175, Crj9, E190, E195, Bcs1, Bcs3, A319, B737, B738, B38m, A320, A321, B752, B763, A343, B788, A339, B789, B78x, A359, B77w, Conc, B748, A388, At7f, B73f, B76f, B77f]
};

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Class { Regional, Narrowbody, Widebody, Flagship, Freighter }

pub struct Spec {
    pub name: &'static str,
    pub class: Class,
    /// Career stage that unlocks it.
    pub stage: usize,
    /// Seats, or tonnes for a freighter.
    pub seats: f64,
    pub range: f64,
    pub speed: f64,
    pub price: f64,
    /// Fuel dollars per km at a fuel price of 1.0.
    pub burn: f64,
    /// Crew, parts and leases, dollars per day.
    pub upkeep: f64,
    /// Wingspan in metres, for drawing.
    pub span: f64,
    pub best: &'static str,
}

impl Kind {
    pub fn spec(self) -> Spec {
        use Class::*;
        // Seats, range and speed are close to the real aircraft; money is tuned for play.
        let (name, class, stage, seats, range, speed, price, burn, upkeep, span, best) = match self {
            Kind::Atr42 => ("ATR 42-600", Regional, 0, 48.0, 1300.0, 500.0, 5.5e6, 1.05, 10e3, 25.0, "Short, quiet hops"),
            Kind::Atr72 => ("ATR 72-600", Regional, 0, 72.0, 1500.0, 500.0, 8e6, 1.3, 14e3, 27.0, "Busy short hops"),
            Kind::Dh8d => ("Dash 8-400", Regional, 0, 78.0, 2000.0, 660.0, 10e6, 1.65, 17e3, 28.0, "Short routes where speed counts"),
            Kind::E175 => ("Embraer E175", Regional, 0, 80.0, 3000.0, 820.0, 12e6, 1.9, 20e3, 29.0, "Quieter routes up to 3,000 km"),
            Kind::Crj9 => ("CRJ900", Regional, 1, 88.0, 2700.0, 830.0, 12.5e6, 1.85, 21e3, 25.0, "Short, busy jet routes"),
            Kind::E190 => ("Embraer E190-E2", Regional, 1, 110.0, 3800.0, 830.0, 15e6, 2.05, 26e3, 34.0, "Busy regional routes"),
            Kind::E195 => ("Embraer E195-E2", Regional, 1, 136.0, 4800.0, 830.0, 18e6, 2.3, 31e3, 35.0, "The busiest regional routes"),
            Kind::Bcs1 => ("Airbus A220-100", Narrowbody, 2, 115.0, 5000.0, 830.0, 16.5e6, 2.05, 27e3, 35.0, "Long, thin routes"),
            Kind::Bcs3 => ("Airbus A220-300", Narrowbody, 2, 140.0, 5200.0, 830.0, 19.5e6, 2.3, 32e3, 35.0, "Medium routes, steady demand"),
            Kind::A319 => ("Airbus A319", Narrowbody, 2, 138.0, 6000.0, 830.0, 18e6, 2.55, 33e3, 34.0, "Quieter mainline routes"),
            Kind::B737 => ("Boeing 737-700", Narrowbody, 2, 140.0, 5500.0, 835.0, 17e6, 2.6, 33e3, 34.0, "Medium routes on a budget"),
            Kind::B738 => ("Boeing 737-800", Narrowbody, 2, 176.0, 5200.0, 840.0, 20e6, 3.05, 40e3, 36.0, "Busy routes on a budget"),
            Kind::B38m => ("Boeing 737 MAX 8", Narrowbody, 2, 174.0, 6500.0, 840.0, 22.5e6, 2.85, 41e3, 36.0, "Busy medium routes"),
            Kind::A320 => ("Airbus A320neo", Narrowbody, 2, 180.0, 6300.0, 830.0, 24e6, 2.9, 40e3, 36.0, "Busy short and medium routes"),
            Kind::A321 => ("Airbus A321neo", Narrowbody, 2, 220.0, 7400.0, 830.0, 29e6, 3.4, 46e3, 36.0, "The busiest medium routes"),
            Kind::B752 => ("Boeing 757-200", Narrowbody, 2, 200.0, 7200.0, 850.0, 21e6, 3.9, 46e3, 38.0, "Long routes on a budget"),
            Kind::B763 => ("Boeing 767-300ER", Widebody, 3, 260.0, 11000.0, 850.0, 35e6, 5.5, 66e3, 48.0, "Busy medium-haul routes"),
            Kind::A343 => ("Airbus A340-300", Widebody, 3, 280.0, 13500.0, 870.0, 36e6, 7.1, 72e3, 60.0, "Very long routes on a budget"),
            Kind::B788 => ("Boeing 787-8", Widebody, 3, 250.0, 12000.0, 905.0, 43e6, 4.8, 65e3, 60.0, "Long routes, medium demand"),
            Kind::A339 => ("Airbus A330-900", Widebody, 3, 300.0, 13300.0, 870.0, 46e6, 6.0, 74e3, 64.0, "Busy long routes"),
            Kind::B789 => ("Boeing 787-9", Widebody, 4, 290.0, 14000.0, 905.0, 49e6, 5.4, 75e3, 60.0, "Busy long routes"),
            Kind::B78x => ("Boeing 787-10", Widebody, 4, 335.0, 11800.0, 905.0, 56e6, 6.1, 83e3, 60.0, "Very busy long routes"),
            Kind::A359 => ("Airbus A350-900", Widebody, 4, 320.0, 15000.0, 905.0, 57e6, 5.8, 81e3, 65.0, "Busy, very long routes"),
            Kind::B77w => ("Boeing 777-300ER", Widebody, 4, 380.0, 13600.0, 905.0, 62e6, 7.9, 96e3, 65.0, "Trunk routes"),
            Kind::Conc => ("Concorde", Flagship, 5, 100.0, 7200.0, 2150.0, 70e6, 13.0, 110e3, 26.0, "Rich people in a hurry"),
            Kind::B748 => ("Boeing 747-8", Flagship, 5, 420.0, 14300.0, 910.0, 74e6, 9.6, 115e3, 68.0, "Only the busiest long routes"),
            Kind::A388 => ("Airbus A380-800", Flagship, 5, 520.0, 14800.0, 905.0, 88e6, 11.5, 140e3, 80.0, "Mega routes between giant cities"),
            Kind::At7f => ("ATR 72-600F", Freighter, 3, 9.0, 1500.0, 500.0, 9e6, 1.3, 12e3, 27.0, "Parcels to small places"),
            Kind::B73f => ("Boeing 737-800BCF", Freighter, 3, 23.0, 3700.0, 840.0, 21e6, 3.0, 30e3, 36.0, "Regional freight"),
            Kind::B76f => ("Boeing 767-300F", Freighter, 3, 52.0, 6000.0, 850.0, 40e6, 5.4, 52e3, 48.0, "Medium-haul freight"),
            Kind::B77f => ("Boeing 777F", Freighter, 4, 102.0, 9000.0, 905.0, 68e6, 7.8, 84e3, 65.0, "Heavy long-haul freight"),
        };
        Spec { name, class, stage, seats, range, speed, price, burn, upkeep, span, best }
    }
    /// Share of head office a plane takes up: seats times distance, where 1 is a typical jet route.
    pub fn work(self, trips: f64, km: f64) -> f64 {
        let seats = self.spec().seats * if self.cargo() { 5.0 } else { 1.0 };
        trips * 2.0 * seats * km / 2.5e6
    }
    pub fn cargo(self) -> bool { self.spec().class == Class::Freighter }
    /// Fares as a multiple of an ordinary seat.
    pub fn premium(self) -> f64 { if self == Kind::Conc { 2.6 } else { 1.0 } }
    /// Round trips one plane flies per day over a distance.
    pub fn trips(self, km: f64) -> f64 {
        16.0 / (2.0 * (km / self.spec().speed + 0.9))
    }
}

/// (distance in km, base demand) for every pair, worked out once.
static PAIRS: LazyLock<Vec<(f64, f64)>> = LazyLock::new(|| {
    (0..COUNT * COUNT).map(|i| { let (a, b) = (i / COUNT, i % COUNT); let km = measure(a, b); (km, gravity(a, b, km)) }).collect()
});

pub fn distance(a: usize, b: usize) -> f64 { PAIRS[a * COUNT + b].0 }

/// Base passengers per day, both directions together.
pub fn demand(a: usize, b: usize) -> f64 { PAIRS[a * COUNT + b].1 }

fn measure(a: usize, b: usize) -> f64 {
    let (p, q) = (&AIRPORTS[a], &AIRPORTS[b]);
    let (la, lb) = (p.lat.to_radians(), q.lat.to_radians());
    let dl = (q.lon - p.lon).to_radians();
    let h = ((lb - la) / 2.0).sin().powi(2) + la.cos() * lb.cos() * (dl / 2.0).sin().powi(2);
    2.0 * 6371.0 * h.sqrt().asin()
}

/// Freight in tonnes per day, both directions together.
pub fn freight(a: usize, b: usize) -> f64 {
    // Freight cares about distance less than people do, and rarely flies short hops.
    let km = distance(a, b);
    demand(a, b) * 0.17 * (km / 1200.0).clamp(0.35, 1.5)
}
/// Dollars per tonne.
pub fn freight_rate(km: f64) -> f64 { 420.0 + 0.27 * km }

/// Reference one-way fare. A route's fare is a multiple of this.
pub fn ref_fare(km: f64) -> f64 { 45.0 + 0.085 * km }

fn gravity(a: usize, b: usize, km: f64) -> f64 {
    let (p, q) = (&AIRPORTS[a], &AIRPORTS[b]);
    let far = if km > 1500.0 { (1500.0 / km).powf(0.3) } else { 1.0 };
    let near = (km / 400.0).min(1.0);
    // Workers fly between South Asia and the Gulf in huge numbers.
    let (gulf, south_asia) = (|c: usize| (6..11).contains(&c), |c: usize| c < 6);
    let corridor = if gulf(p.country) && south_asia(q.country) || south_asia(p.country) && gulf(q.country) { 1.5 }
        else if p.country == q.country { 0.65 } else { 0.95 };
    14.0 * p.size * q.size * far * near * corridor
}

pub struct Carrier { pub code: &'static str, pub name: &'static str, pub home: &'static str, pub color: &'static str }

const fn carrier(code: &'static str, name: &'static str, home: &'static str, color: &'static str) -> Carrier {
    Carrier { code, name, home, color }
}

/// Playable airlines.
pub const CARRIERS: [Carrier; 24] = [
    carrier("BG", "Biman Bangladesh", "DAC", "#00704a"),
    carrier("EK", "Emirates", "DXB", "#d0021b"),
    carrier("6E", "IndiGo", "DEL", "#2b3fbf"),
    carrier("PK", "PIA", "KHI", "#946000"),
    carrier("UL", "SriLankan", "CMB", "#00808c"),
    carrier("QR", "Qatar Airways", "DOH", "#8a1f5c"),
    carrier("AI", "Air India", "BOM", "#c2410c"),
    carrier("SV", "Saudia", "JED", "#4d6b1f"),
    carrier("EY", "Etihad", "AUH", "#7a5c2e"),
    carrier("RA", "Nepal Airlines", "KTM", "#b0186e"),
    carrier("WY", "Oman Air", "MCT", "#0e6f8c"),
    carrier("KU", "Kuwait Airways", "KWI", "#1d6fb8"),
    carrier("TK", "Turkish Airlines", "IST", "#3d434c"),
    carrier("SQ", "Singapore Airlines", "SIN", "#c96f00"),
    carrier("BA", "British Airways", "LHR", "#5f2c91"),
    carrier("DL", "Delta", "ATL", "#0a7fc2"),
    carrier("ET", "Ethiopian", "ADD", "#5c7a00"),
    carrier("LA", "LATAM", "GRU", "#c2185b"),
    carrier("QF", "Qantas", "SYD", "#b3362b"),
    carrier("LH", "Lufthansa", "FRA", "#17365c"),
    carrier("AF", "Air France", "CDG", "#31479e"),
    carrier("NH", "ANA", "HND", "#1a5fb4"),
    carrier("CA", "Air China", "PEK", "#a3182d"),
    carrier("KE", "Korean Air", "ICN", "#2f8fa8"),
];

/// Seats are filled in this order after the player's own pick.
pub const CAST: [&str; 10] = ["EK", "6E", "PK", "UL", "TK", "SQ", "BA", "DL", "BG", "ET"];
pub const SEATS: usize = 9;
