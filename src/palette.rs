use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Swatch {
    pub rgb: [u8; 3],
    pub code: String,
}
impl Swatch {
    pub fn valid(&self) -> bool {
        self.code.chars().count() <= 32 && !self.code.chars().any(char::is_control)
    }
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Palette(pub [Swatch; 24]);
impl Default for Palette {
    fn default() -> Self {
        Self(PALETTE.map(|rgb| Swatch {
            rgb,
            code: String::new(),
        }))
    }
}
pub const PALETTE: [[u8; 3]; 24] = [
    [150, 52, 81],
    [222, 63, 53],
    [233, 168, 59],
    [40, 115, 92],
    [54, 100, 164],
    [117, 78, 137],
    [42, 37, 42],
    [255, 255, 255],
    [247, 203, 207],
    [235, 114, 155],
    [184, 35, 108],
    [106, 17, 42],
    [251, 239, 202],
    [242, 133, 39],
    [163, 89, 44],
    [93, 59, 50],
    [161, 207, 93],
    [46, 154, 102],
    [58, 182, 182],
    [21, 73, 75],
    [163, 211, 245],
    [61, 145, 223],
    [28, 44, 105],
    [182, 151, 210],
];
