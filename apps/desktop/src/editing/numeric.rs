// Evaluate only arithmetic. Keep fractions until the integer document boundary.
pub fn decimal(input: &str, unit: &str) -> Option<f64> {
    let input = input.trim();
    if input.len() > 256 {
        return None;
    }
    // A suffix applies to the whole expression. Leave any second or
    // incompatible unit for the parser to reject as trailing input.
    let input = input.strip_suffix(unit).unwrap_or(input);
    let mut parser = Parser(input);
    let n = parser.expression(0, 0)?;
    parser
        .0
        .trim()
        .is_empty()
        .then(|| n.clamp(-100000., 100000.))
}
pub fn percent(input: &str) -> Option<i32> {
    decimal(input, "%").map(|value| value.round() as i32)
}

// Live fields must wait for six digits so typing a prefix does not repaint.
pub fn hex_color(input: &str, allow_short: bool) -> Option<u32> {
    let input = input.trim();
    let digits = input.strip_prefix('#').unwrap_or(input);
    if !matches!(digits.len(), 3 | 6) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        6 => Some(n),
        3 if allow_short => Some(((n & 0xf00) << 8 | (n & 0xf0) << 4 | (n & 15)) * 17),
        _ => None,
    }
}

struct Parser<'a>(&'a str);
impl Parser<'_> {
    fn expression(&mut self, min: u8, depth: u8) -> Option<f64> {
        if depth > 32 {
            return None;
        }
        self.0 = self.0.trim_start();
        let mut lhs = match self.0.as_bytes().first()? {
            b'(' => {
                self.0 = &self.0[1..];
                let value = self.expression(0, depth + 1)?;
                self.0 = self.0.trim_start().strip_prefix(')')?;
                value
            }
            b'+' | b'-' => {
                let negative = self.0.starts_with('-');
                self.0 = &self.0[1..];
                let value = self.expression(3, depth + 1)?;
                if negative { -value } else { value }
            }
            _ => {
                let n = self
                    .0
                    .bytes()
                    .take_while(|c| c.is_ascii_digit() || *c == b'.')
                    .count();
                let value = self.0[..n].parse::<f64>().ok()?;
                self.0 = &self.0[n..];
                value
            }
        };
        loop {
            self.0 = self.0.trim_start();
            let Some(&op) = self.0.as_bytes().first() else {
                break;
            };
            let prec = match op {
                b'+' | b'-' => 1,
                b'*' | b'/' => 2,
                _ => break,
            };
            if prec < min {
                break;
            }
            self.0 = &self.0[1..];
            let rhs = self.expression(prec + 1, depth + 1)?;
            lhs = match op {
                b'+' => lhs + rhs,
                b'-' => lhs - rhs,
                b'*' => lhs * rhs,
                _ => lhs / rhs,
            };
            if !lhs.is_finite() {
                return None;
            }
        }
        Some(lhs)
    }
}

pub fn axis(id: &str) -> Option<usize> {
    ["X", "Y", "Width", "Height"].iter().position(|s| *s == id)
}

pub use micron_document::thousandths;

impl crate::Editor {
    pub fn axis_origin(self, i: usize, a: usize) -> f64 {
        if a > 1 {
            return 0.;
        }
        self.layers.with(|ls| {
            ls.get(i)
                .and_then(|l| l.parent)
                .and_then(|p| ls.get(p))
                .map_or(0., |l| l.exact(a))
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inspector_arithmetic() {
        for (s, n) in [
            ("60+8", 68),
            ("83.5", 84),
            ("83.5 * 2", 167),
            ("-(2+3)*4", -20),
            ("10-2*3", 4),
            ("12 / 3 / 2", 2),
            ("25", 25),
        ] {
            assert_eq!(decimal(s, "").map(|v| v.round() as i32), Some(n))
        }
        for s in ["", "error", "8/0", "(3+2", "2+", "4 5", "1.2.3", "0/0"] {
            assert_eq!(decimal(s, ""), None)
        }
    }

    #[test]
    fn numeric_units_are_optional_but_must_match() {
        for (s, unit, expected) in [
            ("25%", "%", 25.),
            (" -45 ° ", "°", -45.),
            ("(40 + 9) / 2 px", "px", 24.5),
            ("123.625px", "px", 123.625),
            ("0.125", "px", 0.125),
        ] {
            assert_eq!(decimal(s, unit), Some(expected));
        }
        for (s, unit) in [
            ("%", "%"),
            ("12%%", "%"),
            ("90°%", "%"),
            ("50%", "px"),
            ("10px", "°"),
            ("2°", ""),
            ("10pxpx", "px"),
            ("2/0px", "px"),
        ] {
            assert_eq!(decimal(s, unit), None, "{s}");
        }
    }

    #[test]
    fn paint_fields_reject_duplicate_units_and_prefixes() {
        assert_eq!(percent("50 / 2 %"), Some(25));
        for input in ["31%%", "#31", "31°", "1/0%"] {
            assert_eq!(percent(input), None);
        }
        assert_eq!(hex_color(" #aBc ", true), Some(0xaabbcc));
        assert_eq!(hex_color(" #aBc123 ", false), Some(0xabc123));
        assert_eq!(hex_color("abc", false), None);
        for input in [
            "##ff0000", "#+FF000", "+00000", "##abc", "#1234567", "xyzzzz",
        ] {
            assert_eq!(hex_color(input, true), None);
        }
    }
}
