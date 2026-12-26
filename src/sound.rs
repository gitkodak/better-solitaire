//! Sound effects: the built-in sounds and the player for them. The sounds
//! are the .ogg files in assets/sounds (see the README there for what each
//! is for, and scripts/encode-sounds.sh for making them).
//!
//! Phones and tablets are silent for now: `Audio` there plays nothing.

use crate::celebrate::Style as CelebrateStyle;
use crate::deal::Style as DealStyle;
use crate::rage::{self, Style as RageStyle};

/// Declares the sounds: each variant's file is assets/sounds/<id>.ogg,
/// and its label is what players see in Advanced options.
macro_rules! sounds {
    ($($variant:ident => $id:literal, $label:literal,)*) => {
        /// One of the game's sound effects.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Sound {
            $($variant,)*
        }

        impl Sound {
            pub const ALL: &[Sound] = &[$(Sound::$variant,)*];

            /// Stable name: the file name, and the Developer menu id.
            pub fn id(self) -> &'static str {
                match self {
                    $(Sound::$variant => $id,)*
                }
            }

            /// What it is, for the sound list in Advanced options.
            pub fn label(self) -> &'static str {
                match self {
                    $(Sound::$variant => $label,)*
                }
            }

            #[cfg_attr(any(target_os = "android", target_os = "ios"), allow(dead_code))]
            fn bytes(self) -> &'static [u8] {
                match self {
                    $(Sound::$variant => include_bytes!(concat!("../assets/sounds/", $id, ".ogg")),)*
                }
            }
        }
    };
}

sounds! {
    // Playing
    CardPickup => "card-pickup", "Picking up a card",
    CardPlace => "card-place", "Putting a card down",
    CardInvalid => "card-invalid", "A move that isn't allowed",
    CardFlip => "card-flip", "A card turning face up",
    StockDraw => "stock-draw", "Drawing from the stock",
    StockRecycle => "stock-recycle", "Turning the stock back over",
    Foundation => "foundation", "A card onto a foundation",
    SuitDone => "suit-done", "A whole suit finished",
    Undo => "undo", "Undo",
    Hint => "hint", "Hint",
    StuckYes => "stuck-yes", "Am I stuck? Yes",
    StuckNo => "stuck-no", "Am I stuck? No",
    // Shared by several effects
    Whoosh => "whoosh", "Whoosh",
    CardsScatter => "cards-scatter", "Cards scattering",
    WoodCrack => "wood-crack", "Table cracking",
    Explosion => "explosion", "Explosion",
    Fire => "fire", "Fire",
    WindHowl => "wind-howl", "Rushing wind",
    DogBark => "dog-bark", "Dog barking",
    // Rage quits
    RageWindup => "rage-windup", "Getting angry (every rage quit)",
    RagePunch => "rage-punch", "Punch",
    RageSweep => "rage-sweep", "Arm sweep",
    RageKick => "rage-kick", "Kick",
    RageFlip => "rage-flip", "Table flip",
    RageChop => "rage-chop", "Karate chop",
    RageWind => "rage-wind", "Gust of wind",
    RageCatLand => "rage-cat-land", "Cat: jumps on the table",
    RageCatSwat => "rage-cat-swat", "Cat: swats",
    RageCatStrain => "rage-cat-strain", "Cat: squats",
    RageCatPoop => "rage-cat-poop", "Cat: the deposit",
    RageCatLeave => "rage-cat-leave", "Cat: walks off",
    RageChainsawRev => "rage-chainsaw-rev", "Chainsaw: revving",
    RageChainsawCut => "rage-chainsaw-cut", "Chainsaw: cutting",
    RageNukeDrop => "rage-nuke-drop", "Nuke: falling",
    RageNuke => "rage-nuke", "Nuke: boom",
    RageAxe => "rage-axe", "Axe",
    RageBullets => "rage-bullets", "Bullets",
    RageTornado => "rage-tornado", "Tornado",
    RageBlackhole => "rage-blackhole", "Black hole",
    RageWreck => "rage-wreck", "Wrecking ball",
    RageBurn => "rage-burn", "Fire",
    RageStompFall => "rage-stomp-fall", "Giant foot: coming down",
    RageStomp => "rage-stomp", "Giant foot: stomp",
    RageDogCharge => "rage-dog-charge", "Dog: charges through",
    RageDogSniff => "rage-dog-sniff", "Dog: sniffs",
    RageDogPee => "rage-dog-pee", "Dog: lifts a leg",
    RageDogLeave => "rage-dog-leave", "Dog: trots off",
    RageMisfireFuse => "rage-misfire-fuse", "Misfire: fuse",
    RageMisfireRun => "rage-misfire-run", "Misfire: skittering",
    RageMisfire => "rage-misfire", "Misfire: fireworks",
    // Deals
    DealShuffle => "deal-shuffle", "Shuffle (every deal)",
    DealClassic => "deal-classic", "Classic",
    DealHands => "deal-hands", "Dealer's hands",
    DealUfo => "deal-ufo", "UFO",
    DealPickup => "deal-pickup", "52-card pickup",
    DealDog => "deal-dog", "The dog fetches them",
    DealMagician => "deal-magician", "Magician",
    DealCannon => "deal-cannon", "Card cannon",
    DealRain => "deal-rain", "Raining cards",
    DealTornado => "deal-tornado", "Reverse tornado",
    DealRake => "deal-rake", "Croupier's rake",
    DealPigeons => "deal-pigeons", "Carrier pigeons",
    DealShark => "deal-shark", "Card shark",
    // Win celebrations
    Win => "win", "Fanfare (every win)",
    WinCascade => "win-cascade", "Cascade",
    WinFireworksLaunch => "win-fireworks-launch", "Fireworks: launch",
    WinFireworksBurst => "win-fireworks-burst", "Fireworks: burst",
    WinFountain => "win-fountain", "Fountain",
    WinChampagnePop => "win-champagne-pop", "Champagne: cork",
    WinChampagneFizz => "win-champagne-fizz", "Champagne: fizz",
    WinDominoes => "win-dominoes", "Dominoes",
    WinBalloons => "win-balloons", "Balloons",
    WinDoglap => "win-doglap", "Dog's victory lap",
    WinLiftoff => "win-liftoff", "Liftoff",
    WinDisco => "win-disco", "Disco",
    WinCardhouse => "win-cardhouse", "House of cards",
    // Trash can
    TrashIn => "trash-in", "Trash can: cards thrown in",
    TrashShake => "trash-shake", "Trash can: shaken out",
}

