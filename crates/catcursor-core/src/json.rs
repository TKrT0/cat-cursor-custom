use crate::style::{Accessory, Animal, Pattern, Power, Style};

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub fn style_to_json(s: &Style) -> String {
    let animal = match s.animal {
        Animal::Cat => "cat",
        Animal::Fox => "fox",
        Animal::Bunny => "bunny",
        Animal::Bear => "bear",
        Animal::Dog => "dog",
        Animal::Picture => "picture",
        Animal::Raccoon => "raccoon",
        Animal::Rock => "rock",
        Animal::Rat => "rat",
    };
    let accessory = match s.accessory {
        Accessory::None => "none",
        Accessory::Collar => "collar",
        Accessory::Bow => "bow",
        Accessory::Santa => "santa",
        Accessory::Cape => "cape",
    };
    let hero = match s.power {
        Power::None => "null",
        Power::Lightning => "\"lightning\"",
        Power::Fire => "\"fire\"",
        Power::Ice => "\"ice\"",
        Power::Quake => "\"quake\"",
        Power::Shadow => "\"shadow\"",
        Power::Stars => "\"stars\"",
    };
    let img = match &s.image_file {
        Some(f) if !f.is_empty() => format!("\"{}\"", escape_json(f)),
        _ => "null".to_string(),
    };
    format!(
        concat!(
            "{{",
            "\"id\":\"{}\",\"name\":\"{}\",\"animal\":\"{}\",\"pattern\":{},",
            "\"fur\":\"{}\",\"fur2\":\"{}\",\"eye\":\"{}\",\"pupil\":\"{}\",",
            "\"pupilSize\":{:.4},\"eyeSize\":{:.4},\"outline\":\"{}\",\"outlineWidth\":{:.4},",
            "\"inner\":\"{}\",\"nose\":{},\"accent\":\"{}\",\"accessory\":\"{}\",",
            "\"accessoryColor\":\"{}\",\"chub\":{:.4},\"head\":{:.4},\"ears\":{:.4},",
            "\"tail\":{:.4},\"fluff\":{:.4},\"word\":\"{}\",\"emoji\":\"{}\",",
            "\"imageFile\":{},\"hero\":{}",
            "}}"
        ),
        escape_json(&s.id),
        escape_json(&s.name),
        animal,
        s.pattern as u32,
        escape_json(&s.fur),
        escape_json(&s.fur2),
        escape_json(&s.eye),
        escape_json(&s.pupil),
        s.pupil_size,
        s.eye_size,
        escape_json(&s.outline),
        s.outline_width,
        escape_json(&s.inner),
        if s.nose { "true" } else { "false" },
        escape_json(&s.accent),
        accessory,
        escape_json(&s.accessory_color),
        s.chub,
        s.head,
        s.ears,
        s.tail,
        s.fluff,
        escape_json(&s.word),
        escape_json(&s.emoji),
        img,
        hero,
    )
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
enum JVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JVal>),
    Obj(Vec<(String, JVal)>),
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            bytes: s.as_bytes(),
            pos: 0,
        }
    }

    fn ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse_val(&mut self) -> Option<JVal> {
        match self.peek()? {
            b'{' => self.parse_obj(),
            b'[' => self.parse_arr(),
            b'"' => self.parse_str().map(JVal::Str),
            b't' => {
                if self.bytes[self.pos..].starts_with(b"true") {
                    self.pos += 4;
                    Some(JVal::Bool(true))
                } else {
                    None
                }
            }
            b'f' => {
                if self.bytes[self.pos..].starts_with(b"false") {
                    self.pos += 5;
                    Some(JVal::Bool(false))
                } else {
                    None
                }
            }
            b'n' => {
                if self.bytes[self.pos..].starts_with(b"null") {
                    self.pos += 4;
                    Some(JVal::Null)
                } else {
                    None
                }
            }
            b'-' | b'0'..=b'9' => self.parse_num().map(JVal::Num),
            _ => None,
        }
    }

    fn parse_str(&mut self) -> Option<String> {
        self.ws();
        if self.bytes.get(self.pos) != Some(&b'"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Some(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self.bytes.get(self.pos)?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'u' => {
                        let hex = std::str::from_utf8(self.bytes.get(self.pos..self.pos + 4)?).ok()?;
                        let code = u16::from_str_radix(hex, 16).ok()?;
                        self.pos += 4;
                        if (0xD800..=0xDBFF).contains(&code)
                            && self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u")
                        {
                            let hex2 = std::str::from_utf8(self.bytes.get(self.pos + 2..self.pos + 6)?).ok()?;
                            let low = u16::from_str_radix(hex2, 16).ok()?;
                            self.pos += 6;
                            let cp = 0x10000 + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                            if let Some(c) = char::from_u32(cp) {
                                out.push(c);
                            }
                        } else if let Some(c) = char::from_u32(code as u32) {
                            out.push(c);
                        }
                    }
                    _ => return None,
                }
            } else {
                // Consume UTF-8 char directly
                let rest = std::str::from_utf8(&self.bytes[self.pos..]).ok()?;
                let ch = rest.chars().next()?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        None
    }

    fn parse_num(&mut self) -> Option<f64> {
        self.ws();
        let start = self.pos;
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
        {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        s.parse::<f64>().ok()
    }

    fn parse_arr(&mut self) -> Option<JVal> {
        self.pos += 1;
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(JVal::Arr(items));
        }
        loop {
            items.push(self.parse_val()?);
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(JVal::Arr(items));
                }
                _ => return None,
            }
        }
    }

    fn parse_obj(&mut self) -> Option<JVal> {
        self.pos += 1;
        let mut pairs = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(JVal::Obj(pairs));
        }
        loop {
            let k = self.parse_str()?;
            if self.peek() != Some(b':') {
                return None;
            }
            self.pos += 1;
            let v = self.parse_val()?;
            pairs.push((k, v));
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(JVal::Obj(pairs));
                }
                _ => return None,
            }
        }
    }
}

