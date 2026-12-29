//! Sums typed into the search field.

struct P<'a> {
    b: &'a [u8],
    i: usize,
    ops: u32,
    deep: u32,
}
impl P<'_> {
    fn eat(&mut self, set: &[u8]) -> Option<u8> {
        while self.b.get(self.i) == Some(&b' ') {
            self.i += 1;
        }
        let c = *self.b.get(self.i)?;
        set.contains(&c).then(|| {
            self.i += 1;
            c
        })
    }
    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        while let Some(o) = self.eat(b"+-") {
            self.ops += 1;
            let r = self.product()?;
            v = if o == b'+' { v + r } else { v - r };
        }
        Some(v)
    }
    fn product(&mut self) -> Option<f64> {
        let mut v = self.sign()?;
        while let Some(o) = self.eat(b"*/x:") {
            self.ops += 1;
            let r = self.sign()?;
            v = if o == b'*' || o == b'x' { v * r } else { v / r };
        }
        Some(v)
    }
    fn sign(&mut self) -> Option<f64> {
        self.deep += 1;
        if self.deep > 60 {
            return None;
        }
        let r = match self.eat(b"+-") {
            Some(b'-') => self.sign().map(|v| -v),
            Some(_) => self.sign(),
            None => self.power(),
        };
        self.deep -= 1;
        r
    }
    /// A function or a constant. The inner `None` is a word that means nothing here.
    fn word(&mut self) -> Option<Option<f64>> {
        self.eat(b"");
        let from = self.i;
        while self.b.get(self.i).is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        let w = self.b[from..self.i].to_ascii_lowercase();
        let f: fn(f64) -> f64 = match &w[..] {
            b"" => return None,
            b"pi" => return Some(Some(std::f64::consts::PI)),
            b"e" => return Some(Some(std::f64::consts::E)),
            b"sqrt" => f64::sqrt,
            b"abs" => f64::abs,
            b"sin" => f64::sin,
            b"cos" => f64::cos,
            b"tan" => f64::tan,
            b"ln" => f64::ln,
            b"log" => f64::log10,
            b"round" => f64::round,
            b"floor" => f64::floor,
            b"ceil" => f64::ceil,
            _ => return Some(None),
        };
        let mut value = || {
            self.eat(b"(")?;
            let v = self.sum()?;
            self.eat(b")")?;
            self.ops += 1;
            Some(f(v))
        };
        Some(value())
    }
    fn power(&mut self) -> Option<f64> {
        let mut v = if self.eat(b"(").is_some() {
            let v = self.sum()?;
            self.eat(b")")?;
            v
        } else if let Some(v) = self.word() {
            v?
        } else {
            self.eat(b"");
            let from = self.i;
            while self.b.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == b'.') {
                self.i += 1;
            }
            std::str::from_utf8(&self.b[from..self.i]).ok()?.parse().ok()?
        };
        while self.eat(b"%").is_some() {
            self.ops += 1;
            v /= 100.0;
        }
        if self.eat(b"^").is_some() {
            self.ops += 1;
            v = v.powf(self.sign()?);
        }
        Some(v)
    }
}

/// The result, if this is a sum at all; a lone number is not.
pub fn eval(s: &str) -> Option<String> {
    let comma = s.contains(',');
    let s = s.trim().trim_end_matches('=').replace(',', ".").replace(['×', '·'], "*").replace('÷', "/").replace('−', "-");
    // Dates and phone numbers are not sums, but nothing marks them, so the row is only an offer.
    let mut p = P { b: s.as_bytes(), i: 0, ops: 0, deep: 0 };
    let v = p.sum()?;
    p.eat(b"");
    if p.i != p.b.len() || p.ops == 0 || !v.is_finite() {
        return None;
    }
    let mut t = if v != 0.0 && (v.abs() >= 1e15 || v.abs() < 1e-6) { format!("{v:e}") } else { format!("{v:.10}") };
    if t.contains('.') && !t.contains('e') {
        t = t.trim_end_matches('0').trim_end_matches('.').into();
    }
    if t == "-0" {
        t = "0".into();
    }
    Some(if comma { t.replace('.', ",") } else { t })
}

#[cfg(test)]
mod tests {
    use super::eval;

    #[test]
    fn sums() {
        for (q, a) in [("2+2*3", "8"), ("(1+2)*3 =", "9"), ("0.1+0.2", "0.3"), ("1,5*2,1", "3,15"), ("-2^2", "-4"), ("2^-1", "0.5"), ("200*21%", "42"), ("10 : 4", "2.5"), ("3 x 4", "12"), ("1-1", "0"), ("sqrt(256)", "16"), ("2*PI", "6.2831853072"), ("round(ln(e^3)) + 1", "4")] {
            assert_eq!(eval(q).as_deref(), Some(a), "{q}");
        }
        for q in ["", "42", "word", "1/0", "2+", "(2+3", "c++", "-", "1.2.3+1", "pi", "word+1", "sqrt 4", "log("] {
            assert_eq!(eval(q), None, "{q}");
        }
        assert_eq!(eval(&"(".repeat(100_000)), None);
        assert_eq!(eval(&"-".repeat(100_000)), None);
    }
}