/// The groups the sounds are listed in (Advanced options, Developer menu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Playing,
    Rage,
    Deal,
    Win,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Playing, Group::Rage, Group::Deal, Group::Win];

    pub fn name(self) -> &'static str {
        match self {
            Group::Playing => "Playing and shared",
            Group::Rage => "Rage quits",
            Group::Deal => "Deals",
            Group::Win => "Celebrations",
        }
    }
}

impl Sound {
    pub fn from_id(id: &str) -> Option<Sound> {
        Sound::ALL.iter().copied().find(|s| s.id() == id)
    }

    pub fn group(self) -> Group {
        let id = self.id();
        if id.starts_with("rage-") {
            Group::Rage
        } else if id.starts_with("deal-") {
            Group::Deal
        } else if id == "win" || id.starts_with("win-") {
            Group::Win
        } else {
            Group::Playing
        }
    }
}

/// When each rage quit's sounds play: seconds after the impact (the
/// wind-up before it has its own sound), matching the animation's beats.
pub fn rage_cues(style: RageStyle) -> Vec<(f32, Sound)> {
    use Sound::*;
    match style {
        RageStyle::Punch => vec![(0.0, RagePunch), (0.0, WoodCrack)],
        RageStyle::Sweep => vec![(0.0, RageSweep)],
        RageStyle::Kick => vec![(rage::KICK_HIT, RageKick), (rage::KICK_HIT, WoodCrack)],
        RageStyle::Flip => vec![(rage::FLIP_START, RageFlip)],
        RageStyle::Chop => vec![(rage::CHOP_HIT, RageChop), (rage::CHOP_HIT, WoodCrack)],
        RageStyle::Wind => vec![(0.0, RageWind)],
        RageStyle::Cat => {
            let mut cues = vec![(rage::CAT_LAND, RageCatLand)];
            cues.extend(rage::CAT_SWATS.iter().map(|&t| (t, RageCatSwat)));
            cues.extend([(rage::CAT_SQUAT, RageCatStrain), (rage::CAT_POOP, RageCatPoop), (rage::CAT_LEAVE, RageCatLeave)]);
            cues
        }
        RageStyle::Chainsaw => vec![(0.0, RageChainsawRev), (rage::SAW_REV, RageChainsawCut)],
        RageStyle::Nuke => vec![(0.0, RageNukeDrop), (rage::NUKE_DROP, RageNuke)],
        RageStyle::Axe => {
            let mut cues: Vec<_> = rage::AXE_CHOPS.iter().map(|&t| (t, RageAxe)).collect();
            cues.push((rage::AXE_LAST, WoodCrack));
            cues
        }
        RageStyle::Bullets => vec![(0.0, RageBullets)],
        RageStyle::Tornado => vec![(0.0, RageTornado)],
        RageStyle::BlackHole => vec![(0.0, RageBlackhole)],
        RageStyle::Wreck => vec![(0.0, RageWreck)],
        RageStyle::Burn => vec![(0.0, RageBurn)],
        RageStyle::Stomp => vec![(0.0, RageStompFall), (rage::STOMP_HIT, RageStomp)],
        RageStyle::Dog => vec![
            (0.0, RageDogCharge),
            (0.2, DogBark),
            (rage::DOG_ARRIVE, RageDogSniff),
            (rage::DOG_PEE, RageDogPee),
            (rage::DOG_TROT, RageDogLeave),
        ],
        RageStyle::Misfire => vec![
            (0.0, RageMisfireFuse),
            (rage::MISFIRE_LIT, RageMisfireRun),
            (rage::MISFIRE_LIT + rage::MISFIRE_RUN, RageMisfire),
        ],
    }
}

