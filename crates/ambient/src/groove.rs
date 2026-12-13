//! The groove: the composing rules of the lofi style.
//!
//! Where the ambient score has loops and no pulse, lofi has a tempo, bars
//! of sixteen steps, and a band with roles: keys that play the chords, a
//! bass, drums, and a few notes of melody. This module decides what each
//! of them plays on each step. It makes no sound: it hands the engine a
//! list of [`Event`]s — *this note, this loud, this long* — and the band
//! turns them into sound.
//!
//! Like `score`, it reads as tables and rules:
//!
//! - **Chords** follow one another by weighted moves, are grouped in
//!   phrases of sixteen bars, and a phrase often comes back.
//! - **Keys** either strike the chord on a few steps of the bar or walk
//!   through its notes.
//! - **Drums** keep the kick on the first beat and the snare on the
//!   backbeat, and vary the rest bar by bar.
//! - **The melody** is a short motif fixed for the phrase and bent to each
//!   chord, so it is heard to return rather than to wander.
//! - **Fullness** brings the roles in one after another.
//!
//! The tables and numbers of all this are the style's [`Rules`], read from
//! a file; what stays here is the way of playing them.
//!
//! The notes themselves come from the conductor's harmony, so the mood
//! and its slow drift are shared with the ambient style.

use crate::conductor::Harmony;
use crate::events::Events;
use crate::rng::Rng;

/// Steps in a bar: sixteenth notes in four-four.
pub(crate) const STEPS: usize = 16;

/// Seconds in a straight sixteenth note, before any player leans on it.
pub(crate) fn step_seconds(tempo: f64) -> f64 {
    60.0 / tempo / 4.0
}

/// The next step of a generated grid, in fractional frames. Keep the
/// fraction when advancing so a tempo never drifts by rounding each step.
#[derive(Default)]
pub(crate) struct StepClock {
    pub(crate) next: f64,
}

impl StepClock {
    pub(crate) fn due(&self, frame: u64) -> bool {
        frame as f64 >= self.next
    }

    pub(crate) fn advance(&mut self, frames: f64) {
        self.next += frames;
    }
}

/// Bars in the longest phrase of chords a style may ask for.
pub(crate) const MOST_PHRASE_BARS: usize = 64;

/// A choice among several, each with its weight.
pub(crate) type Weighted<T> = Vec<(T, f64)>;

/// The rules of a groove: everything about the style that is a table or a
/// number rather than a way of playing. They are not written here: they
/// are read from a text file, `styles/lofi.txt` for the style the engine
/// plays by default, and that file is the one to edit, or another like it
/// to write.
///
/// Degrees of the scale count from `0`, the tonic, as the code does; the
/// file counts them from 1, as musicians do.
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    /// The tempo a piece may be cast at, in beats per minute.
    pub(crate) tempo: (f64, f64),
    /// How late every second sixteenth falls, as a share of a step. This
    /// is the lilt of the style.
    pub(crate) swing: (f64, f64),
    /// Bars in a phrase of chords.
    pub(crate) phrase_bars: usize,
    /// What becomes of the chord that would run past them.
    pub(crate) phrase_end: PhraseEnd,
    /// How often a finished phrase is played again rather than replaced.
    pub(crate) phrase_returns: f64,
    /// Which degree of the scale a phrase may open on.
    pub(crate) openings: Weighted<usize>,
    /// How many bars a chord lasts.
    pub(crate) chord_bars: Weighted<usize>,
    /// From each degree of the scale, the degrees the next chord may be
    /// built on. The strongest moves of the shipped style are the falling
    /// fifths of jazz harmony: the « two-five-one ».
    pub(crate) chord_moves: [Weighted<usize>; 7],
    /// How often a chord keeps its ninth, when the scale gives it a major
    /// one.
    pub(crate) ninths: f64,
    /// The steps of the bar on which the keys may strike the whole chord,
    /// one list for each way of doing it.
    pub(crate) comping: Vec<Vec<usize>>,
    /// The orders in which the keys may walk through the chord's notes,
    /// one note every two steps.
    pub(crate) arpeggios: Vec<[usize; 8]>,
    /// Where each note of the keys' chord is placed on the keyboard,
    /// lowest first, as MIDI notes; each chord note takes the octave
    /// nearest its place.
    pub(crate) key_places: [i32; 5],
    /// What those notes are played on.
    pub(crate) keyboard: Keyboard,
    /// The bass takes the root nearest this note.
    pub(crate) bass_place: i32,
    /// The lowest and highest MIDI notes of the melody: above the chords,
    /// and within what the electric piano was recorded at.
    pub(crate) melody_register: (i32, i32),
    /// How the melody takes its turns. It states its motif on the first
    /// bar of a chord and may answer more softly on the second, this
    /// often and this loud; it is silent for the rest of the chord, and
    /// for every other chord altogether, so that it is heard as a phrase
    /// with room around it rather than as a stream.
    pub(crate) melody_answers: f64,
    pub(crate) melody_answer_level: f32,
    /// The steps on which a melody note may fall.
    pub(crate) melody_steps: Vec<usize>,
    /// How full the piece must be for each role to play. The keys always
    /// do.
    pub(crate) entrances: Entrances,
    /// What the band is heard through.
    pub(crate) tape: Tape,
}

/// What the keys of the band are played on. The notes are the same on
/// either: only the instrument under the player's hands changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Keyboard {
    /// The recorded electric piano, which the lofi style is made around.
    #[default]
    Electric,
    /// The engine's own piano, a grand played from a table of its
    /// partials.
    Piano,
}

/// How a phrase of chords ends. Chords are drawn one after another until
/// they fill the phrase, and each has a length of its own, so the last
/// one drawn may be longer than what is left: this says what becomes of
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PhraseEnd {
    /// It is played to its end, and the phrase is that much longer than
    /// its bars: by one to three bars, for one phrase in two of the
    /// shipped style and four in ten where a phrase is eight bars.
    Over,
    /// It is cut where the phrase ends, which is then its bars and no
    /// more: a short chord before the turn.
    Cut,
}

