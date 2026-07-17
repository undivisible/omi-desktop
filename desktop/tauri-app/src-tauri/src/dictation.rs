pub fn type_text(text: &str) -> Result<(), String> {
    use enigo::{Direction, Enigo, Keyboard, Settings};

    let mut enigo =
        Enigo::new(&Settings::default()).map_err(|error| format!("Input unavailable: {error}"))?;

    let mut pending = String::new();
    for character in text.chars() {
        if character == '\n' {
            if !pending.is_empty() {
                enigo
                    .text(&pending)
                    .map_err(|error| format!("Type failed: {error}"))?;
                pending.clear();
            }
            enigo
                .key(enigo::Key::Return, Direction::Click)
                .map_err(|error| format!("Return failed: {error}"))?;
        } else {
            pending.push(character);
        }
    }
    if !pending.is_empty() {
        enigo
            .text(&pending)
            .map_err(|error| format!("Type failed: {error}"))?;
    }
    Ok(())
}