/// Whether the cards scattering is heard when a rage quit throws them
/// (not where they are swallowed, burnt or swatted away by the cat).
pub fn rage_scatters(style: RageStyle) -> bool {
    !matches!(style, RageStyle::BlackHole | RageStyle::Burn | RageStyle::Cat)
}

/// A deal's sounds: the shuffle as it starts, then the style's own.
pub fn deal_cues(style: DealStyle) -> Vec<(f32, Sound)> {
    use Sound::*;
    let own = match style {
        DealStyle::Classic => DealClassic,
        DealStyle::Hands => DealHands,
        DealStyle::Ufo => DealUfo,
        DealStyle::Pickup => DealPickup,
        DealStyle::Dog => DealDog,
        DealStyle::Magician => DealMagician,
        DealStyle::Cannon => DealCannon,
        DealStyle::Rain => DealRain,
        DealStyle::Tornado => DealTornado,
        DealStyle::Rake => DealRake,
        DealStyle::Pigeons => DealPigeons,
        DealStyle::Shark => DealShark,
    };
    let mut cues = vec![(0.0, DealShuffle), (0.5, own)];
    if style == DealStyle::Dog {
        cues.push((1.2, DogBark));
    }
    cues
}

/// A win's sounds: the fanfare, then the celebration's own. (Blast is the
/// rage quit's, which has its own sounds.)
pub fn win_cues(style: CelebrateStyle) -> Vec<(f32, Sound)> {
    use Sound::*;
    let own: Vec<(f32, Sound)> = match style {
        CelebrateStyle::Cascade => vec![(0.3, WinCascade)],
        CelebrateStyle::Fireworks => vec![
            (0.2, WinFireworksLaunch),
            (1.1, WinFireworksBurst),
            (1.5, WinFireworksLaunch),
            (2.4, WinFireworksBurst),
        ],
        CelebrateStyle::Fountain => vec![(0.2, WinFountain)],
        CelebrateStyle::Champagne => vec![(0.3, WinChampagnePop), (0.5, WinChampagneFizz)],
        CelebrateStyle::Dominoes => (0..12).map(|i| (0.6 + i as f32 * 0.15, WinDominoes)).collect(),
        CelebrateStyle::Balloons => vec![(0.4, WinBalloons)],
        CelebrateStyle::DogLap => vec![(0.2, WinDoglap), (0.5, DogBark)],
        CelebrateStyle::Liftoff => (0..4).map(|i| (0.4 + i as f32 * 0.6, WinLiftoff)).collect(),
        CelebrateStyle::Disco => vec![(0.3, WinDisco)],
        CelebrateStyle::CardHouse => vec![(0.3, WinCardhouse)],
        CelebrateStyle::Blast => return Vec::new(),
    };
    let mut cues = vec![(0.0, Win)];
    cues.extend(own);
    cues
}

