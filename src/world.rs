//! Static world data: airports, countries, plane types.
use serde::{Deserialize, Serialize};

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

pub const COUNTRIES: [&str; 11] = [
    "Bangladesh", "India", "Sri Lanka", "Maldives", "Nepal", "Pakistan",
    "UAE", "Qatar", "Saudi Arabia", "Oman", "Kuwait",
];
/// Countries from this index on are Gulf states (labour corridor demand bonus).
const GULF_FROM: usize = 6;

const fn ap(code: &'static str, city: &'static str, country: usize, lat: f64, lon: f64, size: f64, slots: u32) -> Airport {
    Airport { code, city, country, lat, lon, size, slots }
}

pub const AIRPORTS: [Airport; 20] = [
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

pub fn airport(code: &str) -> Option<usize> {
    AIRPORTS.iter().position(|a| a.code == code)
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Atr72, E195, B38m, A320, A321, A339, B789, B77w, A388 }

pub const KINDS: [Kind; 9] = [
    Kind::Atr72, Kind::E195, Kind::B38m, Kind::A320, Kind::A321, Kind::A339, Kind::B789, Kind::B77w, Kind::A388,
];

pub struct Spec {
    pub name: &'static str,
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
}

impl Kind {
    pub fn spec(self) -> Spec {
        // Seats, range and speed are close to the real aircraft; money is tuned for play.
        let (name, seats, range, speed, price, burn, upkeep, span) = match self {
            Kind::Atr72 => ("ATR 72-600", 72.0, 1500.0, 500.0, 8e6, 1.3, 14e3, 27.0),
            Kind::E195 => ("Embraer E195-E2", 136.0, 4800.0, 830.0, 18e6, 2.3, 31e3, 35.0),
            Kind::B38m => ("Boeing 737 MAX 8", 174.0, 6500.0, 840.0, 22.5e6, 2.85, 41e3, 36.0),
            Kind::A320 => ("Airbus A320neo", 180.0, 6300.0, 830.0, 24e6, 2.9, 40e3, 36.0),
            Kind::A321 => ("Airbus A321neo", 220.0, 7400.0, 830.0, 29e6, 3.4, 46e3, 36.0),
            Kind::A339 => ("Airbus A330-900", 300.0, 13300.0, 870.0, 46e6, 6.0, 74e3, 64.0),
            Kind::B789 => ("Boeing 787-9", 290.0, 14000.0, 905.0, 49e6, 5.4, 75e3, 60.0),
            Kind::B77w => ("Boeing 777-300ER", 380.0, 13600.0, 905.0, 62e6, 7.9, 96e3, 65.0),
            Kind::A388 => ("Airbus A380-800", 520.0, 14800.0, 905.0, 88e6, 11.5, 140e3, 80.0),
        };
        Spec { name, seats, range, speed, price, burn, upkeep, span }
    }
    /// Round trips one plane flies per day over a distance.
    pub fn trips(self, km: f64) -> f64 {
        16.0 / (2.0 * (km / self.spec().speed + 0.9))
    }
}

pub fn distance(a: usize, b: usize) -> f64 {
    let (p, q) = (&AIRPORTS[a], &AIRPORTS[b]);
    let (la, lb) = (p.lat.to_radians(), q.lat.to_radians());
    let dl = (q.lon - p.lon).to_radians();
    let h = ((lb - la) / 2.0).sin().powi(2) + la.cos() * lb.cos() * (dl / 2.0).sin().powi(2);
    2.0 * 6371.0 * h.sqrt().asin()
}

/// Reference one-way fare. A route's fare is a multiple of this.
pub fn ref_fare(km: f64) -> f64 { 45.0 + 0.085 * km }

/// Base passengers per day, both directions together.
pub fn demand(a: usize, b: usize) -> f64 {
    let (p, q) = (&AIRPORTS[a], &AIRPORTS[b]);
    let km = distance(a, b);
    let far = if km > 1500.0 { (1500.0 / km).powf(0.3) } else { 1.0 };
    let near = (km / 400.0).min(1.0);
    let corridor = if (p.country >= GULF_FROM) != (q.country >= GULF_FROM) { 1.5 }
        else if p.country == q.country { 0.65 } else { 0.95 };
    14.0 * p.size * q.size * far * near * corridor
}

pub struct Carrier { pub code: &'static str, pub name: &'static str, pub home: &'static str, pub color: &'static str }

const fn carrier(code: &'static str, name: &'static str, home: &'static str, color: &'static str) -> Carrier {
    Carrier { code, name, home, color }
}

/// Playable airlines. The first four you didn't pick become your rivals.
pub const CARRIERS: [Carrier; 12] = [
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
];
