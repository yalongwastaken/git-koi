//! Koi coats colored by language pigments on a chosen body, sampled in body
//! coordinates.
//!
//! Each language's GitHub color becomes the koi pigment nearest in hue: red (beni),
//! orange (orenji), yellow (ki), or blue (ai). Grays and languages without a color
//! become black (sumi). Languages on the same pigment add their shares, and equal
//! shares rank red, black, yellow, orange, then blue. Organic patches seeded by the
//! account give each pigment body area in proportion to its share, anywhere from nose
//! to tail. Blue patches carry a scale net only on the white body. Yellow and orange
//! patches carry one when their pigment ranks first. The second pigment adds spots,
//! and the third tints the fin roots. Young koi show their pigments pale until
//! [`crate::koi::FULL_COLOR_CONTRIBUTIONS`]. Red, orange, yellow, and blue come in
//! first, and black last.
//!
//! The caller chooses one of six [`KoiBody`] values. Each body redraws the pigments in
//! its own palette, and a pigment that would match the ground swaps so it stays
//! visible: black becomes white on black, blue becomes white on Asagi, yellow becomes
//! platinum on gold and gold on platinum, and tea draws every pigment in earthy tones.
//! Black and Asagi also brighten yellow, and black turns blue sky blue. Gold and
//! platinum catch a metallic sheen on the bare body, never on the color patches. A koi
//! without counted languages shows its plain body.
//!
//! The streak marks from [`crate::markings`] show here. The current streak's color
//! covers a dithered share as large as the streak's strength: gold on white, black,
//! tea, and platinum, and red on Asagi and gold. The longest streak changes only the
//! language colors, from dull through normal to extra bright and vivid, with black
//! never lightening, and then gin-rin glints build.
//!
//! The renderer asks for one `Print` at a time at a `SurfacePoint`, in coordinates
//! that name no part of the koi. Where each print shows, such as the streak color on
//! the fin rims or the patches on the head and body, is the renderer's choice.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::slice;
use std::str::FromStr;

use crate::history::LanguageColor;
use crate::koi::{FULL_COLOR_CONTRIBUTIONS, KoiDevelopment, calculate_growth_fraction};
use crate::markings::{StreakMarks, calculate_streak_marks};

const WHITE_RAMP: [[u8; 4]; 4] = [
    [90, 105, 136, 255],
    [139, 155, 180, 255],
    [192, 203, 220, 255],
    [255, 255, 255, 255],
];
const RED_RAMP: [[u8; 4]; 4] = [
    [162, 38, 51, 255],
    [228, 59, 68, 255],
    [240, 96, 79, 255],
    [246, 117, 122, 255],
];
const BLACK_RAMP: [[u8; 4]; 3] = [[24, 20, 37, 255], [38, 43, 68, 255], [58, 68, 102, 255]];
const YELLOW_RAMP: [[u8; 4]; 3] = [
    [215, 118, 67, 255],
    [254, 174, 52, 255],
    [254, 231, 97, 255],
];
const ORANGE_RAMP: [[u8; 4]; 3] = [[190, 74, 47, 255], [247, 118, 34, 255], [254, 174, 52, 255]];
const BLUE_RAMP: [[u8; 4]; 3] = [[58, 68, 102, 255], [18, 78, 137, 255], [0, 153, 219, 255]];
const BLUE_NET_RAMP: [[u8; 4]; 1] = [[38, 43, 68, 255]];
const PALE_RED_RAMP: [[u8; 4]; 3] = [
    [194, 133, 105, 255],
    [232, 183, 150, 255],
    [234, 212, 170, 255],
];
const PALE_BLACK_RAMP: [[u8; 4]; 3] = [
    [90, 105, 136, 255],
    [139, 155, 180, 255],
    [192, 203, 220, 255],
];
const PALE_YELLOW_RAMP: [[u8; 4]; 3] = [
    [232, 183, 150, 255],
    [234, 212, 170, 255],
    [255, 255, 255, 255],
];
const PALE_BLUE_RAMP: [[u8; 4]; 3] = [
    [139, 155, 180, 255],
    [192, 203, 220, 255],
    [255, 255, 255, 255],
];
const PALE_NET_RAMP: [[u8; 4]; 1] = [[139, 155, 180, 255]];
const STREAK_GOLD_RAMP: [[u8; 4]; 3] = [
    [247, 118, 34, 255],
    [254, 174, 52, 255],
    [254, 231, 97, 255],
];
const GLINT_RAMP: [[u8; 4]; 1] = [[255, 255, 255, 255]];
const ASAGI_RAMP: [[u8; 4]; 4] = [
    [38, 43, 68, 255],
    [58, 68, 102, 255],
    [90, 105, 136, 255],
    [139, 155, 180, 255],
];
const ASAGI_NET_RAMP: [[u8; 4]; 1] = [[58, 68, 102, 255]];
const TEA_RAMP: [[u8; 4]; 4] = [
    [62, 39, 49, 255],
    [115, 62, 57, 255],
    [184, 111, 80, 255],
    [228, 166, 114, 255],
];
const GOLD_RAMP: [[u8; 4]; 5] = [
    [115, 62, 57, 255],
    [215, 118, 67, 255],
    [254, 174, 52, 255],
    [254, 231, 97, 255],
    [255, 255, 255, 255],
];
const PLATINUM_RAMP: [[u8; 4]; 5] = [
    [90, 105, 136, 255],
    [139, 155, 180, 255],
    [192, 203, 220, 255],
    [244, 247, 251, 255],
    [255, 255, 255, 255],
];
const BRIGHT_YELLOW_RAMP: [[u8; 4]; 4] = [
    [215, 118, 67, 255],
    [254, 174, 52, 255],
    [254, 231, 97, 255],
    [255, 243, 176, 255],
];
const SKY_RAMP: [[u8; 4]; 3] = [[18, 78, 137, 255], [0, 153, 219, 255], [44, 232, 245, 255]];
const RUST_RAMP: [[u8; 4]; 3] = [[115, 62, 57, 255], [190, 74, 47, 255], [215, 118, 67, 255]];
const UMBER_RAMP: [[u8; 4]; 3] = [[24, 20, 37, 255], [62, 39, 49, 255], [115, 62, 57, 255]];
const SAND_RAMP: [[u8; 4]; 3] = [
    [184, 111, 80, 255],
    [228, 166, 114, 255],
    [234, 212, 170, 255],
];
const CLAY_RAMP: [[u8; 4]; 3] = [
    [190, 74, 47, 255],
    [215, 118, 67, 255],
    [228, 166, 114, 255],
];
const SLATE_RAMP: [[u8; 4]; 3] = [[38, 43, 68, 255], [58, 68, 102, 255], [90, 105, 136, 255]];
const BRONZE_RAMP: [[u8; 4]; 4] = [
    [62, 39, 49, 255],
    [115, 62, 57, 255],
    [160, 106, 58, 255],
    [201, 154, 90, 255],
];
const METAL_RED_RAMP: [[u8; 4]; 4] = [
    [162, 38, 51, 255],
    [247, 118, 34, 255],
    [254, 174, 52, 255],
    [255, 255, 255, 255],
];
const METAL_ORANGE_RAMP: [[u8; 4]; 4] = [
    [190, 74, 47, 255],
    [247, 118, 34, 255],
    [254, 174, 52, 255],
    [255, 255, 255, 255],
];
const COPPER_RAMP: [[u8; 4]; 4] = [
    [115, 62, 57, 255],
    [184, 111, 80, 255],
    [228, 166, 114, 255],
    [255, 255, 255, 255],
];
const METAL_BLUE_RAMP: [[u8; 4]; 4] = [
    [18, 78, 137, 255],
    [0, 153, 219, 255],
    [139, 155, 180, 255],
    [255, 255, 255, 255],
];
const STEEL_RAMP: [[u8; 4]; 4] = [
    [38, 43, 68, 255],
    [58, 68, 102, 255],
    [90, 105, 136, 255],
    [192, 203, 220, 255],
];

