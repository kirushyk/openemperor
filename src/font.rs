//! Built-in 5x7 pixel font for ASCII 0x20..=0x7E. Each byte is a column, bit 0 on top;
//! bit 7 is the descender row.

pub const GLYPH_WIDTH: f32 = 5.0;
pub const ADVANCE: f32 = 6.0;
pub const CAP_HEIGHT: f32 = 7.0;

/// Width of `text` in font pixels, without trailing letter spacing.
pub fn text_width(text: &str) -> f32 {
    let n = text.chars().count() as f32;
    if n == 0.0 {
        0.0
    } else {
        n * ADVANCE - (ADVANCE - GLYPH_WIDTH)
    }
}

/// Text broken into rows at its spaces, none wider than `width` in letters `px` big.
pub fn wrapped(text: &str, width: f32, px: f32) -> Vec<String> {
    wrapped_while(text, |row| text_width(row) * px <= width)
}

/// Text broken into rows at its spaces, a row going on for as long as it `fits`.
pub fn wrapped_while(text: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match rows.last_mut() {
            Some(row) if fits(&format!("{row} {word}")) => {
                row.push(' ');
                row.push_str(word);
            }
            _ => rows.push(word.to_string()),
        }
    }
    rows
}
