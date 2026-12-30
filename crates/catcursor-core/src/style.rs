#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Animal {
    Cat = 0,
    Fox = 1,
    Bunny = 2,
    Bear = 3,
    Dog = 4,
    Picture = 5,
    Raccoon = 6,
    Rock = 7,
    Rat = 8,
}

impl Animal {
    pub fn as_index(self) -> f32 {
        (self as u32) as f32
    }

    pub fn sound_name(self) -> &'static str {
        match self {
            Animal::Cat => "voice-cat",
            Animal::Fox => "voice-fox",
            Animal::Bunny => "voice-bunny",
            Animal::Bear => "voice-bear",
            Animal::Dog => "voice-dog",
            Animal::Picture => "voice-picture",
            Animal::Raccoon => "voice-fox",
            Animal::Rock => "",
            Animal::Rat => "voice-bunny",
        }
    }
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    Solid = 0,
    Tabby = 1,
    Tuxedo = 2,
    Patches = 3,
    Points = 4,
    Spots = 5,
    Suit = 6,
    Hood = 7,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accessory {
    None = 0,
    Collar = 1,
    Bow = 2,
    Santa = 3,
    Cape = 4,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    None = 0,
    Lightning = 1,
    Fire = 2,
    Ice = 3,
    Quake = 4,
    Shadow = 5,
    Stars = 6,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub id: String,
    pub name: String,
    pub animal: Animal,
    pub pattern: Pattern,
    pub fur: String,
    pub fur2: String,
    pub eye: String,
    pub pupil: String,
    pub pupil_size: f32,
    pub eye_size: f32,
    pub outline: String,
    pub outline_width: f32,
    pub inner: String,
    pub nose: bool,
    pub accent: String,
    pub accessory: Accessory,
    pub accessory_color: String,
    pub chub: f32,
    pub head: f32,
    pub ears: f32,
    pub tail: f32,
    pub fluff: f32,
    pub word: String,
    pub emoji: String,
    pub image_file: Option<String>,
    pub power: Power,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            id: "midnight".into(),
            name: "Midnight".into(),
            animal: Animal::Cat,
            pattern: Pattern::Solid,
            fur: "050505".into(),
            fur2: "2A2A2A".into(),
            eye: "E5B437".into(),
            pupil: "050505".into(),
            pupil_size: 0.68,
            eye_size: 1.0,
            outline: "FAFAF7".into(),
            outline_width: 1.0,
            inner: "161616".into(),
            nose: false,
            accent: "E5B437".into(),
            accessory: Accessory::None,
            accessory_color: "D8392F".into(),
            chub: 1.0,
            head: 1.0,
            ears: 1.0,
            tail: 1.0,
            fluff: 1.0,
            word: "MEOW!".into(),
            emoji: "🐸".into(),
            image_file: None,
            power: Power::None,
        }
    }
}

