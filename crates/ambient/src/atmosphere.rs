//! Atmosphere: what the music is about, as plain data.
//!
//! An [`Atmosphere`] says which modes the harmony likes to sit in and how
//! the sound is shaded. It decides nothing itself: the conductor reads the
//! mode weights when it drifts, the engine reads the shading when it mixes.
//! Adding an atmosphere is adding a constant here.
//!
//! An atmosphere also names a [`Place`]: which textures are heard around
//! the music, and how loud. That too is only data; `place` makes the
//! sound.
//!
//! *Intensity* is the companion dial, from `0` to `1`. It does not belong
//! to an atmosphere: it leans whichever one is playing towards its darker
//! modes, more voices and more of the tense colour notes, or the other way.

/// The six modes the harmony can sit in, from the brightest to the darkest.
/// The index is how many fifths the scale sits below the root's Lydian.
pub(crate) const MODES: usize = 6;

/// How dark each mode sounds, Lydian to Phrygian. Intensity multiplies a
/// mode's weight by `exp(lean × darkness)`, so it tilts an atmosphere's
/// choice of modes without ever overruling it: a mode with no weight stays
/// out whatever the intensity.
pub(crate) const DARKNESS: [f64; MODES] = [-2.0, -1.0, -0.5, 0.5, 1.0, 2.0];

/// How many numbers an atmosphere is, flattened.
#[cfg(any(feature = "playback", test))]
pub(crate) const FIELDS: usize = MODES + 3 + 6;

/// The levels of the textures of a place, each from `0` (absent) to `1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// Steady rain with nearer drops.
    pub rain: f32,
    /// A breathing band of air: wind, a room's tone, a low rumble.
    pub air: f32,
    /// Where that band sits, in hertz: about 100 for a rumble, 500 for
    /// wind in leaves, 1 000 and above for a hiss.
    pub air_pitch: f32,
    /// A fire: a low roar and crackles.
    pub fire: f32,
    /// Water dripping into a resonant space.
    pub drips: f32,
    /// Short phrases of birdsong.
    pub birds: f32,
}

impl Place {
    /// Nowhere in particular: no texture at all.
    pub const NONE: Self = Self {
        rain: 0.0,
        air: 0.0,
        air_pitch: 500.0,
        fire: 0.0,
        drips: 0.0,
        birds: 0.0,
    };

    /// As six plain numbers, in a fixed order.
    #[cfg(any(feature = "playback", test))]
    pub(crate) fn to_array(self) -> [f32; 6] {
        [
            self.rain,
            self.air,
            self.air_pitch,
            self.fire,
            self.drips,
            self.birds,
        ]
    }

    #[cfg(any(feature = "playback", test))]
    pub(crate) fn from_array(values: [f32; 6]) -> Self {
        let [rain, air, air_pitch, fire, drips, birds] = values;
        Self {
            rain,
            air,
            air_pitch,
            fire,
            drips,
            birds,
        }
    }

    /// The same place with every field held to a range the synthesis can
    /// take.
    pub(crate) fn held(self) -> Self {
        let level = |value: f32| {
            if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        Self {
            rain: level(self.rain),
            air: level(self.air),
            air_pitch: if self.air_pitch.is_finite() {
                self.air_pitch.clamp(40.0, 4_000.0)
            } else {
                500.0
            },
            fire: level(self.fire),
            drips: level(self.drips),
            birds: level(self.birds),
        }
    }
}

impl Default for Place {
    fn default() -> Self {
        Self::NONE
    }
}

/// A mood for the piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Atmosphere {
    /// How much the harmony likes each mode: Lydian, Ionian, Mixolydian,
    /// Dorian, Aeolian, Phrygian. Zero keeps a mode out.
    pub modes: [f32; MODES],
    /// Scales the upper partials of every voice; `1` is neutral.
    pub brightness: f32,
    /// Leans voices in (above `1`) or out (below); `1` is neutral.
    pub density: f32,
    /// Scales the reverberation; `1` is neutral.
    pub space: f32,
    /// Where it is heard: rain, air, fire, drips, birds.
    pub place: Place,
}

impl Atmosphere {
    /// Open and mostly bright; the engine's default.
    pub const NEUTRAL: Self = Self {
        modes: [3.0, 2.0, 1.5, 1.0, 0.7, 0.0],
        brightness: 1.0,
        density: 1.0,
        space: 1.0,
        place: Place::NONE,
    };

    /// Stable minor, a little veiled.
    pub const NOIR: Self = Self {
        modes: [0.0, 0.0, 0.0, 3.0, 3.0, 0.0],
        brightness: 0.82,
        density: 0.9,
        space: 1.1,
        place: Place {
            rain: 0.6,
            air: 0.3,
            air_pitch: 160.0,
            ..Place::NONE
        },
    };

