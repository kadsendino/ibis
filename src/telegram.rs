//! Building IBIS telegrams (VDV 300).
//!
//! A telegram is 7-bit ASCII, terminated by CR and a check byte:
//! XOR of all bytes including CR, starting with 0x7F.

/// Reduces any text to characters the display can actually show.
///
/// The display uses the German 7-bit charset (DIN 66003 / ISO 646-DE). It has
/// ä ö ü Ä Ö Ü ß and §, but those take the places of `[ \\ ] { | } ~` and `@`,
/// so the brackets etc. cannot be shown and are replaced by look-alikes.
/// Accented letters are simplified (é → e), typographic signs become their
/// plain form (– → -, “ → "), everything else (emoji, CJK, …) is dropped.
/// The result only contains displayable characters (umlauts kept as umlauts).
pub fn sanitize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let rep: &str = match c {
            // displayable as they are
            'ä' | 'ö' | 'ü' | 'Ä' | 'Ö' | 'Ü' | 'ß' | '§' => {
                out.push(c);
                continue;
            }
            // ASCII signs that are umlauts on the display
            '[' | '{' => "(",
            ']' | '}' => ")",
            '|' | '\\' => "/",
            '~' => "-",
            '@' => "at",
            // plain printable ASCII
            c if (' '..='~').contains(&c) => {
                out.push(c);
                continue;
            }
            // whitespace and dashes
            '\t' | '\n' | '\r' | '\u{a0}' | '\u{2002}'..='\u{200a}' | '\u{202f}' => " ",
            '‐' | '‑' | '‒' | '–' | '—' | '―' | '−' => "-",
            // quotes and punctuation
            '‘' | '’' | '‚' | '‛' | '′' | '´' | '`' => "'",
            '“' | '”' | '„' | '‟' | '″' | '«' | '»' => "\"",
            '‹' => "<",
            '›' => ">",
            '…' => "...",
            '•' | '·' => "-",
            '×' => "x",
            '÷' => "/",
            '°' => " Grad",
            '€' => "EUR",
            '£' => "GBP",
            '©' => "(c)",
            '®' => "(R)",
            '™' => "TM",
            '½' => "1/2",
            '¼' => "1/4",
            '¾' => "3/4",
            // accented and special letters
            'à' | 'á' | 'â' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => "a",
            'À' | 'Á' | 'Â' | 'Ã' | 'Å' | 'Ā' | 'Ă' | 'Ą' => "A",
            'æ' => "ae",
            'Æ' => "Ae",
            'ç' | 'ć' | 'č' | 'ĉ' => "c",
            'Ç' | 'Ć' | 'Č' | 'Ĉ' => "C",
            'ď' | 'đ' | 'ð' => "d",
            'Ď' | 'Đ' | 'Ð' => "D",
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
            'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ė' | 'Ę' | 'Ě' => "E",
            'ğ' | 'ĝ' => "g",
            'Ğ' | 'Ĝ' => "G",
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => "i",
            'Ì' | 'Í' | 'Î' | 'Ï' | 'Ī' | 'Į' | 'İ' => "I",
            'ł' | 'ľ' | 'ĺ' => "l",
            'Ł' | 'Ľ' | 'Ĺ' => "L",
            'ñ' | 'ń' | 'ň' => "n",
            'Ñ' | 'Ń' | 'Ň' => "N",
            'ò' | 'ó' | 'ô' | 'õ' | 'ō' | 'ő' => "o",
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ō' | 'Ő' => "O",
            'ø' => "oe",
            'Ø' => "Oe",
            'œ' => "oe",
            'Œ' => "Oe",
            'ř' | 'ŕ' => "r",
            'Ř' | 'Ŕ' => "R",
            'ś' | 'š' | 'ş' | 'ș' => "s",
            'Ś' | 'Š' | 'Ş' | 'Ș' => "S",
            'ť' | 'ţ' | 'ț' => "t",
            'Ť' | 'Ţ' | 'Ț' => "T",
            'þ' => "th",
            'Þ' => "Th",
            'ù' | 'ú' | 'û' | 'ū' | 'ů' | 'ű' | 'ų' => "u",
            'Ù' | 'Ú' | 'Û' | 'Ū' | 'Ů' | 'Ű' | 'Ų' => "U",
            'ý' | 'ÿ' => "y",
            'Ý' | 'Ÿ' => "Y",
            'ź' | 'ż' | 'ž' => "z",
            'Ź' | 'Ż' | 'Ž' => "Z",
            // anything else cannot be shown
            _ => "",
        };
        out.push_str(rep);
    }
    // collapse the gaps left by dropped characters
    let mut collapsed = String::with_capacity(out.len());
    for word in out.split(' ').filter(|w| !w.is_empty()) {
        if !collapsed.is_empty() {
            collapsed.push(' ');
        }
        collapsed.push_str(word);
    }
    collapsed
}