/// Patch scores must beat the white ground's score to place a pigment.
const WHITE_PATCH_SCORE: f64 = 0.5;
/// Share of the body that pigments cover together, divided by their shares.
const PATCH_COVERAGE: f64 = 0.58;
// Spots vote with a hard step, so they carry little weight against the smooth patch
// scores.
const SPOT_VOTE_WEIGHT: f64 = 0.04;
const DULL_SATURATION: f64 = 0.3;
const VIVID_SATURATION_GAIN: f64 = 0.3;
const DULL_DARKENING: f64 = 0.15;
const VIVID_BRIGHTENING: f64 = 0.12;

/// Every color one body shows, as a value: the six bodies are six of these. The pale
/// colors of pigments that have not developed yet and the glint stay with the
/// pigments, because they never change with the body.
#[derive(Debug)]
pub(crate) struct BodyColors {
    /// The body's own color.
    ground: &'static [[u8; 4]],
    /// The scale net over the bare ground, on a body that has one.
    ground_net: Option<&'static [[u8; 4]]>,
    /// Which shade of the ground is its light shade.
    ground_light_shade: usize,
    /// How much of a highlight the bare ground catches: one for a metallic ground,
    /// zero otherwise.
    ground_sheen: f64,
    /// The plain color around the body.
    trim: &'static [[u8; 4]],
    /// The current streak's color, chosen to stand out against the trim.
    streak: &'static [[u8; 4]],
    /// How each language pigment shows on this body.
    pigments: BodyPigments,
    /// The darkest color.
    pub(crate) ink: [u8; 4],
    /// Pale shades, from gray-blue to white.
    pub(crate) pale: &'static [[u8; 4]],
    /// A food pellet's lit pixel and its shaded pixel.
    pub(crate) pellet: [[u8; 4]; 2],
    /// The blues a koi takes on under water.
    pub(crate) water: WaterColors,
}

/// How each language pigment shows on one body.
#[derive(Debug)]
struct BodyPigments {
    beni: PigmentColors,
    sumi: PigmentColors,
    ki: PigmentColors,
    orenji: PigmentColors,
    ai: PigmentColors,
}

impl BodyPigments {
    fn select(&self, pigment: Pigment) -> &PigmentColors {
        match pigment {
            Pigment::Beni => &self.beni,
            Pigment::Sumi => &self.sumi,
            Pigment::Ki => &self.ki,
            Pigment::Orenji => &self.orenji,
            Pigment::Ai => &self.ai,
        }
    }
}

/// How one language pigment shows on one body.
#[derive(Debug)]
struct PigmentColors {
    ramp: &'static [[u8; 4]],
    /// The dark scale net over this color's patches, where it has one.
    net: Option<&'static [[u8; 4]]>,
}

impl PigmentColors {
    /// A color without a net, unlike the trim.
    const fn new(ramp: &'static [[u8; 4]]) -> Self {
        Self { ramp, net: None }
    }
}

/// The blues a koi takes on under water.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WaterColors {
    /// What the koi's darkest shades turn toward.
    pub(crate) deep: [u8; 4],
    /// What the koi's middle shades turn toward.
    pub(crate) middle: [u8; 4],
    /// What the koi's lightest shades turn toward.
    pub(crate) shallow: [u8; 4],
    /// What the outline and whiskers turn toward.
    pub(crate) outline: [u8; 4],
}

const INK: [u8; 4] = [24, 20, 37, 255];
const PELLET_COLORS: [[u8; 4]; 2] = [[228, 166, 114, 255], [184, 111, 80, 255]];
const WATER_COLORS: WaterColors = WaterColors {
    deep: [18, 78, 137, 255],
    middle: [0, 153, 219, 255],
    shallow: [190, 225, 245, 255],
    outline: [24, 48, 92, 255],
};