    /// The darkest modes, sparse and close.
    pub const THRILLER: Self = Self {
        modes: [0.0, 0.0, 0.0, 0.6, 2.0, 3.0],
        brightness: 0.7,
        density: 0.75,
        space: 0.9,
        place: Place {
            air: 0.5,
            air_pitch: 90.0,
            ..Place::NONE
        },
    };

    /// Bright, floating and wide.
    pub const SCI_FI: Self = Self {
        modes: [4.0, 1.0, 1.5, 0.0, 0.0, 0.0],
        brightness: 1.2,
        density: 1.0,
        space: 1.3,
        place: Place {
            air: 0.15,
            air_pitch: 1_400.0,
            ..Place::NONE
        },
    };

    /// Light with a pastoral minor in it.
    pub const FOREST: Self = Self {
        modes: [3.0, 2.0, 0.0, 2.0, 0.0, 0.0],
        brightness: 1.05,
        density: 1.0,
        space: 1.1,
        place: Place {
            air: 0.25,
            air_pitch: 500.0,
            birds: 0.6,
            ..Place::NONE
        },
    };

    /// Dark, sparse, and very reverberant.
    pub const CAVE: Self = Self {
        modes: [0.0, 0.0, 0.0, 2.0, 3.0, 1.0],
        brightness: 0.75,
        density: 0.6,
        space: 1.4,
        place: Place {
            air: 0.3,
            air_pitch: 300.0,
            drips: 0.7,
            ..Place::NONE
        },
    };

    /// By a fire at night: warm minor, few voices, close walls.
    pub const FIRESIDE: Self = Self {
        modes: [0.0, 0.0, 1.0, 3.0, 2.0, 0.0],
        brightness: 0.9,
        density: 0.6,
        space: 0.8,
        place: Place {
            fire: 0.5,
            ..Place::NONE
        },
    };

    /// Warm air and a low fire, with an indistinct murmur behind the music.
    pub const TAVERN: Self = Self {
        modes: [1.0, 4.0, 3.0, 1.0, 0.0, 0.0],
        brightness: 0.87,
        density: 0.85,
        space: 0.85,
        place: Place {
            air: 0.23,
            air_pitch: 280.0,
            fire: 0.18,
            ..Place::NONE
        },
    };

    /// Dense, close and tense, with a low room tone.
    pub const ACTION: Self = Self {
        modes: [0.0, 0.0, 0.0, 0.0, 2.0, 4.0],
        brightness: 0.83,
        density: 1.35,
        space: 0.85,
        place: Place {
            air: 0.30,
            air_pitch: 110.0,
            ..Place::NONE
        },
    };

    /// Every atmosphere this crate ships, with the name it answers to.
    pub const NAMED: [(&'static str, Self); 9] = [
        ("neutral", Self::NEUTRAL),
        ("noir", Self::NOIR),
        ("thriller", Self::THRILLER),
        ("scifi", Self::SCI_FI),
        ("forest", Self::FOREST),
        ("cave", Self::CAVE),
        ("fireside", Self::FIRESIDE),
        ("tavern", Self::TAVERN),
        ("action", Self::ACTION),
    ];

    /// The shipped atmosphere of that name.
    pub fn named(name: &str) -> Option<Self> {
        Self::NAMED
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, atmosphere)| *atmosphere)
    }

    /// The weight of the mode `fifths_below_lydian`, tilted by `intensity`.
    /// Never negative, never NaN, and zero for a mode that does not exist.
    pub(crate) fn mode_weight(&self, fifths_below_lydian: i32, intensity: f64) -> f64 {
        let Some(index) = usize::try_from(fifths_below_lydian)
            .ok()
            .filter(|index| *index < MODES)
        else {
            return 0.0;
        };
        let weight = f64::from(self.modes[index]);
        if !weight.is_finite() || weight <= 0.0 {
            return 0.0;
        }
        weight * ((intensity - 0.5) * 1.2 * DARKNESS[index]).exp()
    }

    /// The shading fields, each held to a range the mix can take.
    pub(crate) fn shading(&self) -> (f32, f32, f32) {
        let held = |value: f32, low: f32, high: f32| {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                1.0
            }
        };
        (
            held(self.brightness, 0.2, 1.6),
            held(self.density, 0.0, 2.0),
            held(self.space, 0.0, 2.0),
        )
    }

    /// As plain numbers, for handing across threads.
    #[cfg(any(feature = "playback", test))]
    pub(crate) fn to_array(self) -> [f32; FIELDS] {
        let mut values = [0.0; FIELDS];
        values[..MODES].copy_from_slice(&self.modes);
        values[MODES..MODES + 3].copy_from_slice(&[self.brightness, self.density, self.space]);
        values[MODES + 3..].copy_from_slice(&self.place.to_array());
        values
    }

    #[cfg(any(feature = "playback", test))]
    pub(crate) fn from_array(values: [f32; FIELDS]) -> Self {
        Self {
            modes: std::array::from_fn(|index| values[index]),
            brightness: values[MODES],
            density: values[MODES + 1],
            space: values[MODES + 2],
            place: Place::from_array(std::array::from_fn(|index| values[MODES + 3 + index])),
        }
    }
}

