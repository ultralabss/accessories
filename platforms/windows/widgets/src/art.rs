//! Filled pictures for the weather, 24 units wide, and those icons that need more than filling.

pub struct Part {
    pub path: &'static str,
    /// Drawn as a line this wide, or filled.
    pub line: Option<f32>,
    /// `None` is the colour the widget asks for.
    pub rgb: Option<[u8; 3]>,
}
const fn full(path: &'static str, rgb: Option<[u8; 3]>) -> Part {
    Part { path, line: None, rgb }
}
const fn line(path: &'static str, w: f32, rgb: Option<[u8; 3]>) -> Part {
    Part { path, line: Some(w), rgb }
}
const YELLOW: Option<[u8; 3]> = Some([255, 212, 38]);
const RAIN: Option<[u8; 3]> = Some([100, 201, 240]);
const MOON: Option<[u8; 3]> = Some([246, 236, 200]);
/// A cloud with room below it, and one with room above it.
const HIGH: &str = "M16.8 14H8.6a5.6 5.6 0 1 1 5.4-7.3h2.2a3.7 3.7 0 1 1 .6 7.3Z";
const LOW: &str = "M15 20.5H7.5a4.9 4.9 0 1 1 4.7-6.4h2a3.2 3.2 0 1 1 .8 6.4Z";
const UMBRELLA: &str = "M20.992 13a1 1 0 0 0 .97-1.274 10.284 10.284 0 0 0-19.923 0A1 1 0 0 0 3 13z";

static ART: &[(&str, &[Part])] = &[
    ("sun", &[full("M7 12a5 5 0 1 0 10 0a5 5 0 1 0 -10 0Z", YELLOW), line("M19.90 12.00L21.90 12.00 M17.59 17.59L19.00 19.00 M12.00 19.90L12.00 21.90 M6.41 17.59L5.00 19.00 M4.10 12.00L2.10 12.00 M6.41 6.41L5.00 5.00 M12.00 4.10L12.00 2.10 M17.59 6.41L19.00 5.00", 1.9, YELLOW)]),
    ("sun-dim", &[full("M7 12a5 5 0 1 0 10 0a5 5 0 1 0 -10 0Z", YELLOW), line("M20.60 12.00L20.70 12.00 M18.08 18.08L18.15 18.15 M12.00 20.60L12.00 20.70 M5.92 18.08L5.85 18.15 M3.40 12.00L3.30 12.00 M5.92 5.92L5.85 5.85 M12.00 3.40L12.00 3.30 M18.08 5.92L18.15 5.85", 1.9, YELLOW)]),
    ("moon", &[full("M21 12.8a9 9 0 1 1-9.8-9.8 7 7 0 0 0 9.8 9.8Z", MOON)]),
    ("cloud", &[full("M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z", None)]),
    ("cloud-sun", &[full("M11.3 8.4a4.3 4.3 0 1 0 8.6 0a4.3 4.3 0 1 0 -8.6 0Z", YELLOW), line("M22.00 8.40L23.20 8.40 M20.13 12.93L20.97 13.77 M15.60 14.80L15.60 16.00 M11.07 12.93L10.23 13.77 M9.20 8.40L8.00 8.40 M11.07 3.87L10.23 3.03 M15.60 2.00L15.60 0.80 M20.13 3.87L20.97 3.03", 1.5, YELLOW), full(LOW, None)]),
    ("cloud-moon", &[full("M21.6 11.2a6.4 6.4 0 1 1-7-8.4 5 5 0 0 0 7 8.4Z", MOON), full(LOW, None)]),
    ("cloud-rain", &[full(HIGH, None), line("M8.4 16.6l-1.3 3.8 M12.3 16.6l-1.3 3.8 M16.2 16.6l-1.3 3.8", 1.5, RAIN)]),
    ("cloud-drizzle", &[full(HIGH, None), line("M8.2 16.8l-.4 1.2 M12.2 16.8l-.4 1.2 M16.2 16.8l-.4 1.2 M9.6 20.4l-.4 1.2 M13.6 20.4l-.4 1.2", 1.5, RAIN)]),
    ("cloud-snow", &[full(HIGH, None), line("M8 17.2h.01 M12 17.2h.01 M16 17.2h.01 M10 20.8h.01 M14 20.8h.01", 2.1, None)]),
    ("cloud-lightning", &[full(HIGH, None), full("M12.9 13l-4 5.2h2.7l-1.2 4.2 4.6-6h-2.9l1.7-3.4Z", YELLOW)]),
    ("cloud-fog", &[full(HIGH, None), line("M5.5 17.4h12.5 M8 20.8h7.5", 1.6, Some([170, 180, 196]))]),
    ("umbrella", &[full(UMBRELLA, None), line("M12 13v7a2 2 0 0 0 4 0 M12 2v2", 2.0, None)]),
    // The screen stays dark.
    ("laptop", &[line("M18 5a2 2 0 0 1 2 2v9H4V7a2 2 0 0 1 2-2z", 1.5, None), full("M1.5 17h21v.6a1.4 1.4 0 0 1-1.4 1.4H2.9a1.4 1.4 0 0 1-1.4-1.4z", None)]),
];
pub fn find(name: &str) -> Option<&'static [Part]> {
    ART.iter().find(|a| a.0 == name).map(|a| a.1)
}