const WHITE_COLORS: BodyColors = BodyColors {
    ground: &WHITE_RAMP,
    ground_net: None,
    ground_light_shade: 2,
    ground_sheen: 0.0,
    trim: &WHITE_RAMP,
    streak: &STREAK_GOLD_RAMP,
    pigments: BodyPigments {
        beni: PigmentColors::new(&RED_RAMP),
        sumi: PigmentColors::new(&BLACK_RAMP),
        ki: PigmentColors::new(&YELLOW_RAMP),
        orenji: PigmentColors::new(&ORANGE_RAMP),
        // Only the standard blue carries its dark net.
        ai: PigmentColors {
            net: Some(&BLUE_NET_RAMP),
            ..PigmentColors::new(&BLUE_RAMP)
        },
    },
    ink: INK,
    pale: &WHITE_RAMP,
    pellet: PELLET_COLORS,
    water: WATER_COLORS,
};

/// Black turns black patches white, brightens yellow, and turns blue sky blue.
const BLACK_COLORS: BodyColors = BodyColors {
    ground: &BLACK_RAMP,
    ground_net: None,
    ground_light_shade: 2,
    ground_sheen: 0.0,
    trim: &WHITE_RAMP,
    streak: &STREAK_GOLD_RAMP,
    pigments: BodyPigments {
        beni: PigmentColors::new(&RED_RAMP),
        sumi: PigmentColors::new(&WHITE_RAMP),
        ki: PigmentColors::new(&BRIGHT_YELLOW_RAMP),
        orenji: PigmentColors::new(&ORANGE_RAMP),
        ai: PigmentColors::new(&SKY_RAMP),
    },
    ink: INK,
    pale: &WHITE_RAMP,
    pellet: PELLET_COLORS,
    water: WATER_COLORS,
};

/// Asagi turns blue patches white and brightens yellow.
const ASAGI_COLORS: BodyColors = BodyColors {
    ground: &ASAGI_RAMP,
    ground_net: Some(&ASAGI_NET_RAMP),
    ground_light_shade: 2,
    ground_sheen: 0.0,
    trim: &ORANGE_RAMP,
    streak: &RED_RAMP,
    pigments: BodyPigments {
        beni: PigmentColors::new(&RED_RAMP),
        sumi: PigmentColors::new(&BLACK_RAMP),
        ki: PigmentColors::new(&BRIGHT_YELLOW_RAMP),
        orenji: PigmentColors::new(&ORANGE_RAMP),
        ai: PigmentColors::new(&WHITE_RAMP),
    },
    ink: INK,
    pale: &WHITE_RAMP,
    pellet: PELLET_COLORS,
    water: WATER_COLORS,
};

/// Tea redraws every pigment in earthy colors.
const TEA_COLORS: BodyColors = BodyColors {
    ground: &TEA_RAMP,
    ground_net: None,
    ground_light_shade: 2,
    ground_sheen: 0.0,
    trim: &TEA_RAMP,
    streak: &STREAK_GOLD_RAMP,
    pigments: BodyPigments {
        beni: PigmentColors::new(&RUST_RAMP),
        sumi: PigmentColors::new(&UMBER_RAMP),
        ki: PigmentColors::new(&SAND_RAMP),
        orenji: PigmentColors::new(&CLAY_RAMP),
        ai: PigmentColors::new(&SLATE_RAMP),
    },
    ink: INK,
    pale: &WHITE_RAMP,
    pellet: PELLET_COLORS,
    water: WATER_COLORS,
};

/// Gold turns yellow patches platinum, so they stay visible on it.
const GOLD_COLORS: BodyColors = BodyColors {
    ground: &GOLD_RAMP,
    ground_net: None,
    ground_light_shade: 3,
    ground_sheen: 1.0,
    trim: &GOLD_RAMP,
    streak: &RED_RAMP,
    pigments: BodyPigments {
        beni: PigmentColors::new(&METAL_RED_RAMP),
        sumi: PigmentColors::new(&BRONZE_RAMP),
        ki: PigmentColors::new(&PLATINUM_RAMP),
        orenji: PigmentColors::new(&COPPER_RAMP),
        ai: PigmentColors::new(&METAL_BLUE_RAMP),
    },
    ink: INK,
    pale: &WHITE_RAMP,
    pellet: PELLET_COLORS,
    water: WATER_COLORS,
};

/// Platinum turns yellow patches gold, so they stay visible on it.
const PLATINUM_COLORS: BodyColors = BodyColors {
    ground: &PLATINUM_RAMP,
    ground_net: None,
    ground_light_shade: 3,
    ground_sheen: 1.0,
    trim: &PLATINUM_RAMP,
    streak: &STREAK_GOLD_RAMP,
    pigments: BodyPigments {
        beni: PigmentColors::new(&METAL_ORANGE_RAMP),
        sumi: PigmentColors::new(&STEEL_RAMP),
        ki: PigmentColors::new(&GOLD_RAMP),
        orenji: PigmentColors::new(&COPPER_RAMP),
        ai: PigmentColors::new(&METAL_BLUE_RAMP),
    },
    ink: INK,
    pale: &WHITE_RAMP,
    pellet: PELLET_COLORS,
    water: WATER_COLORS,
};

/// The koi's ground color, chosen by the profile owner. Each body redraws the language
/// pigments in its own palette, and a pigment that would match the ground swaps to one
/// that stays visible.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum KoiBody {
    /// Shiro: white.
    #[default]
    White,
    /// Karasu: black.
    Black,
    /// Blue-gray with a scale net and orange fins.
    Asagi,
    /// Cha: tea, with earthy colors.
    Tea,
    /// Ogon: metallic gold.
    Gold,
    /// Metallic platinum.
    Platinum,
}

impl KoiBody {
    /// Every body, in the order declared.
    pub const ALL: [Self; 6] = [
        Self::White,
        Self::Black,
        Self::Asagi,
        Self::Tea,
        Self::Gold,
        Self::Platinum,
    ];