impl Style {
    /// All 18 built-in characters from brocketdesign/cat-cursor (12 standard + 6 superheroes).
    pub fn builtins() -> Vec<Style> {
        vec![
            Style::default(),
            Style {
                id: "marmalade".into(),
                name: "Marmalade".into(),
                pattern: Pattern::Tabby,
                fur: "F08C2E".into(),
                fur2: "B9531A".into(),
                eye: "FFFFFF".into(),
                pupil: "1A1210".into(),
                pupil_size: 0.84,
                inner: "F6B07A".into(),
                ..Default::default()
            },
            Style {
                id: "tuxedo".into(),
                name: "Tuxedo".into(),
                pattern: Pattern::Tuxedo,
                fur: "17181C".into(),
                fur2: "FBFAF6".into(),
                eye: "8CCB5E".into(),
                pupil: "0B0B0B".into(),
                pupil_size: 0.70,
                outline: "D9DCE3".into(),
                inner: "E9A7A7".into(),
                nose: true,
                accessory: Accessory::Bow,
                ..Default::default()
            },
            Style {
                id: "calico".into(),
                name: "Calico".into(),
                pattern: Pattern::Patches,
                fur: "FBF5EA".into(),
                fur2: "E58A3A".into(),
                eye: "5B9E6B".into(),
                pupil: "171310".into(),
                pupil_size: 0.74,
                outline: "C9BBA6".into(),
                inner: "F2B6AC".into(),
                nose: true,
                ..Default::default()
            },
            Style {
                id: "siamese".into(),
                name: "Siamese".into(),
                pattern: Pattern::Points,
                fur: "EFE2CC".into(),
                fur2: "4A382F".into(),
                eye: "6FB6E8".into(),
                pupil: "14202B".into(),
                pupil_size: 0.62,
                inner: "6B5145".into(),
                ..Default::default()
            },
            Style {
                id: "smoke".into(),
                name: "Smoke".into(),
                pattern: Pattern::Tabby,
                fur: "8E97A3".into(),
                fur2: "59626F".into(),
                eye: "F2D24B".into(),
                pupil: "15181C".into(),
                pupil_size: 0.66,
                inner: "C8A3A6".into(),
                nose: true,
                accessory: Accessory::Collar,
                chub: 1.1,
                ..Default::default()
            },
            Style {
                id: "fox".into(),
                name: "Fox".into(),
                animal: Animal::Fox,
                pattern: Pattern::Tuxedo,
                fur: "E2642B".into(),
                fur2: "FFF6EA".into(),
                eye: "2A1712".into(),
                pupil: "1A0E0A".into(),
                pupil_size: 0.90,
                eye_size: 0.85,
                inner: "3A2019".into(),
                nose: true,
                ears: 1.05,
                tail: 1.05,
                fluff: 2.6,
                word: "YIP!".into(),
                ..Default::default()
            },
            Style {
                id: "bunny".into(),
                name: "Bunny".into(),
                animal: Animal::Bunny,
                pattern: Pattern::Solid,
                fur: "FFF9F3".into(),
                fur2: "F3DCD3".into(),
                eye: "3A2B2B".into(),
                pupil: "241919".into(),
                pupil_size: 0.90,
                outline: "D9C6BF".into(),
                inner: "F6B8BE".into(),
                nose: true,
                accent: "F08CA0".into(),
                word: "SQUEAK!".into(),
                ..Default::default()
            },
            Style {
                id: "bear".into(),
                name: "Bear".into(),
                animal: Animal::Bear,
                pattern: Pattern::Solid,
                fur: "8A5A3A".into(),
                fur2: "D9B48C".into(),
                eye: "20130C".into(),
                pupil: "160C07".into(),
                pupil_size: 0.90,
                eye_size: 0.80,
                inner: "D9B48C".into(),
                nose: true,
                chub: 1.18,
                word: "ROAR!".into(),
                ..Default::default()
            },
            Style {
                id: "puppy".into(),
                name: "Puppy".into(),
                animal: Animal::Dog,
                pattern: Pattern::Patches,
                fur: "FFF4E2".into(),
                fur2: "A86A3D".into(),
                eye: "2A1B12".into(),
                pupil: "1B110B".into(),
                pupil_size: 0.90,
                outline: "CDB79C".into(),
                inner: "A86A3D".into(),
                nose: true,
                accessory: Accessory::Collar,
                accessory_color: "3E8EDE".into(),
                word: "WOOF!".into(),
                ..Default::default()
            },
            Style {
                id: "manitas".into(),
                name: "Manitas".into(),
                animal: Animal::Raccoon,
                pattern: Pattern::Solid,
                fur: "7D6E62".into(),
                fur2: "1E1B1A".into(),
                eye: "26201D".into(),
                pupil: "120E0C".into(),
                pupil_size: 0.90,
                eye_size: 0.88,
                outline: "F4F1EA".into(),
                inner: "F5F2EC".into(),
                nose: true,
                accent: "5A4E45".into(),
                chub: 1.38,
                head: 1.06,
                ears: 0.84,
                tail: 0.78,
                fluff: 2.55,
                word: "CHIRR!".into(),
                ..Default::default()
            },
            Style {
                id: "roky".into(),
                name: "Roky".into(),
                animal: Animal::Rock,
                pattern: Pattern::Solid,
                fur: "8C8E92".into(),
                fur2: "6A6D72".into(),
                eye: "FFFFFF".into(),
                pupil: "1A1A1A".into(),
                pupil_size: 0.72,
                eye_size: 0.96,
                outline: "F2F2EE".into(),
                inner: "B0B3B8".into(),
                nose: false,
                accent: "787B80".into(),
                chub: 1.15,
                head: 1.08,
                ears: 0.0,
                tail: 0.0,
                fluff: 1.0,
                word: "...".into(),
                ..Default::default()
            },
            Style {
                id: "mise".into(),
                name: "Mise".into(),
                animal: Animal::Rat,
                pattern: Pattern::Solid,
                fur: "9A8D82".into(),
                fur2: "7A6E64".into(),
                eye: "FFFFFF".into(),
                pupil: "111111".into(),
                pupil_size: 0.78,
                eye_size: 1.62,
                outline: "F4F2EE".into(),
                inner: "F2B5B8".into(),
                nose: true,
                accent: "E89CA2".into(),
                chub: 1.18,
                head: 1.16,
                ears: 1.02,
                tail: 1.25,
                fluff: 0.85,
                word: "SQUEAK!".into(),
                ..Default::default()
            },
            Style {
                id: "santa".into(),
                name: "Santa Paws".into(),
                fur: "050505".into(),
                accessory: Accessory::Santa,
                ..Default::default()
            },
            Style {
                id: "frog".into(),
                name: "Emoji".into(),
                animal: Animal::Picture,
                word: "RIBBIT!".into(),
                emoji: "🐸".into(),
                ..Default::default()
            },
            // 6 Superheroes
            Style {
                id: "voltpaw".into(),
                name: "Voltpaw".into(),
                animal: Animal::Cat,
                pattern: Pattern::Hood,
                fur: "FFD9A0".into(),
                fur2: "4B2A9B".into(),
                eye: "FFFFFF".into(),
                pupil: "1B1036".into(),
                pupil_size: 0.72,
                inner: "FFC83D".into(),
                nose: true,
                accent: "27C4F5".into(),
                accessory: Accessory::Cape,
                accessory_color: "FFC21F".into(),
                word: "ZAP!".into(),
                power: Power::Lightning,
                ..Default::default()
            },
            Style {
                id: "emberfox".into(),
                name: "Emberfox".into(),
                animal: Animal::Fox,
                pattern: Pattern::Suit,
                fur: "E2642B".into(),
                fur2: "2C2A33".into(),
                eye: "FFFFFF".into(),
                pupil: "1A0E0A".into(),
                pupil_size: 0.75,
                eye_size: 0.95,
                inner: "3A2019".into(),
                nose: true,
                accent: "FF7A1A".into(),
                accessory: Accessory::Cape,
                accessory_color: "E8352B".into(),
                ears: 1.05,
                tail: 1.05,
                fluff: 2.6,
                word: "FWOOSH!".into(),
                power: Power::Fire,
                ..Default::default()
            },
            Style {
                id: "frostbun".into(),
                name: "Frostbun".into(),
                animal: Animal::Bunny,
                pattern: Pattern::Suit,
                fur: "FFFFFF".into(),
                fur2: "3D8FD1".into(),
                eye: "FFFFFF".into(),
                pupil: "123A5E".into(),
                pupil_size: 0.78,
                outline: "D3E6F2".into(),
                inner: "A9DCF5".into(),
                nose: true,
                accent: "5BC4F0".into(),
                accessory: Accessory::Cape,
                accessory_color: "BFEAFB".into(),
                word: "BRRR!".into(),
                power: Power::Ice,
                ..Default::default()
            },
            Style {
                id: "bouldor".into(),
                name: "Bouldor".into(),
                animal: Animal::Bear,
                pattern: Pattern::Suit,
                fur: "A8704A".into(),
                fur2: "1F8A63".into(),
                eye: "FFFFFF".into(),
                pupil: "160C07".into(),
                pupil_size: 0.75,
                eye_size: 0.90,
                inner: "D9B48C".into(),
                nose: true,
                accent: "E0A03A".into(),
                accessory: Accessory::Cape,
                accessory_color: "E8702A".into(),
                chub: 1.24,
                word: "BOOM!".into(),
                power: Power::Quake,
                ..Default::default()
            },
            Style {
                id: "duskclaw".into(),
                name: "Duskclaw".into(),
                animal: Animal::Cat,
                pattern: Pattern::Hood,
                fur: "8D8797".into(),
                fur2: "1E1B2B".into(),
                eye: "7CF0B4".into(),
                pupil: "10131A".into(),
                pupil_size: 0.50,
                inner: "4A3F6B".into(),
                accent: "7A4FE0".into(),
                accessory: Accessory::Cape,
                accessory_color: "5038B0".into(),
                word: "POOF!".into(),
                power: Power::Shadow,
                ..Default::default()
            },
            Style {
                id: "novahound".into(),
                name: "Novahound".into(),
                animal: Animal::Dog,
                pattern: Pattern::Suit,
                fur: "FFF4E2".into(),
                fur2: "0F8B8D".into(),
                eye: "FFFFFF".into(),
                pupil: "1B110B".into(),
                pupil_size: 0.78,
                outline: "CDB79C".into(),
                inner: "A86A3D".into(),
                nose: true,
                accent: "FFC933".into(),
                accessory: Accessory::Cape,
                accessory_color: "F0569A".into(),
                word: "TA-DA!".into(),
                power: Power::Stars,
                ..Default::default()
            },
        ]
    }

