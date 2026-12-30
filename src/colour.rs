//! Colours: exact ones, named ones, and the arithmetic that keeps them readable.

use std::fmt;

use serde::{Deserialize, Serialize};

/// An exact colour, `0xRRGGBB`. Its text form is `#rrggbb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Hex(pub u32);

impl Hex {
    /// Reads `#rrggbb`, or the short form `#rgb`.
    pub fn parse(text: &str) -> Option<Hex> {
        let digits = text.strip_prefix('#')?;
        // `from_str_radix` alone would also accept a sign.
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(digits, 16).ok()?;
        match digits.len() {
            // Each digit stands for two of the same.
            3 => {
                let (red, green, blue) = (value >> 8, value >> 4 & 0xf, value & 0xf);
                Some(Hex((red << 16 | green << 8 | blue) * 0x11))
            }
            6 => Some(Hex(value)),
            _ => None,
        }
    }

    /// `amount` of `other` mixed into this colour, from 0 to 1.
    pub fn mix(self, other: Hex, amount: f32) -> Hex {
        let (from, to) = (self.channels(), other.channels());
        let mixed = [0, 1, 2].map(|i| (from[i] + (to[i] - from[i]) * amount).round() as u32);
        Hex(mixed[0] << 16 | mixed[1] << 8 | mixed[2])
    }

    /// The WCAG contrast ratio, from 1 to 21.
    pub fn contrast(self, other: Hex) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// This colour with `share` of `text`, raised in steps of 5% until it has 4.5:1 on `surface`.
    pub fn readable(self, share: f32, text: Hex, surface: Hex) -> Hex {
        (0..=20)
            .map(|step| self.mix(text, (share + step as f32 * 0.05).min(1.)))
            .find(|colour| colour.contrast(surface) >= 4.5)
            .unwrap_or(text)
    }

    /// How light the colour looks, from 0 to 1, as WCAG defines it.
    pub fn luminance(self) -> f32 {
        let [red, green, blue] = self.channels().map(|channel| {
            let channel = channel / 255.;
            if channel <= 0.04045 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }

    /// Red, green and blue, from 0 to 255.
    fn channels(self) -> [f32; 3] {
        [self.0 >> 16, self.0 >> 8, self.0].map(|channel| (channel & 0xff) as f32)
    }
}

impl fmt::Display for Hex {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "#{:06x}", self.0)
    }
}

impl TryFrom<String> for Hex {
    type Error = String;

    fn try_from(text: String) -> Result<Hex, String> {
        Hex::parse(&text).ok_or_else(|| format!("\"{text}\" is not a colour. Use a code such as #1e66f5."))
    }
}

impl From<Hex> for String {
    fn from(hex: Hex) -> String {
        hex.to_string()
    }
}

/// A colour chosen by name. Each variant of a theme decides its exact shade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedColour {
    Red,
    Orange,
    Yellow,
    Green,
    Teal,
    Blue,
    Purple,
    Pink,
    Gray,
}

impl NamedColour {
    pub const ALL: [NamedColour; 9] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Teal,
        Self::Blue,
        Self::Purple,
        Self::Pink,
        Self::Gray,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Teal => "teal",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Pink => "pink",
            Self::Gray => "gray",
        }
    }

    /// Reads a name, and `grey` for `gray`.
    pub fn parse(name: &str) -> Option<NamedColour> {
        let name = if name == "grey" { "gray" } else { name };
        Self::ALL.into_iter().find(|colour| colour.name() == name)
    }
}

/// A colour as written in a diagram's code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    Named(NamedColour),
    Hex(Hex),
}

impl Colour {
    /// Reads a name such as `blue`, or a code such as `#1e66f5`.
    pub fn parse(text: &str) -> Option<Colour> {
        NamedColour::parse(text).map(Self::Named).or_else(|| Hex::parse(text).map(Self::Hex))
    }
}

/// As it is written in the code.
impl fmt::Display for Colour {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Named(name) => f.write_str(name.name()),
            Self::Hex(hex) => hex.fmt(f),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Colour, Hex, NamedColour};
    use crate::theme::Theme;

    const BLACK: Hex = Hex(0x000000);
    const WHITE: Hex = Hex(0xffffff);

    #[test]
    fn reads_codes_and_names() {
        assert_eq!(Colour::parse("#1e66f5"), Some(Colour::Hex(Hex(0x1e66f5))));
        assert_eq!(Colour::parse("#abc"), Some(Colour::Hex(Hex(0xaabbcc))));
        assert_eq!(Colour::parse("blue"), Some(Colour::Named(NamedColour::Blue)));
        assert_eq!(Colour::parse("grey"), Some(Colour::Named(NamedColour::Gray)));
        for text in ["#abcd", "#", "#+12", "#12345é", "1e66f5", "bleu", ""] {
            assert_eq!(Colour::parse(text), None, "{text}");
        }
        for colour in NamedColour::ALL {
            assert_eq!(NamedColour::parse(colour.name()), Some(colour));
        }
    }

    #[test]
    fn writes_codes() {
        assert_eq!(Hex(0x00a1ff).to_string(), "#00a1ff");
        assert_eq!(Colour::Hex(Hex(0x00a1ff)).to_string(), "#00a1ff");
        assert_eq!(Colour::Named(NamedColour::Teal).to_string(), "teal");
        assert_eq!(serde_json::to_string(&Hex(0xaabbcc)).unwrap(), "\"#aabbcc\"");
        assert_eq!(serde_json::from_str::<Hex>("\"#abc\"").unwrap(), Hex(0xaabbcc));
    }

    #[test]
    fn measures_contrast_and_mixes() {
        assert!((BLACK.contrast(WHITE) - 21.).abs() < 0.01);
        assert_eq!(BLACK.contrast(WHITE), WHITE.contrast(BLACK));
        assert_eq!(BLACK.mix(WHITE, 0.5), Hex(0x808080));
        assert_eq!(Hex(0x1e66f5).mix(WHITE, 0.), Hex(0x1e66f5));
        assert_eq!(Hex(0x1e66f5).mix(WHITE, 1.), WHITE);
    }

    #[test]
    fn named_colours_are_readable_on_a_panel() {
        let theme = Theme::default();
        // The shares that `design/spec.md` gives for names in the code and in entities.
        for (palette, shares) in [(theme.light, [0.45, 0.52]), (theme.dark, [0.12, 0.25])] {
            let palette = palette.expect("the default theme has both variants");
            for (colour, share) in NamedColour::ALL.into_iter().flat_map(|colour| shares.map(|share| (colour, share))) {
                let contrast =
                    palette.named(colour).readable(share, palette.text, palette.panel).contrast(palette.panel);
                assert!(contrast >= 4.5, "{} with {share}: {contrast}", colour.name());
            }
        }
    }

    #[test]
    fn readable_raises_the_share_only_as_far_as_needed() {
        // Already readable, so only the share itself is mixed in.
        assert_eq!(Hex(0x000080).readable(0.1, BLACK, WHITE), Hex(0x000080).mix(BLACK, 0.1));
        let yellow = Hex(0xffff00);
        let raised = yellow.readable(0.1, BLACK, WHITE);
        assert!(raised.contrast(WHITE) >= 4.5 && raised != BLACK);
        // Text that is too faint itself is the best there is.
        assert_eq!(yellow.readable(0.1, Hex(0xcccccc), WHITE), Hex(0xcccccc));
    }
}
