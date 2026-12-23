use std::process::Command;

fn playerctl(args: &[&str]) -> Option<String> {
    let output = Command::new("playerctl").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub fn get_artist() -> String {
    playerctl(&["metadata", "artist"]).unwrap_or_default()
}

pub fn get_title() -> String {
    playerctl(&["metadata", "title"]).unwrap_or_default()
}

pub fn is_playing() -> bool {
    playerctl(&["status"]).is_some_and(|s| s == "Playing")
}