    /// Every color this body shows.
    pub(crate) fn select_colors(self) -> &'static BodyColors {
        match self {
            Self::White => &WHITE_COLORS,
            Self::Black => &BLACK_COLORS,
            Self::Asagi => &ASAGI_COLORS,
            Self::Tea => &TEA_COLORS,
            Self::Gold => &GOLD_COLORS,
            Self::Platinum => &PLATINUM_COLORS,
        }
    }
}

/// Written as its name in lowercase, such as `asagi`.
impl fmt::Display for KoiBody {
    fn fmt(&self, output_formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let body_name = match self {
            Self::White => "white",
            Self::Black => "black",
            Self::Asagi => "asagi",
            Self::Tea => "tea",
            Self::Gold => "gold",
            Self::Platinum => "platinum",
        };
        output_formatter.write_str(body_name)
    }
}

/// Read as the name it is written as, such as `asagi`.
impl FromStr for KoiBody {
    type Err = KoiBodyError;

    fn from_str(body_name: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|koi_body| koi_body.to_string() == body_name)
            .ok_or_else(|| KoiBodyError::Unknown(body_name.to_owned()))
    }
}

/// Why a body name was refused.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum KoiBodyError {
    /// The text names no body; carries the text.
    Unknown(String),
}

impl fmt::Display for KoiBodyError {
    fn fmt(&self, output_formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(body_name) => {
                let body_names: Vec<String> =
                    KoiBody::ALL.iter().map(ToString::to_string).collect();
                write!(
                    output_formatter,
                    "koi body {body_name:?} is not one of {}",
                    body_names.join(", ")
                )
            }
        }
    }
}

impl Error for KoiBodyError {}

/// Koi pigments; each language color becomes the one nearest in hue.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Pigment {
    /// Red.
    Beni,
    /// Black.
    Sumi,
    /// Yellow.
    Ki,
    /// Orange.
    Orenji,
    /// Blue.
    Ai,
}

/// A koi's language pigments laid out on one body shape.
#[derive(Debug)]
pub(crate) struct KoiCoat {
    identity_seed: u64,
    body_colors: &'static BodyColors,
    /// Largest share first; equal shares keep pigment order.
    pigment_shares: Vec<(Pigment, f64)>,
    patch_biases: Vec<f64>,
    spot_threshold: f64,
    color_fraction: f64,
    streak_marks: StreakMarks,
}

/// What the coat paints, named for what it is, never for the part that shows it.
#[derive(Clone, Copy)]
pub(crate) enum Print {
    /// The body's own color, with the Asagi's scale net. Covers every point.
    Ground,
    /// One light shade of the body's own color. Covers every point.
    GroundLight,
    /// The darkest color, in one shade. Covers every point.
    Ink,
    /// Pale shades, from gray-blue to white. Covers every point.
    Pale,
    /// The language patches and the second language's spots, where the ground does not
    /// show through.
    Patches,
    /// Gin-rin: the scattered scales that glint as glimmer builds.
    Glints,
    /// The plain color around the body: white on white and black, orange on Asagi, and
    /// the ground on the rest. Covers every point.
    Trim,
    /// The current streak's color, on a dithered share as large as its strength.
    Streak,
    /// The third language's color, when there is one.
    Accent,
}

/// Where a pixel lands on a part's surface, in coordinates that name no part.
pub(crate) struct SurfacePoint {
    /// From zero at the front of the surface to one at its end.
    pub(crate) along_fraction: f64,
    /// From minus one to one across the surface.
    pub(crate) lateral_fraction: f64,
    /// The surface's length, which sizes its scales.
    pub(crate) length_pixels: f64,
    /// Half the surface's width at this point, which sizes its scales.
    pub(crate) half_width_pixels: f64,
    /// The pixel's ordered-dither threshold, from zero through one.
    pub(crate) dither_threshold: f64,
}

/// How to color one pixel with a print.
pub(crate) struct CoatPaint {
    pub(crate) shade_ramp: &'static [[u8; 4]],
    /// Added to the lighting before a shade is chosen.
    pub(crate) brightness_shift: f64,
    /// Scales a shaded color's distance from its own gray; one leaves it unchanged.
    pub(crate) saturation: f64,
    /// How much of a highlight the paint catches: one for a metallic ground, zero
    /// otherwise.
    pub(crate) sheen: f64,
}

impl CoatPaint {
    fn plain(shade_ramp: &'static [[u8; 4]]) -> Self {
        Self {
            shade_ramp,
            brightness_shift: 0.0,
            saturation: 1.0,
            sheen: 0.0,
        }
    }
}

struct BodySample {
    along_fraction: f64,
    lateral_fraction: f64,
    area_weight: f64,
}

impl KoiCoat {
    /// `calculate_half_width` gives the body's half width at an along fraction, so
    /// pigment areas are measured on the fish being drawn. A language without a
    /// recorded color counts as black.
    pub(crate) fn new(
        koi_development: &KoiDevelopment,
        koi_body: KoiBody,
        calculate_half_width: impl Fn(f64) -> f64,
    ) -> Self {
        let identity_seed = koi_development.identity_seed;
        let pigment_shares = calculate_pigment_shares(koi_development);
        let body_samples = sample_body(calculate_half_width);
        Self {
            identity_seed,
            body_colors: koi_body.select_colors(),
            patch_biases: fit_patch_biases(&pigment_shares, identity_seed, &body_samples),
            spot_threshold: find_spot_threshold(&pigment_shares, identity_seed, &body_samples),
            pigment_shares,
            color_fraction: (calculate_growth_fraction(koi_development.total_contributions)
                / calculate_growth_fraction(FULL_COLOR_CONTRIBUTIONS))
            .min(1.0),
            streak_marks: calculate_streak_marks(koi_development),
        }
    }

