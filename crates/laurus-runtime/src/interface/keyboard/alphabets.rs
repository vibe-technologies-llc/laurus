use crate::speech::engine::EngineWords;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alphabet {
    Latin,
    Greek,
    Cyrillic,
    Arabic,
    Hebrew,
    Devanagari,
    Thai,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shifted {
    Capitals,
    AnotherPage(&'static [&'static str]),
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub rows: &'static [&'static str],
    pub shifted: Shifted,
}

const LATIN: Layout = Layout {
    rows: &["qwertyuiop", "asdfghjkl", "zxcvbnm"],
    shifted: Shifted::Capitals,
};

const GREEK: Layout = Layout {
    rows: &["ςερτυθιοπ", "ασδφγηξκλ", "ζχψωβνμ"],
    shifted: Shifted::Capitals,
};

const RUSSIAN: Layout = Layout {
    rows: &["йцукенгшщзхъ", "фывапролджэ", "ячсмитьбю"],
    shifted: Shifted::Capitals,
};

const UKRAINIAN: Layout = Layout {
    rows: &["йцукенгшщзхї", "фівапролджє", "ячсмитьбю"],
    shifted: Shifted::Capitals,
};

const ARABIC: Layout = Layout {
    rows: &["ضصثقفغعهخحجد", "شسيبلاتنمكط", "ئءؤرىةوزظذ"],
    shifted: Shifted::Nothing,
};

const PERSIAN: Layout = Layout {
    rows: &["ضصثقفغعهخحجچ", "شسیبلاتنمکگ", "ظطزرذدپو"],
    shifted: Shifted::Nothing,
};

const HEBREW: Layout = Layout {
    rows: &["קראטוןםפ", "שדגכעיחלךף", "זסבהנמצתץ"],
    shifted: Shifted::Nothing,
};

const DEVANAGARI: Layout = Layout {
    rows: &["ौैाीूबहगदजड़", "ोे्िुपरकतचट", "ंमनवलसयृ"],
    shifted: Shifted::AnotherPage(&["औऐआईऊभङघधझढञ", "ओएअइउफ\u{931}खथछठ", "ँण\u{929}\u{934}ळशषऋ"]),
};

const THAI: Layout = Layout {
    rows: &["ภถุึคตจขช", "ๆไำพะัีรนยบล", "ฟหกดเ้่าสวง", "ผปแอิืทมใฝ"],
    shifted: Shifted::AnotherPage(&["๓๔ู฿๕๖๗๘๙", "๐\"ฎฑธํ๊ณฯญฐ,", "ฤฆฏโฌ็๋ษศซ.", "()ฉฮฺ์?ฒฬฦ"]),
};

const MARKED: [(char, &str); 49] = [
    ('a', "àáâäãåæāăąảạằắẳẵặầấẩẫậ"),
    ('c', "çćč"),
    ('d', "ďđð"),
    ('e', "èéêëēęěẻẽẹềếểễệ"),
    ('g', "ğ"),
    ('i', "ìíîïīįıỉĩị"),
    ('l', "łľĺ"),
    ('n', "ñńň"),
    ('o', "òóôöõøœōőỏọồốổỗộơờớởỡợ"),
    ('r', "řŕ"),
    ('s', "ßśšșş"),
    ('t', "ťțţþ"),
    ('u', "ùúûüūůűųũủụưừứửữự"),
    ('y', "ýÿỳỷỹỵ"),
    ('z', "źżž"),
    ('α', "ά"),
    ('ε', "έ"),
    ('η', "ή"),
    ('ι', "ίϊΐ"),
    ('ο', "ό"),
    ('υ', "ύϋΰ"),
    ('ω', "ώ"),
    ('г', "ґ"),
    ('е', "ё"),
    ('у', "ў"),
    ('ь', "ъ"),
    ('ы', "і"),
    ('э', "є"),
    ('ъ', "ї"),
    ('і', "ы"),
    ('є', "э"),
    ('ї', "ъ"),
    ('ا', "أإآٱ"),
    ('ب', "پ"),
    ('ج', "چ"),
    ('ز', "ژ"),
    ('ف', "ڤ"),
    ('ك', "گک"),
    ('ک', "ك"),
    ('ه', "ةۀ"),
    ('و', "ؤ"),
    ('ي', "ئىی"),
    ('ی', "ئي"),
    ('ा', "ॉ"),
    ('आ', "ऑ"),
    ('ं', "ः"),
    ('า', "ๅ"),
    ('ข', "ฃ"),
    ('ค', "ฅ"),
];