/// Converts displayable text (see [`sanitize`]) to the 7-bit code the display expects.
fn encode_text(text: &str) -> String {
    sanitize(text)
        .chars()
        .map(|c| match c {
            'ä' => '{',
            'ö' => '|',
            'ü' => '}',
            'Ä' => '[',
            'Ö' => '\\',
            'Ü' => ']',
            'ß' => '~',
            '§' => '@',
            c => c,
        })
        .collect()
}

/// Inner display text (DS003c, `zI`): blocks of 4 characters, at most 15 blocks.
pub fn inner_text(text: &str) -> String {
    let t = encode_text(text);
    let len = t.chars().count();
    let blocks = len.div_ceil(4).clamp(1, 15);
    let mut body: String = t.chars().take(blocks * 4).collect();
    while body.chars().count() < blocks * 4 {
        body.push(' ');
    }
    format!("zI{:X}{}", blocks, body)
}

/// Frames a telegram: content + CR + check byte.
pub fn frame(telegram: &str) -> Vec<u8> {
    let mut data: Vec<u8> = telegram.bytes().map(|b| b & 0x7F).collect();
    data.push(b'\r');
    let check = data.iter().fold(0x7Fu8, |acc, b| acc ^ b);
    data.push(check);
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn umlauts_and_padding() {
        assert_eq!(inner_text("Müllerstraße"), "zI3M}llerstra~e");
        assert_eq!(inner_text("Hi"), "zI1Hi  ");
    }

    #[test]
    fn only_displayable_characters() {
        assert_eq!(sanitize("Beyoncé – Halo [Live] 🎵"), "Beyonce - Halo (Live)");
        assert_eq!(sanitize("Sigur Rós | Ágætis byrjun"), "Sigur Ros / Agaetis byrjun");
        assert_eq!(sanitize("“Don’t Stop Me Now”…"), "\"Don't Stop Me Now\"...");
        assert_eq!(sanitize("mail@me ~ 5° {x}"), "mailatme - 5 Grad (x)");
        assert_eq!(sanitize("東京 Tokyo"), "Tokyo");
        assert_eq!(sanitize("Die Ärzte §1"), "Die Ärzte §1");
        // nothing that would turn into an umlaut on the display survives
        for c in sanitize("[]{}|\\~@ äöü").chars() {
            assert!(c == ' ' || !"[]{}|\\~@".contains(c) || "äöü".contains(c), "{c}");
        }
    }

    #[test]
    fn encoded_text_is_seven_bit() {
        let t = inner_text("Motörhead – Ace of Spades ♠ 🤘");
        assert!(t.bytes().all(|b| (32..127).contains(&b)), "{t}");
        assert_eq!(t, "zI7Mot|rhead - Ace of Spades   ");
    }

    #[test]
    fn check_byte_matches_python_version() {
        assert_eq!(frame("l100"), vec![0x6c, 0x31, 0x30, 0x30, 0x0d, 0x2f]);
        let f = frame(&inner_text("S+U Alexanderplatz"));
        assert_eq!(*f.last().unwrap(), 0x46);
    }
}