    /// The colors of the body this coat was built for.
    pub(crate) fn body_colors(&self) -> &'static BodyColors {
        self.body_colors
    }

    /// The print at a point, or nothing where the print leaves the point bare.
    pub(crate) fn paint(&self, print: Print, surface_point: &SurfacePoint) -> Option<CoatPaint> {
        match print {
            Print::Ground => Some(self.paint_ground(surface_point)),
            Print::GroundLight => {
                let shade_index = self.body_colors.ground_light_shade;
                Some(CoatPaint::plain(
                    &self.body_colors.ground[shade_index..=shade_index],
                ))
            }
            Print::Ink => Some(CoatPaint::plain(slice::from_ref(&self.body_colors.ink))),
            Print::Pale => Some(CoatPaint::plain(self.body_colors.pale)),
            Print::Patches => self.paint_patches(surface_point),
            Print::Glints => self
                .is_glinting(surface_point)
                .then(|| CoatPaint::plain(&GLINT_RAMP)),
            Print::Trim => Some(CoatPaint::plain(self.body_colors.trim)),
            Print::Streak => (surface_point.dither_threshold
                < self.streak_marks.streak_fin_strength)
                .then(|| CoatPaint::plain(self.body_colors.streak)),
            Print::Accent => self.paint_accent(surface_point),
        }
    }

    fn paint_ground(&self, surface_point: &SurfacePoint) -> CoatPaint {
        let shade_ramp = match self.body_colors.ground_net {
            Some(net_ramp) if is_on_scale_net(surface_point) => net_ramp,
            _ => self.body_colors.ground,
        };
        CoatPaint {
            sheen: self.body_colors.ground_sheen,
            ..CoatPaint::plain(shade_ramp)
        }
    }

    fn paint_patches(&self, surface_point: &SurfacePoint) -> Option<CoatPaint> {
        let pigment =
            self.select_body_pigment(surface_point.along_fraction, surface_point.lateral_fraction)?;
        let pigment_colors = self.body_colors.pigments.select(pigment);
        let base_pigment = self.pigment_shares.first().map(|&(pigment, _)| pigment);
        let shade_ramp = if let Some(net_ramp) = pigment_colors.net
            && is_on_scale_net(surface_point)
        {
            net_ramp
        } else if matches!(pigment, Pigment::Ki | Pigment::Orenji)
            && base_pigment == Some(pigment)
            && is_on_scale_net(surface_point)
        {
            &pigment_colors.ramp[..1]
        } else {
            pigment_colors.ramp
        };
        Some(CoatPaint {
            shade_ramp: self.develop_ramp(pigment, shade_ramp, surface_point.dither_threshold),
            brightness_shift: self.calculate_vibrancy_shift(pigment),
            saturation: self.calculate_vibrancy_saturation(),
            sheen: 0.0,
        })
    }

    /// The third pigment's color, as vivid as the language colors. A developed color
    /// that matches the trim stays plain, so it never shows against it.
    fn paint_accent(&self, surface_point: &SurfacePoint) -> Option<CoatPaint> {
        let &(tertiary_pigment, _) = self.pigment_shares.get(2)?;
        let pigment_colors = self.body_colors.pigments.select(tertiary_pigment);
        let dither_threshold = surface_point.dither_threshold;
        if pigment_colors.ramp == self.body_colors.trim
            && self.is_developed(tertiary_pigment, dither_threshold)
        {
            return Some(CoatPaint::plain(pigment_colors.ramp));
        }
        Some(CoatPaint {
            saturation: self.calculate_vibrancy_saturation(),
            ..CoatPaint::plain(self.develop_ramp(
                tertiary_pigment,
                pigment_colors.ramp,
                dither_threshold,
            ))
        })
    }

    /// Dull language colors darken and vivid ones brighten, except black, which never
    /// lightens.
    fn calculate_vibrancy_shift(&self, pigment: Pigment) -> f64 {
        let color_vibrancy = self.streak_marks.color_vibrancy;
        if color_vibrancy < 1.0 {
            -DULL_DARKENING * (1.0 - color_vibrancy)
        } else if pigment == Pigment::Sumi {
            0.0
        } else {
            VIVID_BRIGHTENING * (color_vibrancy - 1.0)
        }
    }

    /// Dull language colors pull toward their own gray; vivid ones push away from it.
    fn calculate_vibrancy_saturation(&self) -> f64 {
        let color_vibrancy = self.streak_marks.color_vibrancy;
        if color_vibrancy < 1.0 {
            DULL_SATURATION + (1.0 - DULL_SATURATION) * color_vibrancy
        } else {
            1.0 + VIVID_SATURATION_GAIN * (color_vibrancy - 1.0)
        }
    }

    /// Gin-rin: scattered scales glint, more as glimmer builds.
    fn is_glinting(&self, surface_point: &SurfacePoint) -> bool {
        let SurfacePoint {
            along_fraction,
            lateral_fraction,
            length_pixels,
            half_width_pixels,
            ..
        } = *surface_point;
        // Share of scales that glint at full glimmer.
        const FULL_GLINT_SHARE: f64 = 0.36;
        let glimmer_strength = self.streak_marks.glimmer_strength;
        if glimmer_strength <= 0.0 {
            return false;
        }
        // Glints use a finer overlay than the outline net below: small highlights
        // are scattered independently of the larger, continuous scale outlines.
        let scale_row = (lateral_fraction + 1.0) * half_width_pixels / 2.0;
        let scale_column =
            along_fraction * length_pixels / 2.4 + scale_row.floor().rem_euclid(2.0) * 0.5;
        hash_lattice_point(
            self.identity_seed ^ 0x6119,
            scale_column.floor() as i64,
            scale_row.floor() as i64,
        ) < glimmer_strength * FULL_GLINT_SHARE
            && scale_row.fract() < 0.5
            && scale_column.fract() < 0.42
    }

    /// Blend the organic patch scores with the spots' vote. The white ground competes
    /// like a pigment and takes the vote where there is no spot.
    fn select_body_pigment(&self, along_fraction: f64, lateral_fraction: f64) -> Option<Pigment> {
        let spot_pigment = self.select_spot_pigment(along_fraction, lateral_fraction);
        let mut selected_pigment = None;
        let mut best_score = (1.0 - SPOT_VOTE_WEIGHT) * WHITE_PATCH_SCORE
            + SPOT_VOTE_WEIGHT * f64::from(u8::from(spot_pigment.is_none()));
        for (pigment_index, (&(pigment, _), patch_bias)) in self
            .pigment_shares
            .iter()
            .zip(&self.patch_biases)
            .enumerate()
        {
            let patch_score = sample_patch_score(
                self.identity_seed,
                pigment_index,
                along_fraction,
                lateral_fraction,
            ) + patch_bias;
            let blended_score = (1.0 - SPOT_VOTE_WEIGHT) * patch_score
                + SPOT_VOTE_WEIGHT * f64::from(u8::from(spot_pigment == Some(pigment)));
            if blended_score > best_score {
                best_score = blended_score;
                selected_pigment = Some(pigment);
            }
        }
        selected_pigment
    }

    /// The second pigment, where its spot noise clears the spot threshold.
    fn select_spot_pigment(&self, along_fraction: f64, lateral_fraction: f64) -> Option<Pigment> {
        let &(secondary_pigment, _) = self.pigment_shares.get(1)?;
        (sample_spot_noise(self.identity_seed, along_fraction, lateral_fraction)
            > self.spot_threshold)
            .then_some(secondary_pigment)
    }

    /// Whether a pigment has developed at a pixel, from its dither threshold.
    fn is_developed(&self, pigment: Pigment, dither_threshold: f64) -> bool {
        dither_threshold <= calculate_pigment_development(pigment, self.color_fraction)
    }

    /// Swap in the pale ramp on the dithered share of pixels whose pigment has not
    /// yet come in.
    fn develop_ramp(
        &self,
        pigment: Pigment,
        shade_ramp: &'static [[u8; 4]],
        dither_threshold: f64,
    ) -> &'static [[u8; 4]] {
        if self.is_developed(pigment, dither_threshold) {
            return shade_ramp;
        }
        if shade_ramp.len() == 1 {
            return &PALE_NET_RAMP;
        }
        match pigment {
            Pigment::Beni | Pigment::Orenji => &PALE_RED_RAMP,
            Pigment::Sumi => &PALE_BLACK_RAMP,
            Pigment::Ki => &PALE_YELLOW_RAMP,
            Pigment::Ai => &PALE_BLUE_RAMP,
        }
    }
}