impl Default for Atmosphere {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

/// A scene in the reading application's vocabulary, not a score keyword.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    Polar,
    Thriller,
    SciFi,
    Grotte,
    Taverne,
    Feucamp,
    Foret,
    Action,
    Train,
    Sousmarin,
    Laboratoire,
}

impl Scene {
    /// All accepted application names. Matching is exact and case-sensitive.
    pub const NAMED: [(&'static str, Self); 11] = [
        ("polar", Self::Polar),
        ("thriller", Self::Thriller),
        ("scifi", Self::SciFi),
        ("grotte", Self::Grotte),
        ("taverne", Self::Taverne),
        ("feucamp", Self::Feucamp),
        ("foret", Self::Foret),
        ("action", Self::Action),
        ("train", Self::Train),
        ("sousmarin", Self::Sousmarin),
        ("laboratoire", Self::Laboratoire),
    ];

    /// The scene for an application name, or `None` for an unknown name.
    pub fn named(name: &str) -> Option<Self> {
        Self::NAMED
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, scene)| *scene)
    }

    pub(crate) const fn has_reading_place(self) -> bool {
        matches!(self, Self::Train | Self::Sousmarin | Self::Laboratoire)
    }

    /// The scene's atmosphere. The reading transport adds the synthetic
    /// train, underwater and laboratory textures separately.
    pub const fn atmosphere(self) -> Atmosphere {
        match self {
            Self::Polar => Atmosphere::NOIR,
            Self::Thriller => Atmosphere::THRILLER,
            Self::SciFi => Atmosphere::SCI_FI,
            Self::Grotte => Atmosphere::CAVE,
            Self::Taverne => Atmosphere::TAVERN,
            Self::Feucamp => Atmosphere::FIRESIDE,
            Self::Foret => Atmosphere::FOREST,
            Self::Action => Atmosphere::ACTION,
            Self::Train => Atmosphere {
                modes: [0.8, 1.5, 2.0, 3.0, 0.9, 0.0],
                brightness: 0.84,
                space: 0.95,
                ..Atmosphere::NEUTRAL
            },
            Self::Sousmarin => Atmosphere {
                modes: [1.4, 0.8, 1.0, 2.6, 1.8, 0.0],
                brightness: 0.73,
                space: 1.22,
                ..Atmosphere::NEUTRAL
            },
            Self::Laboratoire => Atmosphere {
                modes: [3.0, 1.5, 2.1, 0.9, 0.0, 0.0],
                brightness: 0.98,
                space: 1.03,
                ..Atmosphere::NEUTRAL
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shipped_atmosphere_allows_a_mode_and_survives_the_handoff() {
        for (name, atmosphere) in Atmosphere::NAMED {
            assert!(atmosphere.modes.iter().any(|w| *w > 0.0), "{name}");
            assert_eq!(Atmosphere::from_array(atmosphere.to_array()), atmosphere);
            assert_eq!(Atmosphere::named(name), Some(atmosphere));
        }
        assert_eq!(Atmosphere::named("nowhere"), None);
    }

    #[test]
    fn reading_scene_names_resolve_without_renaming_scores() {
        // The reading app and format 1 use separate vocabularies.
        for (name, want) in [
            ("polar", Atmosphere::NOIR),
            ("thriller", Atmosphere::THRILLER),
            ("scifi", Atmosphere::SCI_FI),
            ("grotte", Atmosphere::CAVE),
            ("taverne", Atmosphere::TAVERN),
            ("feucamp", Atmosphere::FIRESIDE),
            ("foret", Atmosphere::FOREST),
            ("action", Atmosphere::ACTION),
        ] {
            assert_eq!(Scene::named(name).map(Scene::atmosphere), Some(want));
        }
        for name in [
            "noir", "cave", "fireside", "forest", "tavern", "Action", "unknown",
        ] {
            assert_eq!(Scene::named(name), None);
        }
        assert_eq!(Atmosphere::named("taverne"), None);
        assert_eq!(Atmosphere::named("tavern"), Some(Atmosphere::TAVERN));
        assert_eq!(Atmosphere::named("action"), Some(Atmosphere::ACTION));
    }

    #[test]
    fn intensity_tilts_towards_the_dark_but_never_admits_a_banned_mode() {
        let a = Atmosphere::NEUTRAL;
        // Aeolian gains on Lydian as intensity rises.
        let ratio = |intensity| a.mode_weight(4, intensity) / a.mode_weight(0, intensity);
        assert!(ratio(1.0) > ratio(0.5) && ratio(0.5) > ratio(0.0));
        // Phrygian has no weight in the neutral atmosphere.
        assert_eq!(a.mode_weight(5, 1.0), 0.0);
        assert_eq!(a.mode_weight(-1, 0.5), 0.0);
        assert_eq!(a.mode_weight(6, 0.5), 0.0);
    }
}
