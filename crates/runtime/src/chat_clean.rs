use crate::chat_stream::strip_think_blocks;

pub fn contains_stop_heading(text: &str) -> bool {
    const STOPS: &[&str] = &[
        "### Sources",
        "### Sources & Evidence",
        "### Evidence",
        "\nSources:",
        "[Source:",
    ];
    STOPS.iter().any(|s| text.contains(s))
}

pub fn clean_model_answer(raw: &str) -> String {
    let mut cleaned = strip_think_blocks(raw);
    for stop in &[
        "### Sources",
        "### Sources & Evidence",
        "### Evidence",
        "Sources & Evidence:",
        "Sources:",
    ] {
        if let Some(pos) = cleaned.find(stop) {
            cleaned.truncate(pos);
        }
    }

    let filtered: Vec<&str> = cleaned
        .lines()
        .filter(|line| {
            let t = line.trim();
            !t.starts_with("[Source:")
                && !t.starts_with("[Evidence")
                && !t.starts_with("Evidence:")
                && !t.starts_with(
                    "FounderOS, a private company intelligence assistant, provides evidence-based",
                )
        })
        .collect();
    filtered.join("\n").trim().to_string()
}