/// Sum each pigment's language shares, largest first; equal shares keep pigment order.
fn calculate_pigment_shares(koi_development: &KoiDevelopment) -> Vec<(Pigment, f64)> {
    let total_share: f64 = koi_development.language_shares.values().sum();
    let mut summed_shares = BTreeMap::new();
    for (language_name, language_share) in &koi_development.language_shares {
        let language_color = koi_development
            .language_colors
            .get(language_name)
            .copied()
            .flatten();
        *summed_shares
            .entry(select_pigment(language_color))
            .or_insert(0.0) += language_share / total_share;
    }
    // Sums of equal shares can differ in their last bits, so order by rounded shares.
    let rank_share = |pigment_share: f64| (pigment_share * 1e9).round();
    let mut pigment_shares: Vec<_> = summed_shares.into_iter().collect();
    pigment_shares.sort_by(|left, right| {
        rank_share(right.1)
            .total_cmp(&rank_share(left.1))
            .then(left.0.cmp(&right.0))
    });
    pigment_shares
}

/// Map a GitHub language color to the koi pigment nearest in hue. Grays and missing
/// colors become black.
fn select_pigment(language_color: Option<LanguageColor>) -> Pigment {
    const MIN_CHROMA: f64 = 0.12;
    const MIN_SATURATION: f64 = 0.2;
    let Some(LanguageColor(color_channels)) = language_color else {
        return Pigment::Sumi;
    };
    let [red, green, blue] = color_channels.map(|color_channel| f64::from(color_channel) / 255.0);
    let max_channel = red.max(green).max(blue);
    let min_channel = red.min(green).min(blue);
    let chroma = max_channel - min_channel;
    let lightness = (max_channel + min_channel) / 2.0;
    if chroma < MIN_CHROMA || chroma / (1.0 - (2.0 * lightness - 1.0).abs()) < MIN_SATURATION {
        return Pigment::Sumi;
    }
    let hue_degrees = if max_channel == red {
        60.0 * ((green - blue) / chroma).rem_euclid(6.0)
    } else if max_channel == green {
        60.0 * ((blue - red) / chroma + 2.0)
    } else {
        60.0 * ((red - green) / chroma + 4.0)
    };
    match hue_degrees {
        hue_degrees if !(18.0..330.0).contains(&hue_degrees) => Pigment::Beni,
        hue_degrees if hue_degrees < 45.0 => Pigment::Orenji,
        hue_degrees if hue_degrees < 160.0 => Pigment::Ki,
        _ => Pigment::Ai,
    }
}

/// How far a pigment has come in, from pale (0) to full color (1).
fn calculate_pigment_development(pigment: Pigment, color_fraction: f64) -> f64 {
    let (start_fraction, span_fraction) = match pigment {
        Pigment::Sumi => (0.35, 0.6),
        _ => (0.05, 0.55),
    };
    let fraction = ((color_fraction - start_fraction) / span_fraction).clamp(0.0, 1.0);
    fraction * fraction * (3.0 - 2.0 * fraction)
}

