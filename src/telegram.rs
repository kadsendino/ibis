//! Building IBIS telegrams (VDV 300).
//!
//! A telegram is 7-bit ASCII, terminated by CR and a check byte:
//! XOR of all bytes including CR, starting with 0x7F.

/// Converts text to the German 7-bit charset (ISO 646-DE) used by IBIS.
/// Note: in this charset `[ \ ] { | } ~` ARE the umlauts, so they cannot be
/// shown as brackets etc. Characters outside ASCII 32..126 become '?'.
pub fn encode_text(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'ä' => '{',
            'ö' => '|',
            'ü' => '}',
            'Ä' => '[',
            'Ö' => '\\',
            'Ü' => ']',
            'ß' => '~',
            c if (' '..='~').contains(&c) => c,
            _ => '?',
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
    fn check_byte_matches_python_version() {
        assert_eq!(frame("l100"), vec![0x6c, 0x31, 0x30, 0x30, 0x0d, 0x2f]);
        let f = frame(&inner_text("S+U Alexanderplatz"));
        assert_eq!(*f.last().unwrap(), 0x46);
    }
}
