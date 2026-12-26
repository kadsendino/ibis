use chrono::{Datelike, Local};

/// Shortens text to at most `max` characters, preferring a word boundary.
pub fn fit(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max).collect();
    let cut = match cut.rfind(' ') {
        Some(pos) if cut[..pos].chars().count() >= max * 2 / 3 => &cut[..pos],
        _ => cut.as_str(),
    };
    // no dangling separators like "Song -" or "Artist &"
    cut.trim_end_matches([' ', '-', '/', '&', ',', ':', ';', '+', '(', '"', '\'']).to_string()
}

/// Current date/time; `%a` is replaced by the configured weekday name.
pub fn clock_text(format: &str, weekdays: &[String; 7]) -> String {
    let now = Local::now();
    let day = &weekdays[now.weekday().num_days_from_monday() as usize];
    now.format(&format.replace("%a", day)).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_to_twenty() {
        assert_eq!(fit("Short", 20), "Short");
        assert_eq!(fit("Bohemian Rhapsody - Remastered 2011", 20), "Bohemian Rhapsody");
        assert_eq!(fit("Halo (Live) - \"Remix\"", 20), "Halo (Live)");
        assert_eq!(fit("Supercalifragilisticexpialidocious", 20), "Supercalifragilistic");
        assert!(fit("Die Ärzte und die Toten Hosen live", 20).chars().count() <= 20);
    }

    #[test]
    fn weekday_is_replaced() {
        let days = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"].map(String::from);
        assert!(days.contains(&clock_text("%a", &days)));
    }
}