impl Alphabet {
    pub const ALL: [Self; 7] = [
        Self::Latin,
        Self::Greek,
        Self::Cyrillic,
        Self::Arabic,
        Self::Hebrew,
        Self::Devanagari,
        Self::Thai,
    ];

    pub fn of(language: &str) -> Self {
        match primary(language) {
            "el" => Self::Greek,
            "be" | "bg" | "kk" | "ky" | "mk" | "mn" | "ru" | "sr" | "tg" | "uk" => Self::Cyrillic,
            "ar" | "ckb" | "fa" | "ps" | "sd" | "ug" | "ur" => Self::Arabic,
            "he" | "yi" => Self::Hebrew,
            "hi" | "mr" | "ne" => Self::Devanagari,
            "th" => Self::Thai,
            _ => Self::Latin,
        }
    }

    pub fn layout(self, language: Option<&str>) -> Layout {
        let spoken = language.map(primary);

        match self {
            Self::Latin => LATIN,
            Self::Greek => GREEK,
            Self::Cyrillic if spoken == Some("uk") => UKRAINIAN,
            Self::Cyrillic => RUSSIAN,
            Self::Arabic if spoken == Some("fa") => PERSIAN,
            Self::Arabic => ARABIC,
            Self::Hebrew => HEBREW,
            Self::Devanagari => DEVANAGARI,
            Self::Thai => THAI,
        }
    }

    pub const fn runs_left(self) -> bool {
        matches!(self, Self::Arabic | Self::Hebrew)
    }

    pub const fn sample(self) -> &'static str {
        match self {
            Self::Latin => "ABC",
            Self::Greek => "ΑΒΓ",
            Self::Cyrillic => "АБВ",
            Self::Arabic => "أبج",
            Self::Hebrew => "אבג",
            Self::Devanagari => "कखग",
            Self::Thai => "กขค",
        }
    }

    pub const fn named(self) -> EngineWords {
        EngineWords::by(match self {
            Self::Latin => "engine.keyboard.latin",
            Self::Greek => "engine.keyboard.greek",
            Self::Cyrillic => "engine.keyboard.cyrillic",
            Self::Arabic => "engine.keyboard.arabic",
            Self::Hebrew => "engine.keyboard.hebrew",
            Self::Devanagari => "engine.keyboard.devanagari",
            Self::Thai => "engine.keyboard.thai",
        })
    }

    pub fn can_be_shown(self, has_a_font_for: impl Fn(char) -> bool) -> bool {
        let layout = self.layout(None);
        let shifted = match layout.shifted {
            Shifted::AnotherPage(page) => page.to_vec(),
            Shifted::Capitals | Shifted::Nothing => Vec::new(),
        };

        layout
            .rows
            .iter()
            .chain(&shifted)
            .flat_map(|row| row.chars())
            .all(has_a_font_for)
    }

    pub fn round(first: Self, is_shown: impl Fn(Self) -> bool) -> Vec<Self> {
        let mut round = vec![first];

        round.extend(
            Self::ALL
                .into_iter()
                .filter(|alphabet| *alphabet != first && is_shown(*alphabet)),
        );

        round
    }
}

fn primary(language: &str) -> &str {
    language.split(['-', '_']).next().unwrap_or(language)
}

pub fn capital(letter: char) -> Option<char> {
    match letter {
        'ß' => Some('ẞ'),
        'ı' => Some('İ'),

        _ => {
            let mut capitals = letter.to_uppercase();

            let first = capitals.next()?;

            capitals.next().is_none().then_some(first)
        }
    }
}

pub fn marked(shown: char, shifted: Shifted, is_shifted: bool) -> Vec<char> {
    let is_capital = is_shifted && shifted == Shifted::Capitals;
    let plain = if is_capital {
        shown.to_lowercase().next().unwrap_or(shown)
    } else {
        shown
    };
    let forms = MARKED
        .iter()
        .find(|(of, _)| *of == plain)
        .map_or("", |(_, forms)| *forms)
        .chars();

    if is_capital {
        forms.filter_map(capital).collect()
    } else {
        forms.collect()
    }
}

#[cfg(test)]
mod tests;