/// The tape the band is recorded on, the record it is pressed on, and
/// the chorus its piano is played through: how worn the sound is. Each is
/// a setting of the `[lofi tape]` block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tape {
    /// How far the pitch wobbles, against the engine's usual: `0` is a
    /// perfect machine.
    pub wow: f32,
    /// How hard the tape is driven, from `0`, clean, to `1`, where the
    /// piano and the drums are squeezed and thickened. The bass is not.
    pub saturation: f32,
    /// How much the tape hisses, from `0` to `1`.
    pub hiss: f32,
    /// How much the record crackles, against the engine's usual.
    pub crackle: f32,
    /// Above this frequency, in hertz, the tape gives less and less back.
    pub tone: f32,
    /// How much of a chorus the piano is given, from `0` to `1`.
    pub chorus: f32,
}

impl Rules {
    /// The lofi style the engine plays when it is given no piece, read
    /// from `styles/lofi.txt`.
    pub fn lofi() -> Self {
        crate::piece::Piece::read(include_str!("../styles/lofi.txt"), true, &|_| {
            Err("the shipped style has no album".into())
        })
        .ok()
        .and_then(|piece| piece.rules)
        .expect("the shipped lofi style is a complete groove")
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Entrances {
    pub bass: f64,
    pub hats: f64,
    pub drums: f64,
    pub melody: f64,
}

/// A role stays in until the fullness falls this far below its entrance,
/// so it does not flicker in and out at the threshold.
const LINGER: f64 = 0.06;

/// Every event sounds this many seconds after its step, so that the small
/// irregularities of a human hand can fall before the beat as well as
/// after it.
pub(crate) const LEAD: f64 = 0.015;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drum {
    Kick,
    Snare,
    Hat,
    /// The hi-hat closed with the foot: softer and longer.
    HatPedal,
    /// Hands clapped, as a rhythm box has them.
    Clap,
    /// The hi-hat struck open: it rings until it is closed.
    Open,
    /// A cymbal struck once, left to ring.
    Crash,
}

impl Drum {
    /// How many drums a written piece has a track for.
    pub(crate) const COUNT: usize = 6;

    /// Its place among them: the kick, the snare, the hat, the clap, the
    /// open hat and the cymbal. The hat closed with the foot is the hat.
    pub(crate) fn place(self) -> usize {
        match self {
            Self::Kick => 0,
            Self::Snare => 1,
            Self::Hat | Self::HatPedal => 2,
            Self::Clap => 3,
            Self::Open => 4,
            Self::Crash => 5,
        }
    }

    /// The drum at a place, by the name of its track.
    pub(crate) const NAMED: [(&'static str, Self); Self::COUNT] = [
        ("kick", Self::Kick),
        ("snare", Self::Snare),
        ("hat", Self::Hat),
        ("clap", Self::Clap),
        ("open", Self::Open),
        ("crash", Self::Crash),
    ];
}

/// Something for the band to play.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Event {
    Key {
        note: i32,
        velocity: f32,
        seconds: f64,
        late: f64,
    },
    Bass {
        note: i32,
        velocity: f32,
        seconds: f64,
        late: f64,
    },
    Drum {
        drum: Drum,
        velocity: f32,
        late: f64,
    },
}

/// A chord as the band plays it.
#[derive(Clone, Copy, Default)]
struct Chord {
    /// Its pitch classes, for the melody to lean on.
    tones: [i32; 5],
    tone_count: usize,
    /// The keys' notes, lowest first.
    keys: [i32; 5],
    key_count: usize,
    bass: i32,
    /// Semitones from its root to its fifth.
    fifth: i32,
}

#[derive(Clone, Copy)]
enum Comping {
    Strike(usize),
    Walk(usize),
}

/// What the drums play this bar, as one bit per step.
#[derive(Clone, Copy, Default)]
struct DrumBar {
    kick: u16,
    snare: u16,
    ghost_snare: Option<usize>,
    pedal: Option<usize>,
}

/// The melody's motif: on which steps it falls, and how many steps of the
/// scale each note sits from the one before.
#[derive(Clone, Copy, Default)]
struct Motif {
    steps: [usize; 4],
    moves: [i32; 4],
    len: usize,
    /// The scale step the motif starts from, counted from the tonic an
    /// octave above middle C's octave.
    anchor: i32,
}

#[derive(Clone, Copy, Default)]
struct Playing {
    bass: bool,
    hats: bool,
    drums: bool,
    melody: bool,
}

pub(crate) struct Groove {
    rules: Rules,
    rng: Rng,
    tempo: f64,
    swing: f64,
    step: usize,
    phrase: [(usize, usize); MOST_PHRASE_BARS],
    phrase_len: usize,
    chord_index: usize,
    bars_left: usize,
    bar_in_chord: usize,
    chord: Chord,
    comping: Comping,
    drums: DrumBar,
    motif: Motif,
    /// How loud the motif is in the bar being played; `0` when the melody
    /// is silent for the bar.
    singing: f32,
    playing: Playing,
    /// How loud each player is, `0` for one that sits out; see [`Player`].
    band: [f32; PLAYERS],
    /// Whether a written piece says who plays: every player the section
    /// names then plays, however full the piece is.
    seated: bool,
    /// The chord the piece writes for the bar about to be played, if it
    /// writes one.
    written: Option<WrittenChord>,
    /// The written chord being played, by its degree and its place: none
    /// while the band plays chords of its own.
    led: Option<(usize, usize)>,
}

/// The players of the band, in the order their levels are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Player {
    Keys,
    Bass,
    Hats,
    Drums,
    Melody,
}

pub(crate) const PLAYERS: usize = 5;

impl Player {
    pub(crate) const NAMED: [(&'static str, Self); PLAYERS] = [
        ("keys", Self::Keys),
        ("bass", Self::Bass),
        ("hats", Self::Hats),
        ("drums", Self::Drums),
        ("melody", Self::Melody),
    ];
}

fn pick<T: Copy>(rng: &mut Rng, choices: &[(T, f64)]) -> T {
    let total: f64 = choices.iter().map(|(_, weight)| weight).sum();
    let mut at = rng.unit() * total;
    for (choice, weight) in choices {
        at -= weight;
        if at < 0.0 {
            return *choice;
        }
    }
    choices[0].0
}

/// Hands an event to the band, unless the player it is for sits out: its
/// level is then `0`, and so is the strength of what it plays. Chance is
/// drawn for it all the same, so the others play what they would have.
fn emit(out: &mut Events<Event>, event: Event) {
    let (Event::Key { velocity, .. } | Event::Bass { velocity, .. } | Event::Drum { velocity, .. }) =
        event;
    if velocity > 0.0 {
        out.push(event);
    }
}

/// A chord a piece writes for the band, as the bar that begins finds it;
/// see [`Groove::follow`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WrittenChord {
    /// The degree of the scale it is built on, `0` for the tonic.
    pub degree: usize,
    /// Its place among the chords of its line, `0` for the first.
    pub place: usize,
    /// Whether it begins on this step, rather than being held from an
    /// earlier one.
    pub begins: bool,
}

/// The notes a chord has before its ninth: root, third, fifth, seventh.
pub(crate) const SEVENTH: usize = 4;

/// The chord on a degree of the scale: every other note from it, root,
/// third, fifth, seventh and ninth, counted from the tonic of the octave
/// under middle C's. This is the one place that says what stands on a
/// degree: the band builds its chords from it, and a piece that writes a
/// chord as a degree gives its loops the first four of these notes to
/// follow.
pub(crate) fn stacked(harmony: &Harmony, degree: usize) -> [i32; SEVENTH + 1] {
    std::array::from_fn(|k| harmony.note(48, degree + 2 * k))
}

/// `note` moved by octaves to within a tritone of `place`.
fn nearest_octave(note: i32, place: i32) -> i32 {
    note + 12 * ((place - note) as f64 / 12.0).round() as i32
}

impl Groove {
    pub(crate) fn new(mut rng: Rng, rules: Rules) -> Self {
        let tempo = rng.range(rules.tempo.0, rules.tempo.1).round();
        let swing = rng.range(rules.swing.0, rules.swing.1);
        Self {
            rules,
            rng,
            tempo,
            swing,
            step: 0,
            phrase: [(0, 0); MOST_PHRASE_BARS],
            phrase_len: 0,
            chord_index: 0,
            bars_left: 0,
            bar_in_chord: 0,
            chord: Chord::default(),
            comping: Comping::Strike(0),
            drums: DrumBar::default(),
            motif: Motif::default(),
            singing: 0.0,
            playing: Playing::default(),
            band: [1.0; PLAYERS],
            seated: false,
            written: None,
            led: None,
        }
    }