    pub fn by_id(id: &str) -> Option<Style> {
        Self::builtins().into_iter().find(|s| s.id == id)
    }

    pub fn random(rng: &mut crate::math::Rng) -> Style {
        fn hsv_hex(h: f32, s: f32, v: f32) -> String {
            let h = (h % 1.0 + 1.0) % 1.0 * 6.0;
            let c = v * s;
            let x = c * (1.0 - (h % 2.0 - 1.0).abs());
            let m = v - c;
            let (r, g, b) = match h as i32 {
                0 => (c, x, 0.0),
                1 => (x, c, 0.0),
                2 => (0.0, c, x),
                3 => (0.0, x, c),
                4 => (x, 0.0, c),
                _ => (c, 0.0, x),
            };
            format!(
                "{:02X}{:02X}{:02X}",
                ((r + m).clamp(0.0, 1.0) * 255.0).round() as u8,
                ((g + m).clamp(0.0, 1.0) * 255.0).round() as u8,
                ((b + m).clamp(0.0, 1.0) * 255.0).round() as u8,
            )
        }
        const NAMES: &[&str] = &[
            "Biscuit", "Mochi", "Pepper", "Waffles", "Clover", "Pebble", "Noodle", "Mango",
            "Muffin", "Olive", "Cinnamon", "Sprout", "Pudding", "Toast", "Pickles", "Luna",
        ];
        const ANIMALS: &[Animal] = &[
            Animal::Cat,
            Animal::Cat,
            Animal::Cat,
            Animal::Fox,
            Animal::Bunny,
            Animal::Bear,
            Animal::Dog,
            Animal::Raccoon,
        ];
        const PATTERNS: &[Pattern] = &[
            Pattern::Solid,
            Pattern::Tabby,
            Pattern::Tuxedo,
            Pattern::Patches,
            Pattern::Points,
            Pattern::Spots,
        ];
        const ACCS: &[Accessory] = &[
            Accessory::None,
            Accessory::Collar,
            Accessory::Bow,
            Accessory::Santa,
            Accessory::Cape,
        ];

        let animal = ANIMALS[rng.usize(ANIMALS.len())];
        let word = match animal {
            Animal::Cat => "MEOW!",
            Animal::Fox => "YIP!",
            Animal::Bunny => "SQUEAK!",
            Animal::Bear => "ROAR!",
            Animal::Dog => "WOOF!",
            Animal::Picture => "HEY!",
            Animal::Raccoon => "CHIRR!",
            Animal::Rock => "...",
            Animal::Rat => "SQUEAK!",
        };
        let h = rng.f32();
        let dark = rng.bool();
        let eye = hsv_hex(h + 0.5, 0.65, 0.95);
        let id = format!("custom-{:08x}", (rng.next_u64() & 0xFFFF_FFFF) as u32);
        Style {
            id,
            name: NAMES[rng.usize(NAMES.len())].into(),
            animal,
            pattern: PATTERNS[rng.usize(PATTERNS.len())],
            fur: hsv_hex(
                h,
                rng.range_f32(0.15, 0.7),
                if dark {
                    rng.range_f32(0.1, 0.35)
                } else {
                    rng.range_f32(0.75, 1.0)
                },
            ),
            fur2: hsv_hex(
                h + rng.range_f32(-0.08, 0.08),
                rng.range_f32(0.2, 0.7),
                if dark {
                    rng.range_f32(0.6, 1.0)
                } else {
                    rng.range_f32(0.3, 0.6)
                },
            ),
            eye: eye.clone(),
            pupil: "101010".into(),
            pupil_size: rng.range_f32(0.6, 0.85),
            eye_size: 1.0,
            outline: "FAFAF7".into(),
            outline_width: 1.0,
            inner: hsv_hex(0.98, 0.3, 0.92),
            nose: rng.bool(),
            accent: eye,
            accessory: ACCS[rng.usize(ACCS.len())],
            accessory_color: hsv_hex(h + 0.35, 0.75, 0.85),
            chub: rng.range_f32(0.88, 1.22),
            head: rng.range_f32(0.9, 1.15),
            ears: rng.range_f32(0.8, 1.25),
            tail: rng.range_f32(0.7, 1.2),
            fluff: if matches!(animal, Animal::Fox | Animal::Raccoon) {
                2.4
            } else {
                rng.range_f32(0.9, 1.9)
            },
            word: word.into(),
            emoji: "🐸".into(),
            image_file: None,
            power: Power::None,
        }
    }
}
