//! The interface font: the one place that names it.

/// The family, as the files themselves say it.
pub const UI: &str = "Geist";

/// The font with its licence, as About names it.
pub const UI_CREDIT: &str = "Geist (OFL-1.1)";

/// How wide the letters from the space to ~ are at most, in thousandths of their size: the widest of the interface
/// font and those before it. A width is only ever raised. Kerning is not in it. A test in
/// `apps/voltage/src/foot.rs` holds whole sentences against the files.
const LETTERS: [u16; 95] = [
    256, 307, 421, 630, 656, 890, 746, 233, 370, 370, 485, 629, 254, 418, 260, 508, 683, 606, 642, 637, 643, 656, 615, 606, 644, 618, 306, 306, 629, 629, 629, 581,
    998, 709, 695, 724, 726, 615, 600, 780, 751, 290, 617, 700, 586, 902, 774, 800, 664, 800, 689, 668, 612, 712, 711, 991, 662, 666, 641, 375, 485, 375, 569, 560,
    268, 582, 627, 580, 627, 591, 429, 627, 601, 269, 308, 628, 297, 892, 601, 616, 627, 627, 409, 553, 427, 598, 584, 839, 628, 570, 567, 401, 284, 401, 628,
];

/// How wide a text is at most, in pixels.
pub fn width(text: &str, size: f32) -> f32 {
    text.chars().map(|ch| match ch as u32 { n @ 32..=126 => f32::from(LETTERS[n as usize - 32]), n if n < 0x2e80 => 900., _ => 1100. }).sum::<f32>() * size / 1000.
}
