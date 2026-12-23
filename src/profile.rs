use crossterm::style::Color;
use std::{fs, io};

pub const PALETTE: [(&str, [u8; 3]); 9] = [
    ("Auto", [228, 238, 245]),
    ("Coral", [255, 105, 99]),
    ("Sky", [104, 196, 255]),
    ("Lime", [134, 235, 111]),
    ("Gold", [255, 207, 82]),
    ("Iris", [192, 137, 255]),
    ("Orange", [255, 148, 66]),
    ("Mint", [84, 237, 201]),
    ("Rose", [255, 133, 196]),
];

pub fn swatch(index: usize) -> Color {
    let [r, g, b] = PALETTE[index].1;
    Color::Rgb { r, g, b }
}

#[derive(Clone)]
pub struct Profile {
    pub name: String,
    pub color: usize,
}

impl Profile {
    pub fn parse(text: &str) -> Self {
        let mut fields = text.split_whitespace();
        let name: String = fields
            .next()
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .take(24)
            .collect();
        let color = fields
            .next()
            .and_then(|v| v.parse().ok())
            .filter(|&v| v < PALETTE.len())
            .unwrap_or(0);
        Self {
            name: if name.is_empty() {
                "Player".into()
            } else {
                name
            },
            color,
        }
    }

    pub fn load() -> Self {
        Self::parse(&fs::read_to_string("world/saves/.profile").unwrap_or_default())
    }

    pub fn save(&self) -> io::Result<()> {
        fs::create_dir_all(crate::world::SAVES)?;
        fs::write(
            "world/saves/.profile",
            format!("{} {}\n", self.name, self.color),
        )
    }
}

pub fn allocate(request: usize, used: impl Iterator<Item = usize>) -> usize {
    if request != 0 {
        return request;
    }
    let mut counts = [0usize; PALETTE.len()];
    for i in used {
        counts[i] += 1;
    }
    (1..counts.len()).min_by_key(|&i| counts[i]).unwrap()
}

#[test]
fn auto_reuses_free_colors_before_sharing() {
    assert_eq!(allocate(0, [1, 3, 4].into_iter()), 2);
    assert_eq!(allocate(0, (1..9).chain([1])), 2);
    assert_eq!(allocate(5, [5].into_iter()), 5);
}

// JOIN and CHAT use a single space-delimited name field.
pub fn wire_name(name: &str) -> String {
    name.replace('%', "%25").replace(' ', "%20")
}

pub fn display_name(name: &str) -> String {
    name.replace("%20", " ").replace("%25", "%")
}