pub fn style_from_json(json: &str) -> Option<Style> {
    let mut p = Parser::new(json);
    let JVal::Obj(pairs) = p.parse_val()? else {
        return None;
    };
    let mut s = Style::default();
    for (k, v) in pairs {
        match (k.as_str(), v) {
            ("id", JVal::Str(x)) => s.id = x,
            ("name", JVal::Str(x)) => s.name = x,
            ("animal", JVal::Str(x)) => {
                s.animal = match x.as_str() {
                    "cat" => Animal::Cat,
                    "fox" => Animal::Fox,
                    "bunny" => Animal::Bunny,
                    "bear" => Animal::Bear,
                    "dog" => Animal::Dog,
                    "picture" => Animal::Picture,
                    "raccoon" => Animal::Raccoon,
                    "rock" => Animal::Rock,
                    "rat" => Animal::Rat,
                    _ => Animal::Cat,
                };
            }
            ("pattern", JVal::Num(n)) => {
                s.pattern = match n.round() as u32 {
                    1 => Pattern::Tabby,
                    2 => Pattern::Tuxedo,
                    3 => Pattern::Patches,
                    4 => Pattern::Points,
                    5 => Pattern::Spots,
                    6 => Pattern::Suit,
                    7 => Pattern::Hood,
                    _ => Pattern::Solid,
                };
            }
            ("fur", JVal::Str(x)) => s.fur = x,
            ("fur2", JVal::Str(x)) => s.fur2 = x,
            ("eye", JVal::Str(x)) => s.eye = x,
            ("pupil", JVal::Str(x)) => s.pupil = x,
            ("pupilSize", JVal::Num(n)) => s.pupil_size = n as f32,
            ("eyeSize", JVal::Num(n)) => s.eye_size = n as f32,
            ("outline", JVal::Str(x)) => s.outline = x,
            ("outlineWidth", JVal::Num(n)) => s.outline_width = n as f32,
            ("inner", JVal::Str(x)) => s.inner = x,
            ("nose", JVal::Bool(b)) => s.nose = b,
            ("accent", JVal::Str(x)) => s.accent = x,
            ("accessory", JVal::Str(x)) => {
                s.accessory = match x.as_str() {
                    "collar" => Accessory::Collar,
                    "bow" => Accessory::Bow,
                    "santa" => Accessory::Santa,
                    "cape" => Accessory::Cape,
                    _ => Accessory::None,
                };
            }
            ("accessoryColor", JVal::Str(x)) => s.accessory_color = x,
            ("chub", JVal::Num(n)) => s.chub = n as f32,
            ("head", JVal::Num(n)) => s.head = n as f32,
            ("ears", JVal::Num(n)) => s.ears = n as f32,
            ("tail", JVal::Num(n)) => s.tail = n as f32,
            ("fluff", JVal::Num(n)) => s.fluff = n as f32,
            ("word", JVal::Str(x)) => s.word = x,
            ("emoji", JVal::Str(x)) => s.emoji = x,
            ("imageFile", JVal::Str(x)) => s.image_file = if x.is_empty() { None } else { Some(x) },
            ("imageFile", JVal::Null) => s.image_file = None,
            ("hero" | "power", JVal::Str(x)) => {
                s.power = match x.as_str() {
                    "lightning" => Power::Lightning,
                    "fire" => Power::Fire,
                    "ice" => Power::Ice,
                    "quake" => Power::Quake,
                    "shadow" => Power::Shadow,
                    "stars" => Power::Stars,
                    _ => Power::None,
                };
            }
            ("hero" | "power", JVal::Null) => s.power = Power::None,
            _ => {}
        }
    }
    Some(s)
}
