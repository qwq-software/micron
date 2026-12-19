// Evaluate only arithmetic. Keep fractions until the integer document boundary.
#[cfg(test)]
pub fn parse(input: &str) -> Option<i32> {
    decimal(input).map(|n| n.round() as i32)
}
pub fn decimal(input: &str) -> Option<f64> {
    let input = input.trim().trim_end_matches(['°', '%']).trim();
    if input.len() > 256 {
        return None;
    }
    let mut parser = Parser(input);
    let n = parser.expression(0, 0)?;
    parser
        .0
        .trim()
        .is_empty()
        .then(|| n.clamp(-100000., 100000.))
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
            ("25%", 25),
        ] {
            assert_eq!(parse(s), Some(n))
        }
        for s in ["", "error", "8/0", "(3+2", "2+", "4 5", "1.2.3", "0/0"] {
            assert_eq!(parse(s), None)
        }
    }
}