    /// Puts the groove under a written section: its tempo, its swing, the
    /// step of the bar about to be played, and how loud each player is
    /// there. From then on the section, not the fullness, says who plays.
    ///
    /// `written` is the chord the section writes on that step, if it
    /// writes one for the band. The band takes it at the bar line, in
    /// place of the next chord of its own phrase, and plays it its own
    /// way; where there is none it goes on with chords of its own.
    pub(crate) fn follow(
        &mut self,
        tempo: f64,
        swing: f64,
        step: usize,
        band: [f32; PLAYERS],
        written: Option<WrittenChord>,
    ) {
        self.tempo = tempo;
        self.swing = swing;
        self.step = step % STEPS;
        self.band = band;
        self.seated = true;
        self.written = written;
    }

    /// The swing the groove was cast at.
    pub(crate) fn swing(&self) -> f64 {
        self.swing
    }

    /// The notes of the chord being played, as a set of pitch classes: bit
    /// `n` for the note `n` semitones above C.
    pub(crate) fn chord_notes(&self) -> u16 {
        self.chord.tones[..self.chord.tone_count]
            .iter()
            .fold(0, |set, tone| set | 1 << tone.rem_euclid(12))
    }

    fn level(&self, player: Player) -> f32 {
        self.band[player as usize]
    }

    pub(crate) fn next_step(&self) -> usize {
        self.step
    }

    pub(crate) fn at_phrase_start(&self) -> bool {
        self.step == 0 && self.bars_left == 0 && self.chord_index + 1 >= self.phrase_len
    }

    /// How long one step lasts.
    pub(crate) fn step_seconds(&self) -> f64 {
        step_seconds(self.tempo)
    }

    /// A small irregularity of up to `milliseconds` either way, more often
    /// small than large.
    fn hand(&mut self, milliseconds: f64) -> f64 {
        (self.rng.unit() + self.rng.unit() - 1.0) * milliseconds / 1000.0
    }

    /// Writes a new phrase of chords, or keeps the last one.
    fn next_phrase(&mut self) {
        if self.phrase_len > 0 && self.rng.unit() < self.rules.phrase_returns {
            return;
        }
        let mut degree = pick(&mut self.rng, &self.rules.openings);
        let (mut bars, mut len) = (0, 0);
        while bars < self.rules.phrase_bars && len < self.phrase.len() {
            let drawn = pick(&mut self.rng, &self.rules.chord_bars);
            let lasts = match self.rules.phrase_end {
                PhraseEnd::Over => drawn,
                PhraseEnd::Cut => drawn.min(self.rules.phrase_bars - bars),
            };
            self.phrase[len] = (degree, lasts);
            len += 1;
            bars += lasts;
            degree = pick(&mut self.rng, &self.rules.chord_moves[degree]);
        }
        self.phrase_len = len;
        self.next_motif();
    }

