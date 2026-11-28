//! The 3x5 pixel font of Pulse's first panels, which the strip's lettering is in (Pulse's own
//! panels have since moved to 5x7): capitals, digits and a little punctuation.
use pk_lcd::lcd::{Bitmap, LIT};

/// 3x5 pixel font: five rows of bits per glyph, in hex. M, N and W are four wide.
fn glyph(c: u8) -> Option<&'static [u8; 5]> {
    Some(match c {
        b'A' => b"25755", b'B' => b"65656", b'C' => b"34443", b'D' => b"65556", b'E' => b"74647", b'F' => b"74644",
        b'G' => b"34553", b'H' => b"55755", b'I' => b"72227", b'J' => b"11152", b'K' => b"55655", b'L' => b"44447",
        b'M' => b"9FF99", b'N' => b"9DB99", b'O' => b"25552", b'P' => b"65644", b'Q' => b"25563", b'R' => b"65655",
        b'S' => b"34216", b'T' => b"72222", b'U' => b"55557", b'V' => b"55552", b'W' => b"99FF9", b'X' => b"55255",
        b'Y' => b"55222", b'Z' => b"71247", b'0' => b"75557", b'1' => b"26227", b'2' => b"61247", b'3' => b"61216",
        b'4' => b"55711", b'5' => b"74616", b'6' => b"34757", b'7' => b"71222", b'8' => b"75757", b'9' => b"75716",
        b'.' => b"00002", b'/' => b"11244", b':' => b"02020", b'-' => b"00700", b'%' => b"51245", b'*' => b"25200",
        // `~` stands for the rest of a name cut short.
        b'~' => b"00005", b'_' => b"00007", b'?' => b"61202", b'(' => b"24442", b')' => b"42224",
        _ => return None,
    })
}

fn wide(c: u8) -> bool {
    matches!(c, b'M' | b'N' | b'W')
}

/// Whether the pixel font draws every character of `s` (a space is a gap).
pub fn has_glyphs(s: &str) -> bool {
    s.bytes().all(|c| c == b' ' || glyph(c).is_some())
}

/// The width of `s` in the pixel font, without the gap after its last glyph.
pub fn text_w(s: &str) -> usize {
    s.bytes().map(|c| if wide(c) { 5 } else { 4 }).sum::<usize>().saturating_sub(1)
}

/// `s` in the pixel font.
pub fn text(s: &str) -> Bitmap {
    let w: usize = s.bytes().map(|c| if wide(c) { 5 } else { 4 }).sum();
    let mut b = Bitmap::new(w, 5);
    let mut x = 0i32;
    for c in s.bytes() {
        let gw = if wide(c) { 4 } else { 3 };
        if let Some(g) = glyph(c) {
            for (r, &hex) in g.iter().enumerate() {
                let bits = (hex as char).to_digit(16).unwrap_or(0);
                for col in 0..gw {
                    if bits >> (gw - 1 - col) & 1 != 0 {
                        b.ps(x + col, r as i32, LIT);
                    }
                }
            }
        }
        x += gw + 1;
    }
    b
}