/// A grid over the whole body, weighted by half width so each sample stands for its
/// share of body area.
fn sample_body(calculate_half_width: impl Fn(f64) -> f64) -> Vec<BodySample> {
    const ALONG_STEP_FRACTION: f64 = 0.005;
    const LATERAL_STEPS: usize = 41;
    const LATERAL_STEP_FRACTION: f64 = 0.05;
    let along_steps = (1.0 / ALONG_STEP_FRACTION).round() as usize;
    let mut body_samples = Vec::with_capacity(along_steps * LATERAL_STEPS);
    for along_step in 0..along_steps {
        let along_fraction = along_step as f64 * ALONG_STEP_FRACTION;
        let area_weight = calculate_half_width(along_fraction);
        for lateral_step in 0..LATERAL_STEPS {
            body_samples.push(BodySample {
                along_fraction,
                lateral_fraction: -1.0 + lateral_step as f64 * LATERAL_STEP_FRACTION,
                area_weight,
            });
        }
    }
    body_samples
}

/// Raise or lower each pigment's patch scores until its area matches its share.
fn fit_patch_biases(
    pigment_shares: &[(Pigment, f64)],
    identity_seed: u64,
    body_samples: &[BodySample],
) -> Vec<f64> {
    const FIT_PASSES: usize = 120;
    const FIT_RATE: f64 = 0.6;
    let patch_scores: Vec<Vec<f64>> = body_samples
        .iter()
        .map(|body_sample| {
            (0..pigment_shares.len())
                .map(|pigment_index| {
                    sample_patch_score(
                        identity_seed,
                        pigment_index,
                        body_sample.along_fraction,
                        body_sample.lateral_fraction,
                    )
                })
                .collect()
        })
        .collect();
    let total_weight: f64 = body_samples
        .iter()
        .map(|body_sample| body_sample.area_weight)
        .sum();
    let mut patch_biases = vec![0.0; pigment_shares.len()];
    for _ in 0..FIT_PASSES {
        let mut covered_fractions = vec![0.0; pigment_shares.len()];
        for (body_sample, sample_scores) in body_samples.iter().zip(&patch_scores) {
            let mut covering_index = None;
            let mut best_score = WHITE_PATCH_SCORE;
            for (pigment_index, (patch_score, patch_bias)) in
                sample_scores.iter().zip(&patch_biases).enumerate()
            {
                if patch_score + patch_bias > best_score {
                    best_score = patch_score + patch_bias;
                    covering_index = Some(pigment_index);
                }
            }
            if let Some(pigment_index) = covering_index {
                covered_fractions[pigment_index] += body_sample.area_weight / total_weight;
            }
        }
        for ((patch_bias, &(_, pigment_share)), covered_fraction) in patch_biases
            .iter_mut()
            .zip(pigment_shares)
            .zip(covered_fractions)
        {
            *patch_bias += FIT_RATE * (PATCH_COVERAGE * pigment_share - covered_fraction);
        }
    }
    patch_biases
}

/// The spot noise level above which the second pigment's spots cover their target
/// share of the body; no second pigment means no spots.
fn find_spot_threshold(
    pigment_shares: &[(Pigment, f64)],
    identity_seed: u64,
    body_samples: &[BodySample],
) -> f64 {
    const SPOTS_PER_SHARE: f64 = 0.75;
    const MAX_SPOT_COVERAGE: f64 = 0.32;
    let Some(&(_, secondary_share)) = pigment_shares.get(1) else {
        return f64::INFINITY;
    };
    let spot_coverage = (secondary_share * SPOTS_PER_SHARE).min(MAX_SPOT_COVERAGE);
    let mut spot_noises: Vec<f64> = body_samples
        .iter()
        .map(|body_sample| {
            sample_spot_noise(
                identity_seed,
                body_sample.along_fraction,
                body_sample.lateral_fraction,
            )
        })
        .collect();
    spot_noises.sort_by(f64::total_cmp);
    spot_noises[((1.0 - spot_coverage) * (spot_noises.len() - 1) as f64) as usize]
}

fn sample_patch_score(
    identity_seed: u64,
    pigment_index: usize,
    along_fraction: f64,
    lateral_fraction: f64,
) -> f64 {
    let pigment_seed = identity_seed ^ (pigment_index as u64 + 1).wrapping_mul(0x9e3779b97f4a7c15);
    sample_fractal_noise(
        pigment_seed,
        along_fraction * 3.0 + pigment_index as f64 * 13.0,
        lateral_fraction * 0.95 + 7.0,
    )
}

fn sample_spot_noise(identity_seed: u64, along_fraction: f64, lateral_fraction: f64) -> f64 {
    sample_fractal_noise(
        identity_seed ^ 0x5b07,
        along_fraction * 9.0 + 30.0,
        lateral_fraction * 2.6,
    )
}

/// Offset rows of scale outlines for the Asagi body, blue patches, and the top
/// pigment's yellow or orange patches.
fn is_on_scale_net(surface_point: &SurfacePoint) -> bool {
    let SurfacePoint {
        along_fraction,
        lateral_fraction,
        length_pixels,
        half_width_pixels,
        ..
    } = *surface_point;
    // Larger cells than the independent gin-rin highlights: these form the
    // continuous outline net, rather than isolated flecks of reflected light.
    let scale_row = (lateral_fraction + 1.0) * half_width_pixels / 2.4;
    let scale_column =
        along_fraction * length_pixels / 2.8 + scale_row.floor().rem_euclid(2.0) * 0.5;
    scale_row.fract().min(scale_column.fract()) < 0.17
}

fn sample_fractal_noise(identity_seed: u64, coordinate_x: f64, coordinate_y: f64) -> f64 {
    let mut noise_sum = 0.0;
    let mut total_weight = 0.0;
    for octave_index in 0..3 {
        let frequency = 2.0_f64.powi(octave_index);
        let noise_weight = 1.0 / frequency;
        noise_sum += sample_smooth_noise(
            identity_seed,
            coordinate_x * frequency,
            coordinate_y * frequency,
        ) * noise_weight;
        total_weight += noise_weight;
    }
    noise_sum / total_weight
}