    /// Writes the melody's motif for the phrase.
    fn next_motif(&mut self) {
        let len = 2 + usize::from(self.rng.unit() < 0.5) + usize::from(self.rng.unit() < 0.3);
        let mut steps = [usize::MAX; 4];
        let mut found = 0;
        while found < len {
            let step = self.rules.melody_steps[self.rng.below(self.rules.melody_steps.len())];
            if !steps[..found].contains(&step) {
                steps[found] = step;
                found += 1;
            }
        }
        steps[..len].sort_unstable();
        let mut moves = [0; 4];
        for step in &mut moves[1..len] {
            *step = pick(&mut self.rng, &[(-2, 1.0), (-1, 3.0), (1, 3.0), (2, 1.0)]);
        }
        self.motif = Motif {
            steps,
            moves,
            len,
            anchor: 2 + self.rng.below(6) as i32,
        };
    }

    /// Moves to the next chord of the phrase and builds it on the harmony
    /// as it stands now.
    fn next_chord(&mut self, harmony: &Harmony) {
        if self.phrase_len == 0 || self.chord_index + 1 >= self.phrase_len {
            self.next_phrase();
            self.chord_index = 0;
        } else {
            self.chord_index += 1;
        }
        let (degree, bars) = self.phrase[self.chord_index];
        self.bars_left = bars;
        self.build(harmony, degree);
    }

    /// Takes a chord the piece writes, in place of the next of a phrase.
    fn take(&mut self, harmony: &Harmony, written: WrittenChord) {
        // Where the chords are written, a phrase is one pass of their
        // line. What is left of it to play again or to replace is the
        // melody's motif, kept as often as a phrase returns.
        if written.place == 0
            && (self.motif.len == 0 || self.rng.unit() >= self.rules.phrase_returns)
        {
            self.next_motif();
        }
        self.led = Some((written.degree, written.place));
        self.chord_index = written.place;
        self.build(harmony, written.degree);
    }

    /// Builds the chord on a degree of the harmony as it stands now, and
    /// picks how the keys play it.
    fn build(&mut self, harmony: &Harmony, degree: usize) {
        let stacked = stacked(harmony, degree);
        // A minor ninth grinds against the root: leave it out.
        let ninth =
            (stacked[SEVENTH] - stacked[0]) % 12 == 2 && self.rng.unit() < self.rules.ninths;
        let count = if ninth { SEVENTH + 1 } else { SEVENTH };
        let mut chord = Chord {
            tone_count: count,
            key_count: count,
            bass: nearest_octave(stacked[0], self.rules.bass_place),
            fifth: stacked[2] - stacked[0],
            ..Chord::default()
        };
        for (k, note) in stacked.iter().enumerate().take(count) {
            chord.tones[k] = note.rem_euclid(12);
            chord.keys[k] = nearest_octave(*note, self.rules.key_places[k]);
        }
        chord.keys[..count].sort_unstable();
        self.chord = chord;

        self.comping = if self.rng.unit() < 0.5 {
            Comping::Strike(self.rng.below(self.rules.comping.len()))
        } else {
            Comping::Walk(self.rng.below(self.rules.arpeggios.len()))
        };
    }

    /// Writes the drums' bar: the kick on the first beat and the snare on
    /// the backbeat are the rule, the rest is this bar's variation.
    fn next_drum_bar(&mut self) {
        let mut bar = DrumBar {
            kick: 1,
            ..DrumBar::default()
        };
        if self.rng.unit() < 0.6 {
            bar.kick |= 1 << 10;
        }
        if self.rng.unit() < 0.35 {
            bar.kick |= 1 << 7;
        }
        if self.rng.unit() < 0.2 {
            bar.kick |= 1 << if self.rng.unit() < 0.5 { 3 } else { 13 };
        }
        // Now and then a half-time bar: one snare, on the third beat.
        bar.snare = if self.rng.unit() < 0.25 {
            1 << 8
        } else {
            1 << 4 | 1 << 12
        };
        bar.ghost_snare = (self.rng.unit() < 0.2).then_some(15);
        bar.pedal = (self.rng.unit() < 0.3).then_some(14);
        self.drums = bar;
    }

    /// Decides which roles play, from how full the piece is.
    fn seat(&mut self, fullness: f64) {
        let stays = |playing: bool, entrance: f64| {
            fullness > if playing { entrance - LINGER } else { entrance }
        };
        if self.seated {
            self.playing = Playing {
                bass: true,
                hats: true,
                drums: true,
                melody: true,
            };
            return;
        }
        let entrances = self.rules.entrances;
        self.playing = Playing {
            bass: stays(self.playing.bass, entrances.bass),
            hats: stays(self.playing.hats, entrances.hats),
            drums: stays(self.playing.drums, entrances.drums),
            melody: stays(self.playing.melody, entrances.melody),
        };
    }

    /// Whether the motif is heard in the bar that starts, and how loud; see
    /// [`Rules::melody_answers`]. A whole statement or none: a motif that lost a
    /// note here and there would not be heard as one.
    fn melody_turn(&mut self) -> f32 {
        if !self.playing.melody || self.chord_index % 2 == 1 {
            return 0.0;
        }
        match self.bar_in_chord {
            0 => 1.0,
            1 if self.rng.unit() < self.rules.melody_answers => self.rules.melody_answer_level,
            _ => 0.0,
        }
    }

    /// The melody note for the motif's `index`-th place, bent to the chord:
    /// the motif's own note if the chord has it, otherwise the chord note
    /// one scale step away, and never a note a semitone above a chord
    /// note, which is the one clash a melody cannot carry.
    fn melody_note(&self, harmony: &Harmony, index: usize) -> i32 {
        let wanted: i32 = self.motif.anchor + self.motif.moves[..=index].iter().sum::<i32>();
        let wanted = wanted.clamp(0, 13);
        let tones = &self.chord.tones[..self.chord.tone_count];
        let note = |degree: i32| {
            // Folded into the melody's register: above it the electric
            // piano has no recorded note and turns thin.
            let mut note = harmony.note(60, degree.clamp(0, 13) as usize);
            while note > self.rules.melody_register.1 {
                note -= 12;
            }
            while note < self.rules.melody_register.0 {
                note += 12;
            }
            note
        };
        let in_chord = |degree: i32| tones.contains(&note(degree).rem_euclid(12));
        let clashes =
            |degree: i32| tones.contains(&(note(degree) - 1).rem_euclid(12)) && !in_chord(degree);
        for offset in [0, 1, -1] {
            if in_chord(wanted + offset) {
                return note(wanted + offset);
            }
        }
        for offset in [0, 1, -1, 2, -2] {
            if !clashes(wanted + offset) {
                return note(wanted + offset);
            }
        }
        note(wanted)
    }