/// Plays sounds on the default output device, opened the first time a
/// sound plays. With no device (or on a phone) sounds are simply skipped.
#[derive(Default)]
pub struct Audio {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    device: Option<rodio::MixerDeviceSink>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    tried: bool,
    /// Each sound decoded the first time it plays. Decoded sounds added
    /// straight to rodio's mixer come out silent (rodio 0.23), and this
    /// also saves decoding a sound again each time it repeats.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    decoded: std::collections::HashMap<Sound, rodio::buffer::SamplesBuffer>,
}

impl Audio {
    /// Plays `sound` at `volume` (0 to 1), over whatever else is playing.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub fn play(&mut self, sound: Sound, volume: f32) {
        use rodio::Source;
        if volume <= 0.0 {
            return;
        }
        if !self.tried {
            self.tried = true;
            self.device = rodio::DeviceSinkBuilder::open_default_sink().ok().map(|mut d| {
                // Closing it when the game quits is not worth a message.
                d.log_on_drop(false);
                d
            });
        }
        let Some(device) = &self.device else { return };
        let Some(samples) = self.decoded.get(&sound).cloned().or_else(|| {
            let buffer = decode(sound)?;
            self.decoded.insert(sound, buffer.clone());
            Some(buffer)
        }) else {
            return;
        };
        device.mixer().add(samples.amplify(volume.min(1.0)));
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub fn play(&mut self, _sound: Sound, _volume: f32) {}
}

/// The whole of a sound, decoded.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn decode(sound: Sound) -> Option<rodio::buffer::SamplesBuffer> {
    use rodio::Source;
    let decoder = rodio::Decoder::new_vorbis(std::io::Cursor::new(sound.bytes())).ok()?;
    let (channels, rate) = (decoder.channels(), decoder.sample_rate());
    let samples: Vec<rodio::Sample> = decoder.collect();
    Some(rodio::buffer::SamplesBuffer::new(channels, rate, samples))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_round_trip() {
        for &s in Sound::ALL {
            assert_eq!(Sound::from_id(s.id()), Some(s), "{}", s.id());
        }
    }

    #[test]
    fn every_sound_decodes() {
        for &s in Sound::ALL {
            let bytes = s.bytes();
            assert!(bytes.starts_with(b"OggS"), "{} is not an Ogg file", s.id());
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            assert!(rodio::Decoder::new_vorbis(std::io::Cursor::new(bytes)).is_ok(), "{} won't decode", s.id());
        }
    }

    /// Plays a sound and records what the default output device puts out
    /// (WASAPI loopback), to check sound really comes out. Needs a sound
    /// device, so run it by hand: cargo test plays_out_loud -- --ignored
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn plays_out_loud() {
        use rodio::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        use std::sync::{Arc, Mutex};
        let device = rodio::cpal::default_host().default_output_device().expect("an output device");
        let config = device.default_output_config().unwrap();
        let peak = Arc::new(Mutex::new(0.0f32));
        let heard = peak.clone();
        let stream = device
            .build_input_stream::<f32, _, _>(
                config.config(),
                move |data, _| {
                    let loudest = data.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
                    let mut p = heard.lock().unwrap();
                    *p = p.max(loudest);
                },
                |_| {},
                None,
            )
            .unwrap();
        stream.play().unwrap();
        let mut audio = Audio::default();
        audio.play(Sound::Win, 1.0);
        std::thread::sleep(std::time::Duration::from_secs(2));
        let peak = *peak.lock().unwrap();
        assert!(peak > 0.1, "nothing came out (peak {peak}); is anything else muted?");
    }

    #[test]
    fn every_effect_makes_a_sound() {
        for style in RageStyle::ALL {
            assert!(!rage_cues(style).is_empty(), "{style:?}");
        }
        for style in DealStyle::ALL {
            assert!(deal_cues(style).len() >= 2, "{style:?}");
        }
        for style in CelebrateStyle::ALL {
            assert!(win_cues(style).len() >= 2, "{style:?}");
        }
    }

    #[test]
    fn every_group_has_sounds() {
        for g in Group::ALL {
            assert!(Sound::ALL.iter().any(|s| s.group() == g), "{}", g.name());
        }
    }
}
