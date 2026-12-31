//! Which town a place belongs to, without asking anybody. `places.bin` holds towns and villages from
//! GeoNames (CC BY 4.0) from south to north: latitude and longitude in hundredths, length of the name, name.
static TOWNS: &[u8] = include_bytes!("places.bin");

/// The nearest one within 60 km.
pub fn near(lat: f64, lon: f64, sk: bool) -> Option<&'static str> {
    let turn = lat.to_radians().cos();
    let (mut b, mut best, mut found) = (TOWNS, 0.29f64, None);
    while let [a0, a1, o0, o1, n, rest @ ..] = b {
        let (name, next) = rest.split_at_checked(*n as usize)?;
        b = next;
        let up = i16::from_le_bytes([*a0, *a1]) as f64 / 100.0 - lat;
        if up > 0.6 {
            break;
        }
        if up < -0.6 {
            continue;
        }
        let mut over = (i16::from_le_bytes([*o0, *o1]) as f64 / 100.0 - lon).abs();
        over = over.min(360.0 - over) * turn;
        let d = up * up + over * over;
        if d < best {
            (best, found) = (d, std::str::from_utf8(name).ok());
        }
    }
    // The list has the English names of the capitals.
    let ours = [("Prague", "Praha"), ("Vienna", "Viedeň"), ("Budapest", "Budapešť"), ("Warsaw", "Varšava"), ("London", "Londýn"), ("Paris", "Paríž"), ("Rome", "Rím"), ("Kyiv", "Kyjev")];
    found.map(|f| ours.iter().find(|o| sk && o.0 == f).map_or(f, |o| o.1))
}

#[cfg(test)]
mod tests {
    use super::near;

    #[test]
    fn towns() {
        assert_eq!(near(48.63, 21.72, true), Some("Trebišov"));
        assert_eq!(near(48.15, 17.11, true), Some("Bratislava"));
        assert_eq!((near(50.08, 14.43, true), near(50.08, 14.43, false)), (Some("Praha"), Some("Prague")));
        assert_eq!(near(0.0, -30.0, true), None);
    }
}