fn sample_smooth_noise(identity_seed: u64, coordinate_x: f64, coordinate_y: f64) -> f64 {
    let lattice_x = coordinate_x.floor() as i64;
    let lattice_y = coordinate_y.floor() as i64;
    let fraction_x = coordinate_x - coordinate_x.floor();
    let fraction_y = coordinate_y - coordinate_y.floor();
    let blend_x = fraction_x * fraction_x * (3.0 - 2.0 * fraction_x);
    let blend_y = fraction_y * fraction_y * (3.0 - 2.0 * fraction_y);
    let top_left = hash_lattice_point(identity_seed, lattice_x, lattice_y);
    let top_right = hash_lattice_point(identity_seed, lattice_x + 1, lattice_y);
    let bottom_left = hash_lattice_point(identity_seed, lattice_x, lattice_y + 1);
    let bottom_right = hash_lattice_point(identity_seed, lattice_x + 1, lattice_y + 1);
    let top_noise = top_left + (top_right - top_left) * blend_x;
    let bottom_noise = bottom_left + (bottom_right - bottom_left) * blend_x;
    top_noise + (bottom_noise - top_noise) * blend_y
}

fn hash_lattice_point(identity_seed: u64, lattice_x: i64, lattice_y: i64) -> f64 {
    let mut hash_bits = identity_seed
        ^ (lattice_x as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ (lattice_y as u64).wrapping_mul(0xbf58476d1ce4e5b9);
    hash_bits = (hash_bits ^ (hash_bits >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    hash_bits = (hash_bits ^ (hash_bits >> 27)).wrapping_mul(0x94d049bb133111eb);
    hash_bits ^= hash_bits >> 31;
    (hash_bits >> 11) as f64 / (1_u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::AccountSnapshot;
    use crate::koi::derive_koi_development;

    #[test]
    fn organic_patches_can_reach_both_ends_of_the_body_on_every_body() {
        let snapshot: AccountSnapshot =
            serde_json::from_str(include_str!("../tests/fixtures/account-with-history.json"))
                .unwrap();
        let mut development = derive_koi_development(&snapshot).unwrap();
        for koi_body in KoiBody::ALL {
            for language_color in ["#f34b7d", "#3572a5"] {
                development.language_shares = [("language".to_owned(), 1.0)].into();
                development.language_colors = [(
                    "language".to_owned(),
                    Some(language_color.try_into().unwrap()),
                )]
                .into();
                // Accounts may have plain ends, but there must be no blanket
                // exclusion of the snout or the tail for either red or blue patches.
                for along_fraction in [0.0, 0.01, 0.95, 0.99] {
                    let has_pigment = (0..32).any(|identity_seed| {
                        development.identity_seed = identity_seed;
                        let koi_coat = KoiCoat::new(&development, koi_body, |_| 1.0);
                        koi_coat.select_body_pigment(along_fraction, 0.0).is_some()
                    });
                    assert!(
                        has_pigment,
                        "{koi_body:?}, {language_color}, position {along_fraction}"
                    );
                }
            }
        }
    }

    #[test]
    fn only_accents_matching_the_trim_stay_plain_without_a_streak() {
        let developed_point = SurfacePoint {
            along_fraction: 0.5,
            lateral_fraction: 0.0,
            length_pixels: 40.0,
            half_width_pixels: 5.0,
            dither_threshold: 0.0,
        };
        // Each pigment takes a turn as the third language, which colors the fin roots.
        let mut ranked_colors = ["#f34b7d", "#555555", "#f1e05a", "#dea584", "#3572a5"];
        let mut saw_trim_accent = false;
        let mut saw_distinct_accent = false;
        for _ in 0..ranked_colors.len() {
            let koi_development = develop_dull_language_colors(ranked_colors);
            for koi_body in KoiBody::ALL {
                let koi_coat = KoiCoat::new(&koi_development, koi_body, |_| {
                    developed_point.half_width_pixels
                });
                let trim_paint = koi_coat.paint(Print::Trim, &developed_point).unwrap();
                let accent_paint = koi_coat.paint(Print::Accent, &developed_point).unwrap();
                let expected_saturation = if accent_paint.shade_ramp == trim_paint.shade_ramp {
                    saw_trim_accent = true;
                    trim_paint.saturation
                } else {
                    saw_distinct_accent = true;
                    DULL_SATURATION
                };
                assert_eq!(
                    accent_paint.saturation, expected_saturation,
                    "{koi_body:?}, accent {}",
                    ranked_colors[2]
                );
            }
            ranked_colors.rotate_left(1);
        }
        assert!(saw_trim_accent && saw_distinct_accent);
    }

    #[test]
    fn every_body_reads_back_from_the_name_it_writes() {
        // A name two bodies shared would read back as the first of them.
        for koi_body in KoiBody::ALL {
            assert_eq!(koi_body.to_string().parse(), Ok(koi_body));
        }
        assert_eq!(
            "purple".parse::<KoiBody>(),
            Err(KoiBodyError::Unknown("purple".to_owned()))
        );
    }

    fn develop_dull_language_colors(ranked_colors: [&str; 5]) -> KoiDevelopment {
        let account_snapshot: AccountSnapshot =
            serde_json::from_str(include_str!("../tests/fixtures/account-with-history.json"))
                .unwrap();
        let mut koi_development = derive_koi_development(&account_snapshot).unwrap();
        koi_development.total_contributions = FULL_COLOR_CONTRIBUTIONS;
        koi_development.streaks.longest.clear();
        koi_development.streaks.recent = None;
        koi_development.language_shares = ranked_colors
            .map(str::to_owned)
            .into_iter()
            .zip([0.30, 0.25, 0.20, 0.15, 0.10])
            .collect();
        koi_development.language_colors = ranked_colors
            .map(|color_hex| (color_hex.to_owned(), Some(color_hex.try_into().unwrap())))
            .into();
        koi_development
    }
}