    /// Plays one step: fills `out` with what the band does on it, then
    /// moves on. `fullness`, from `0` to `1`, is how full the piece is.
    pub(crate) fn advance(&mut self, harmony: &Harmony, fullness: f64, out: &mut Events<Event>) {
        out.clear();
        let step = self.step;
        if step == 0 {
            match self.written {
                // The piece writes the chord of this bar: the band takes
                // it where it begins, and holds it otherwise. A chord it
                // is not on, after a file was saved while playing, is
                // taken as one that begins.
                Some(written) => {
                    if written.begins || self.led != Some((written.degree, written.place)) {
                        self.take(harmony, written);
                        self.bar_in_chord = 0;
                    } else {
                        self.bar_in_chord += 1;
                    }
                }
                None => {
                    // Back from written chords to its own: on a phrase
                    // begun afresh, not on what was left of an old one.
                    if self.led.take().is_some() {
                        self.bars_left = 0;
                        self.chord_index = self.phrase_len;
                    }
                    if self.bars_left == 0 {
                        self.next_chord(harmony);
                        self.bar_in_chord = 0;
                    } else {
                        self.bar_in_chord += 1;
                    }
                    self.bars_left -= 1;
                }
            }
            self.next_drum_bar();
            self.seat(fullness);
            self.singing = self.melody_turn();
        }

        let length = self.step_seconds();
        // Every second sixteenth is late: the swing.
        let late = LEAD
            + if step % 2 == 1 {
                self.swing * length
            } else {
                0.0
            };
        let chord = self.chord;
        // A player the section leaves out is drawn for all the same, so
        // that the others play what they would have played with it.
        let keys = self.level(Player::Keys);
        let melody = self.level(Player::Melody);
        let bass = self.level(Player::Bass);
        let drums = self.level(Player::Drums);
        let hats = self.level(Player::Hats);

        match self.comping {
            Comping::Strike(pattern) => {
                if self.rules.comping[pattern].contains(&step)
                    && self.rng.unit() < 0.55 + 0.45 * fullness
                {
                    let velocity = 0.22 + 0.12 * self.rng.unit() as f32;
                    let mut roll = late + self.hand(6.0);
                    for &note in &chord.keys[..chord.key_count] {
                        let velocity = keys * velocity * (0.85 + 0.3 * self.rng.unit() as f32);
                        if keys > 0.0 {
                            emit(
                                out,
                                Event::Key {
                                    note,
                                    velocity,
                                    seconds: 2.2,
                                    late: roll.max(0.0),
                                },
                            );
                        }
                        // The hand rolls the chord from the bottom up.
                        roll += 0.012 + 0.02 * self.rng.unit();
                    }
                }
            }
            Comping::Walk(order) => {
                if step.is_multiple_of(2) && self.rng.unit() < 0.35 + 0.6 * fullness {
                    let note = chord.keys[self.rules.arpeggios[order][step / 2] % chord.key_count];
                    let velocity = keys * (0.16 + 0.1 * self.rng.unit() as f32);
                    let late = (late + self.hand(8.0)).max(0.0);
                    if keys > 0.0 {
                        emit(
                            out,
                            Event::Key {
                                note,
                                velocity,
                                seconds: 1.2,
                                late,
                            },
                        );
                    }
                }
            }
        }

        if self.singing > 0.0 {
            let steps = &self.motif.steps[..self.motif.len];
            if let Some(index) = steps.iter().position(|at| *at == step) {
                // Each note lasts until the next one, so the line is one
                // voice; the last is left to ring.
                let seconds = match steps.get(index + 1) {
                    Some(next) => (next - step) as f64 * length * 0.95,
                    None => 1.6,
                };
                let velocity = melody * self.singing * (0.2 + 0.08 * self.rng.unit() as f32);
                let late = (late + self.hand(8.0)).max(0.0);
                if melody > 0.0 {
                    emit(
                        out,
                        Event::Key {
                            note: self.melody_note(harmony, index),
                            velocity,
                            seconds,
                            late,
                        },
                    );
                }
            }
        }

        if self.playing.bass {
            if step == 0 && self.rng.unit() < 0.92 {
                emit(
                    out,
                    Event::Bass {
                        note: chord.bass,
                        velocity: 0.45 * bass,
                        seconds: length * (4.0 + 4.0 * self.rng.unit()),
                        late: (late + self.hand(5.0)).max(0.0),
                    },
                );
            } else if matches!(step, 7 | 10 | 14) && self.rng.unit() < 0.22 {
                // A pick-up note: the fifth, or the octave.
                let up = if self.rng.unit() < 0.5 {
                    chord.fifth
                } else {
                    12
                };
                emit(
                    out,
                    Event::Bass {
                        note: chord.bass + up,
                        velocity: 0.35 * bass,
                        seconds: length * 3.0,
                        late: (late + self.hand(6.0)).max(0.0),
                    },
                );
            }
        }

        let weight = 0.6 + 0.4 * fullness as f32;
        if self.playing.drums {
            let weight = weight * drums;
            if self.drums.kick & (1 << step) != 0 && self.rng.unit() > 0.1 {
                emit(
                    out,
                    Event::Drum {
                        drum: Drum::Kick,
                        velocity: 0.85 * weight,
                        late: (late + self.hand(10.0)).max(0.0),
                    },
                );
            }
            if self.drums.snare & (1 << step) != 0 {
                // The backbeat drags a hair behind: the laid-back feel.
                emit(
                    out,
                    Event::Drum {
                        drum: Drum::Snare,
                        velocity: 0.5 * weight,
                        late: (late + 0.012 + self.hand(8.0)).max(0.0),
                    },
                );
            }
            if self.drums.ghost_snare == Some(step) {
                emit(
                    out,
                    Event::Drum {
                        drum: Drum::Snare,
                        velocity: 0.16 * weight,
                        late: (late + self.hand(8.0)).max(0.0),
                    },
                );
            }
        }
        if self.playing.hats {
            let weight = weight * hats;
            let hat = if self.drums.pedal == Some(step) {
                Some((Drum::HatPedal, 0.1))
            } else if step.is_multiple_of(2) {
                // Eighth notes, the ones on the beat a little stronger,
                // with one missing now and then.
                (self.rng.unit() > 0.1)
                    .then_some((Drum::Hat, if step.is_multiple_of(4) { 0.17 } else { 0.12 }))
            } else {
                // A ghost on the off sixteenth, more often when fuller.
                (self.rng.unit() < 0.1 + 0.4 * fullness).then_some((Drum::Hat, 0.06))
            };
            if let Some((drum, velocity)) = hat {
                emit(
                    out,
                    Event::Drum {
                        drum,
                        velocity: velocity * weight,
                        late: (late + self.hand(5.0)).max(0.0),
                    },
                );
            }
        }

        self.step = (step + 1) % STEPS;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DORIAN: Harmony = Harmony {
        root: 2,
        scale: [0, 2, 3, 5, 7, 9, 10],
    };

    /// Every event of `bars` bars at one fullness, with the step it fell on.
    fn play(seed: u64, fullness: f64, bars: usize) -> Vec<(usize, Event)> {
        let mut groove = Groove::new(Rng::new(seed), Rules::lofi());
        let mut events = Events::new();
        let mut heard = Vec::new();
        for step in 0..bars * STEPS {
            groove.advance(&DORIAN, fullness, &mut events);
            heard.extend(events.iter().map(|event| (step % STEPS, *event)));
        }
        heard
    }

    fn in_scale(note: i32) -> bool {
        DORIAN.scale.contains(&(note - DORIAN.root).rem_euclid(12))
    }

    #[test]
    fn under_a_section_the_named_players_play_and_the_others_sit_out() {
        // Every event of 32 bars with a given band, at the lowest fullness.
        let play = |band: [f32; PLAYERS]| {
            let mut groove = Groove::new(Rng::new(4), Rules::lofi());
            let mut events = Events::new();
            let mut heard = Vec::new();
            for step in 0..32 * STEPS {
                groove.follow(90.0, 0.2, step, band, None);
                groove.advance(&DORIAN, 0.0, &mut events);
                heard.extend(events.iter().copied());
            }
            heard
        };
        let drums = |events: &[Event]| {
            events
                .iter()
                .filter(|event| matches!(event, Event::Drum { .. }))
                .count()
        };
        let basses = |events: &[Event]| {
            events
                .iter()
                .filter(|event| matches!(event, Event::Bass { .. }))
                .count()
        };
        // Named players play even in an empty piece: the section decides.
        let all = play([1.0; PLAYERS]);
        assert!(drums(&all) > 100 && basses(&all) > 10);
        // The keys alone: no bass, no drum, and the same keys as before.
        let alone = play([1.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!((drums(&alone), basses(&alone)), (0, 0));
        assert!(!alone.is_empty());
        let keys_of = |events: &[Event]| -> Vec<Event> {
            events
                .iter()
                .filter(|event| matches!(event, Event::Key { .. }))
                .copied()
                .collect()
        };
        let without_melody = play([1.0, 1.0, 1.0, 1.0, 0.0]);
        assert_eq!(keys_of(&alone), keys_of(&without_melody));
        // A level makes a player softer, not other.
        let soft = play([0.5, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(soft.len(), alone.len());
        for (soft, full) in soft.iter().zip(&alone) {
            let (Event::Key { velocity: a, .. }, Event::Key { velocity: b, .. }) = (soft, full)
            else {
                panic!("the keys alone play keys");
            };
            assert!((a - 0.5 * b).abs() < 1e-6);
        }
    }

    /// One pass of a line of written chords, each with its degree and its
    /// bars, handed to the band step by step as a section does. `each_bar`
    /// is told, after the first step of every bar, which chord of the line
    /// the bar is in and how long that chord has been held.
    fn lead(
        groove: &mut Groove,
        line: &[(usize, usize)],
        mut each_bar: impl FnMut(&Groove, usize, usize),
    ) {
        let mut events = Events::new();
        let mut bar = 0;
        for (place, &(degree, bars)) in line.iter().enumerate() {
            for held in 0..bars {
                for step in 0..STEPS {
                    let written = WrittenChord {
                        degree,
                        place,
                        begins: held == 0 && step == 0,
                    };
                    groove.follow(74.0, 0.2, bar * STEPS + step, [1.0; PLAYERS], Some(written));
                    groove.advance(&DORIAN, 1.0, &mut events);
                    if step == 0 {
                        each_bar(groove, place, held);
                    }
                }
                bar += 1;
            }
        }
    }

    #[test]
    fn a_written_chord_is_taken_where_it_begins_and_held_to_its_end() {
        // The sixth degree for four bars, then the fourth and the fifth
        // for two each.
        let line = [(5, 4), (3, 2), (4, 2)];
        for seed in 0..12 {
            let mut groove = Groove::new(Rng::new(seed), Rules::lofi());
            for _ in 0..3 {
                lead(&mut groove, &line, |groove, place, held| {
                    let degree = line[place].0;
                    let tones = &groove.chord.tones[..groove.chord.tone_count];
                    // The chord is the one the band builds on that degree:
                    // a seventh chord, and a ninth when it cares to.
                    assert!(tones.len() >= SEVENTH, "seed {seed}");
                    for (tone, note) in tones.iter().zip(stacked(&DORIAN, degree)) {
                        assert_eq!(*tone, note.rem_euclid(12), "seed {seed}");
                    }
                    // In D dorian the ninth over the sixth degree is a
                    // minor one, which the band never plays.
                    assert!(degree != 5 || tones.len() == SEVENTH);
                    assert_eq!(groove.chord.bass.rem_euclid(12), tones[0]);
                    assert_eq!(groove.bar_in_chord, held, "seed {seed}");
                });
            }
        }
    }

    #[test]
    fn over_written_chords_the_melody_sings_on_every_other_one() {
        let line = [(1, 2), (0, 2), (3, 2), (0, 2)];
        let mut sung = [0; 4];
        for seed in 0..8 {
            let mut groove = Groove::new(Rng::new(seed), Rules::lofi());
            for _ in 0..4 {
                lead(&mut groove, &line, |groove, place, _| {
                    if groove.singing > 0.0 {
                        sung[place] += 1;
                    }
                });
            }
        }
        assert!(sung[0] > 0 && sung[2] > 0, "{sung:?}");
        assert_eq!((sung[1], sung[3]), (0, 0));
    }

    #[test]
    fn a_pass_of_written_chords_keeps_its_motif_as_often_as_a_phrase_returns() {
        // How many times the motif changed over sixteen passes of a line.
        let changes = |returns: f64| {
            let mut rules = Rules::lofi();
            rules.phrase_returns = returns;
            let mut groove = Groove::new(Rng::new(5), rules);
            let mut motifs = Vec::new();
            for _ in 0..16 {
                lead(&mut groove, &[(1, 2), (4, 2)], |groove, place, held| {
                    if (place, held) == (0, 0) {
                        let motif = groove.motif;
                        motifs.push((motif.steps, motif.moves, motif.len, motif.anchor));
                    }
                });
            }
            motifs.dedup();
            motifs.len() - 1
        };
        // Always kept, the piece has one motif; never kept, one a pass,
        // but for two that fall alike.
        assert_eq!(changes(1.0), 0);
        assert!(changes(0.0) >= 12, "{}", changes(0.0));
        let sometimes = changes(0.4);
        assert!((3..=13).contains(&sometimes), "{sometimes}");
    }

    #[test]
    fn where_no_chord_is_written_the_band_draws_a_phrase_afresh() {
        let mut groove = Groove::new(Rng::new(9), Rules::lofi());
        lead(&mut groove, &[(5, 4), (3, 2)], |_, _, _| {});
        // The first step of a bar the section leaves to the band.
        let mut events = Events::new();
        groove.follow(74.0, 0.2, 0, [1.0; PLAYERS], None);
        groove.advance(&DORIAN, 1.0, &mut events);
        assert_eq!(groove.led, None);
        assert_eq!((groove.chord_index, groove.bar_in_chord), (0, 0));
        let (degree, bars) = groove.phrase[0];
        assert_eq!(groove.bars_left, bars - 1);
        assert_eq!(
            groove.chord.tones[0],
            stacked(&DORIAN, degree)[0].rem_euclid(12)
        );
    }

    #[test]
    fn every_note_belongs_to_the_scale_and_sits_in_its_register() {
        for seed in 0..12 {
            for (_, event) in play(seed, 1.0, 64) {
                match event {
                    Event::Key { note, .. } => {
                        assert!(in_scale(note), "seed {seed}: key {note}");
                        assert!((48..=90).contains(&note), "seed {seed}: key {note}");
                    }
                    Event::Bass { note, .. } => {
                        assert!(in_scale(note), "seed {seed}: bass {note}");
                        assert!((30..=55).contains(&note), "seed {seed}: bass {note}");
                    }
                    Event::Drum { .. } => {}
                }
            }
        }
    }

    #[test]
    fn the_snare_keeps_the_backbeat_and_the_kick_the_first_beat() {
        for seed in 0..12 {
            let heard = play(seed, 1.0, 64);
            let (mut loud_snares, mut first_beat_kicks) = (0, 0);
            for (step, event) in &heard {
                if let Event::Drum { drum, velocity, .. } = event {
                    if *drum == Drum::Snare && *velocity > 0.3 {
                        assert!(matches!(step, 4 | 8 | 12), "seed {seed}: snare on {step}");
                        loud_snares += 1;
                    }
                    if *drum == Drum::Kick && *step == 0 {
                        first_beat_kicks += 1;
                    }
                }
            }
            assert!(loud_snares >= 64, "seed {seed}: {loud_snares} snares");
            // One kick in ten is left out, by rule.
            assert!(first_beat_kicks >= 48, "seed {seed}: {first_beat_kicks}");
        }
    }

    #[test]
    fn roles_enter_one_after_another_as_the_piece_fills() {
        let count = |fullness: f64| {
            let (mut keys, mut bass, mut hats, mut drums) = (0, 0, 0, 0);
            for (_, event) in play(4, fullness, 48) {
                match event {
                    Event::Key { .. } => keys += 1,
                    Event::Bass { .. } => bass += 1,
                    Event::Drum {
                        drum: Drum::Hat | Drum::HatPedal,
                        ..
                    } => hats += 1,
                    Event::Drum { .. } => drums += 1,
                }
            }
            (keys, bass, hats, drums)
        };
        let (keys, bass, hats, drums) = count(0.1);
        assert!(keys > 0 && bass == 0 && hats == 0 && drums == 0);
        let (_, bass, hats, drums) = count(0.3);
        assert!(bass > 0 && hats == 0 && drums == 0);
        let (_, _, hats, drums) = count(0.4);
        assert!(hats > 0 && drums == 0);
        let (_, _, _, drums) = count(0.5);
        assert!(drums > 0);
        // Fuller means more notes from the keys too.
        assert!(count(1.0).0 > count(0.1).0);
    }

    #[test]
    fn swing_delays_every_second_step_and_nothing_sounds_before_its_step() {
        let mut groove = Groove::new(Rng::new(9), Rules::lofi());
        let swing = groove.swing * groove.step_seconds();
        let mut events = Events::new();
        let (mut even, mut odd) = (Vec::new(), Vec::new());
        for step in 0..64 * STEPS {
            groove.advance(&DORIAN, 1.0, &mut events);
            for event in events.iter() {
                if let Event::Drum {
                    drum: Drum::Hat,
                    late,
                    ..
                } = event
                {
                    assert!(*late >= 0.0, "late {late}");
                    if step % 2 == 0 { &mut even } else { &mut odd }.push(*late);
                }
            }
        }
        let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;
        assert!((mean(&odd) - mean(&even) - swing).abs() < 0.002);
    }

    #[test]
    fn a_phrase_fills_its_sixteen_bars_and_the_melody_never_grinds() {
        for seed in 0..30 {
            let mut groove = Groove::new(Rng::new(seed), Rules::lofi());
            let mut events = Events::new();
            for _ in 0..40 * STEPS {
                groove.advance(&DORIAN, 1.0, &mut events);
                let bars: usize = groove.phrase[..groove.phrase_len].iter().map(|c| c.1).sum();
                assert!(
                    bars >= Rules::lofi().phrase_bars,
                    "seed {seed}: phrase of {bars} bars"
                );
                let tones = &groove.chord.tones[..groove.chord.tone_count];
                for index in 0..groove.motif.len {
                    let pitch = groove.melody_note(&DORIAN, index).rem_euclid(12);
                    let grinds =
                        tones.contains(&(pitch - 1).rem_euclid(12)) && !tones.contains(&pitch);
                    assert!(!grinds, "seed {seed}: melody {pitch} over {tones:?}");
                    let note = groove.melody_note(&DORIAN, index);
                    assert!((62..=83).contains(&note), "seed {seed}: melody note {note}");
                }
            }
        }
    }

    /// The first phrase a band draws at a seed, as (degree, bars), for
    /// phrases of `bars` bars that end as `end` says.
    fn first_phrase(seed: u64, bars: usize, end: PhraseEnd) -> Vec<(usize, usize)> {
        let mut rules = Rules::lofi();
        (rules.phrase_bars, rules.phrase_end) = (bars, end);
        let mut groove = Groove::new(Rng::new(seed), rules);
        groove.next_phrase();
        groove.phrase[..groove.phrase_len].to_vec()
    }

    #[test]
    fn a_phrase_that_is_cut_is_its_bars_and_no_more() {
        let total = |phrase: &[(usize, usize)]| phrase.iter().map(|chord| chord.1).sum::<usize>();
        for bars in [8, 16] {
            let mut ran_over = 0;
            for seed in 0..200 {
                let over = first_phrase(seed, bars, PhraseEnd::Over);
                let cut = first_phrase(seed, bars, PhraseEnd::Cut);
                assert_eq!(total(&cut), bars, "seed {seed}");
                // It is the same chords, the last one shorter by what ran
                // over: a phrase that fits is the same phrase both ways.
                let beyond = total(&over) - bars;
                ran_over += usize::from(beyond > 0);
                let mut shortened = over.clone();
                shortened.last_mut().unwrap().1 -= beyond;
                assert_eq!(cut, shortened, "seed {seed}");
            }
            // Both cases are met: the phrases that fit and those that do
            // not.
            assert!((20..180).contains(&ran_over), "{bars} bars: {ran_over}");
        }
    }

    #[test]
    fn a_band_whose_phrases_are_cut_opens_one_every_eight_bars() {
        for seed in 0..12 {
            let mut rules = Rules::lofi();
            (rules.phrase_bars, rules.phrase_end) = (8, PhraseEnd::Cut);
            let mut groove = Groove::new(Rng::new(seed), rules);
            let mut events = Events::new();
            for bar in 0..80 {
                for step in 0..STEPS {
                    groove.advance(&DORIAN, 1.0, &mut events);
                    if step == 0 {
                        let opens = groove.chord_index == 0 && groove.bar_in_chord == 0;
                        assert_eq!(opens, bar % 8 == 0, "seed {seed}, bar {bar}");
                    }
                }
            }
        }
    }

    /// A measure, run by hand: how often a phrase the shipped style draws
    /// runs over its bars, and by how many.
    #[test]
    #[ignore]
    fn how_often_a_phrase_runs_over_its_bars() {
        for bars in [8, 16] {
            let mut beyond = [0usize; 4];
            for seed in 0..10_000 {
                let phrase = first_phrase(seed, bars, PhraseEnd::Over);
                beyond[phrase.iter().map(|chord| chord.1).sum::<usize>() - bars] += 1;
            }
            println!("phrase {bars}: of 10000, {beyond:?} run over by 0, 1, 2 and 3 bars");
        }
    }

    #[test]
    fn the_melody_states_its_whole_motif_then_leaves_room() {
        for seed in 0..12 {
            let mut groove = Groove::new(Rng::new(seed), Rules::lofi());
            let mut events = Events::new();
            let (mut sung, mut silent) = (0, 0);
            for _ in 0..96 {
                // What the bar is about to do, then what it did.
                let mut high_notes = 0;
                for step in 0..STEPS {
                    groove.advance(&DORIAN, 1.0, &mut events);
                    if step == 0 && groove.singing > 0.0 {
                        // Stated on a chord's first bar or answered on its
                        // second, never later, and on every other chord.
                        assert!(groove.bar_in_chord <= 1, "seed {seed}");
                        assert_eq!(groove.chord_index % 2, 0, "seed {seed}");
                    }
                    high_notes += events
                        .iter()
                        .filter(|event| matches!(event, Event::Key { seconds, .. } if *seconds != 2.2 && *seconds != 1.2))
                        .count();
                }
                if groove.singing > 0.0 {
                    // Every note of the motif, not a few of them.
                    assert_eq!(high_notes, groove.motif.len, "seed {seed}");
                    sung += 1;
                } else {
                    assert_eq!(high_notes, 0, "seed {seed}");
                    silent += 1;
                }
            }
            // It sings, and it is silent more often than it sings.
            assert!(
                sung > 8 && silent > sung,
                "seed {seed}: {sung} sung, {silent} silent"
            );
        }
    }
}
