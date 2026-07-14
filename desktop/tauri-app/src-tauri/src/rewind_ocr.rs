use apple_vision::{RecognitionLevel, TextRecognizer};
use std::path::Path;

pub fn recognize_frame_text(path: &Path) -> Result<Option<String>, String> {
    let recognizer = TextRecognizer::new()
        .with_recognition_level(RecognitionLevel::Fast)
        .with_language_correction(true);
    let observations = recognizer
        .recognize_in_path(path)
        .map_err(|error| error.to_string())?;
    Ok(normalize_ocr_text(
        observations
            .iter()
            .map(|observation| observation.text.as_str()),
    ))
}

fn normalize_ocr_text<'a>(lines: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let text = lines
        .into_iter()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::normalize_ocr_text;

    #[test]
    fn joins_recognized_lines_without_blank_observations() {
        assert_eq!(
            normalize_ocr_text(["  Omi  ", "", "Rewind "].into_iter()),
            Some("Omi\nRewind".to_string())
        );
    }
}
