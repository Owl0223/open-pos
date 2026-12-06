//! Currency handling. Amounts are always integers in the currency's minor unit
//! (cents, paise, fils…); how many decimals that means depends on the currency.

/// ISO 4217 minor-unit digits for the currencies that don't use 2.
pub fn currency_digits(code: &str) -> u32 {
    match code {
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX"
        | "VND" | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

/// Formats minor units for places that can't use the browser's Intl formatter:
/// CSV exports, error messages and ASCII-only thermal printers.
#[derive(Clone)]
pub struct Money {
    pub code: String,
    pub digits: u32,
}

impl Money {
    pub fn new(code: &str) -> Self {
        let code = code.to_ascii_uppercase();
        Money {
            digits: currency_digits(&code),
            code,
        }
    }

    /// Plain decimal, e.g. "12.50" or "1250" for JPY.
    pub fn plain(&self, minor: i64) -> String {
        if self.digits == 0 {
            return minor.to_string();
        }
        let scale = 10i64.pow(self.digits);
        let sign = if minor < 0 { "-" } else { "" };
        let m = minor.abs();
        format!(
            "{sign}{}.{:0width$}",
            m / scale,
            m % scale,
            width = self.digits as usize
        )
    }

    /// With an ASCII-safe symbol: "$12.50", otherwise "INR 12.50".
    pub fn ascii(&self, minor: i64) -> String {
        match self.code.as_str() {
            "USD" | "CAD" | "AUD" | "NZD" | "SGD" | "HKD" | "MXN" => {
                let p = self.plain(minor);
                match p.strip_prefix('-') {
                    Some(rest) => format!("-${rest}"),
                    None => format!("${p}"),
                }
            }
            _ => format!("{} {}", self.code, self.plain(minor)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_by_currency() {
        assert_eq!(Money::new("USD").ascii(1250), "$12.50");
        assert_eq!(Money::new("usd").ascii(-5), "-$0.05");
        assert_eq!(Money::new("INR").ascii(9999), "INR 99.99");
        assert_eq!(Money::new("JPY").plain(450), "450");
        assert_eq!(Money::new("KWD").plain(1500), "1.500");
    }
}
