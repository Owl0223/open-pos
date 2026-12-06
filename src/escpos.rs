//! ESC/POS: the command language spoken by almost every thermal receipt
//! printer (Epson, Star in ESC/POS mode, Xprinter, Rongta, …). Cash drawers
//! plug into the printer's RJ11 "DK" port and open on a pulse command.

use serde_json::Value;

use crate::{api::settings::Settings, money::Money};

const ESC: u8 = 0x1B;
const GS: u8 = 0x1D;

pub struct Receipt {
    buf: Vec<u8>,
    width: usize,
}

impl Receipt {
    /// `width` is characters per line in font A: 48 for 80 mm paper, 32 for 58 mm.
    pub fn new(width: usize) -> Self {
        Receipt {
            buf: vec![ESC, b'@'],
            width: width.clamp(24, 64),
        }
    }

    /// Pulse drawer pin 2 for 50 ms (ESC p 0 25 250).
    pub fn kick_drawer(&mut self) -> &mut Self {
        self.buf.extend([ESC, b'p', 0, 25, 250]);
        self
    }

    fn align(&mut self, center: bool) {
        self.buf.extend([ESC, b'a', center as u8]);
    }
    fn bold(&mut self, on: bool) {
        self.buf.extend([ESC, b'E', on as u8]);
    }
    /// Double height only, so the line keeps its full column count.
    fn tall(&mut self, on: bool) {
        self.buf.extend([GS, b'!', if on { 0x01 } else { 0x00 }]);
    }
    fn line(&mut self, s: &str) {
        self.buf.extend(ascii(s).bytes());
        self.buf.push(b'\n');
    }

    pub fn center(&mut self, s: &str) -> &mut Self {
        self.align(true);
        for l in wrap(&ascii(s), self.width) {
            self.line(&l);
        }
        self.align(false);
        self
    }

    pub fn text(&mut self, s: &str) -> &mut Self {
        for l in wrap(&ascii(s), self.width) {
            self.line(&l);
        }
        self
    }

    /// Label on the left, value flush right.
    pub fn lr(&mut self, left: &str, right: &str) -> &mut Self {
        let (l, r) = (ascii(left), ascii(right));
        if l.len() + r.len() < self.width {
            let pad = self.width - l.len() - r.len();
            self.line(&format!("{l}{}{r}", " ".repeat(pad)));
        } else {
            for chunk in wrap(&l, self.width) {
                self.line(&chunk);
            }
            self.line(&format!("{r:>w$}", w = self.width));
        }
        self
    }

    pub fn sep(&mut self) -> &mut Self {
        self.line(&"-".repeat(self.width));
        self
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.buf.extend([ESC, b'd', 4]); // feed 4 lines
        self.buf.extend([GS, b'V', 66, 0]); // feed to cutter + partial cut
        self.buf
    }
}

/// Thermal printers default to a code page without most Unicode. Fold the
/// common accented Latin letters to ASCII and replace anything else.
pub fn ascii(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            ' '..='~' => c,
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'A',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'È' | 'É' | 'Ê' | 'Ë' => 'E',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => 'O',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'Ù' | 'Ú' | 'Û' | 'Ü' => 'U',
            'ç' => 'c',
            'Ç' => 'C',
            'ñ' => 'n',
            'Ñ' => 'N',
            'ß' => 's',
            '–' | '—' | '−' => '-',
            '‘' | '’' => '\'',
            '“' | '”' => '"',
            '×' => 'x',
            '•' | '·' => '*',
            _ => '?',
        })
        .collect()
}

fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    for word in s.split(' ') {
        if !cur.is_empty() && cur.len() + 1 + word.len() > width {
            out.push(std::mem::take(&mut cur));
        }
        let mut w = word;
        while w.len() > width {
            let (a, b) = w.split_at(width);
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            out.push(a.to_string());
            w = b;
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    if !cur.is_empty() || out.is_empty() {
        out.push(cur);
    }
    out
}

fn qty(q: f64) -> String {
    let s = format!("{q:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Build a customer receipt from the JSON returned by `sale_detail`.
pub fn sale_receipt(d: &Value, st: &Settings, width: usize, kick: bool) -> Vec<u8> {
    let m = Money::new(&st["currency"]);
    let s = &d["sale"];
    let i = |v: &Value| v.as_i64().unwrap_or(0);
    let mut r = Receipt::new(width);
    if kick {
        r.kick_drawer();
    }

    r.bold(true);
    r.tall(true);
    r.center(&st["store_name"]);
    r.tall(false);
    r.bold(false);
    for k in ["store_address", "store_phone"] {
        if !st[k].is_empty() {
            r.center(&st[k]);
        }
    }
    if !st["tax_id"].is_empty() {
        r.center(&format!("Tax ID {}", st["tax_id"]));
    }
    r.sep();
    r.lr("Receipt", s["receipt_no"].as_str().unwrap_or(""));
    r.lr("Date", s["created_local"].as_str().unwrap_or(""));
    r.lr("Cashier", s["cashier"].as_str().unwrap_or(""));
    r.sep();

    for it in d["items"].as_array().into_iter().flatten() {
        let q = it["qty"].as_f64().unwrap_or(0.0);
        let unit = i(&it["unit_price"]);
        r.text(it["name"].as_str().unwrap_or(""));
        r.lr(
            &format!("  {} x {}", qty(q), m.plain(unit)),
            &m.plain((unit as f64 * q).round() as i64),
        );
        let refunded = it["refunded_qty"].as_f64().unwrap_or(0.0);
        if refunded > 0.0 {
            r.text(&format!("  (refunded {})", qty(refunded)));
        }
    }
    r.sep();
    r.lr("Subtotal", &m.plain(i(&s["subtotal"])));
    if i(&s["discount"]) != 0 {
        r.lr("Discount", &format!("-{}", m.plain(i(&s["discount"]))));
    }
    let tax_label = if st["tax_inclusive"] == "1" {
        "Tax (incl.)"
    } else {
        "Tax"
    };
    r.lr(tax_label, &m.plain(i(&s["tax"])));
    r.bold(true);
    r.tall(true);
    r.lr("TOTAL", &m.ascii(i(&s["total"])));
    r.tall(false);
    r.bold(false);
    r.sep();
    for p in d["payments"].as_array().into_iter().flatten() {
        r.lr(
            &cap(p["method"].as_str().unwrap_or("")),
            &m.plain(i(&p["amount"])),
        );
    }
    if i(&s["change_due"]) != 0 {
        r.lr("Tendered", &m.plain(i(&s["tendered"])));
        r.lr("Change", &m.plain(i(&s["change_due"])));
    }
    if i(&s["refunded"]) != 0 {
        r.sep();
        r.lr("Refunded", &format!("-{}", m.plain(i(&s["refunded"]))));
    }
    if let Some(note) = s["note"].as_str() {
        r.sep();
        r.text(note);
    }
    r.sep();
    if !st["receipt_footer"].is_empty() {
        r.center(&st["receipt_footer"]);
    }
    r.finish()
}

pub fn test_page(width: usize, device: &str) -> Vec<u8> {
    let mut r = Receipt::new(width);
    r.bold(true);
    r.center("RunicDevs Open POS");
    r.center("Test print");
    r.bold(false);
    r.center(device);
    r.sep();
    r.lr("Left", "Right");
    r.text(&"0123456789".repeat(7)[..width]);
    r.text("If this page is cut cleanly and the line above fills the paper width, the printer is set up.");
    r.finish()
}

pub fn drawer_only() -> Vec<u8> {
    let mut r = Receipt::new(48);
    r.kick_drawer();
    r.buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_to_ascii_and_wraps() {
        assert_eq!(ascii("Café — Crème"), "Cafe - Creme");
        assert_eq!(wrap("aaa bbb ccc", 7), vec!["aaa bbb", "ccc"]);
        assert_eq!(wrap("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
    }

    #[test]
    fn lr_pads_to_width() {
        let mut r = Receipt::new(24);
        r.lr("Tea", "3.00");
        let out = String::from_utf8_lossy(&r.buf[2..]).to_string();
        assert_eq!(out, format!("Tea{}3.00\n", " ".repeat(17)));
    }

    #[test]
    fn drawer_pulse_bytes() {
        assert_eq!(drawer_only(), vec![0x1B, b'@', 0x1B, b'p', 0, 25, 250]);
    }
}
