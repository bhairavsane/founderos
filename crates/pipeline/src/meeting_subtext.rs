use founderos_domain::SubtextAdvisory;

const HEDGE_LEXICON: &[&str] = &[
    "potentially", "might", "maybe", "try to", "circle back",
    "ideally", "in theory", "we'll see", "not sure", "kind of", "sort of",
];

const TURN_LATENCY_ADVISORY_MS: u32 = 1800;
const ENERGY_DROP_RATIO_MAX: f32 = 0.65;
const MONOLOGUE_NUDGE_SECS: f64 = 120.0;

pub fn collect_hedge_phrases(transcript: &str) -> Vec<String> {
    let low = transcript.to_ascii_lowercase();
    HEDGE_LEXICON
        .iter()
        .filter(|&&h| low.contains(h))
        .map(|&h| h.to_string())
        .collect()
}

/// Returns a soft, non-decisive advisory when pause, vocal energy drop, or hedge cues appear.
/// Never claims certainty about human intent; suggests checking alignment.
pub fn analyze_turn_advisory(
    turn_latency_ms: Option<u32>,
    rms_energy_ratio: Option<f32>,
    transcript: &str,
) -> Option<SubtextAdvisory> {
    let hedges = collect_hedge_phrases(transcript);
    let slow_turn = turn_latency_ms.is_some_and(|ms| ms >= TURN_LATENCY_ADVISORY_MS);
    let softer_tone = rms_energy_ratio.is_some_and(|r| r > 0.0 && r <= ENERGY_DROP_RATIO_MAX);

    let signal_count = usize::from(slow_turn) + usize::from(softer_tone) + usize::from(!hedges.is_empty());
    if signal_count < 2 && hedges.len() < 2 {
        return None;
    }

    let mut cues = Vec::new();
    if slow_turn {
        cues.push("noticeable pause before replying");
    }
    if softer_tone {
        cues.push("softer vocal energy");
    }
    if !hedges.is_empty() {
        cues.push("tentative phrasing");
    }

    Some(SubtextAdvisory {
        advisory_tag: "Check alignment?".to_string(),
        recommendation: format!(
            "Observed {} — consider a brief check-in to confirm whether this is firm or exploratory (advisory only).",
            cues.join(", ")
        ),
        turn_latency_ms,
        rms_energy_ratio,
        hedge_phrases: hedges,
    })
}

pub fn check_monologue_nudge(continuous_you_secs: f64) -> Option<String> {
    if continuous_you_secs >= MONOLOGUE_NUDGE_SECS {
        Some(format!(
            "You've been speaking continuously for {:.0}s — consider pausing for a quick check-in.",
            continuous_you_secs
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_soft_advisory_without_decisive_verdict() {
        let adv = analyze_turn_advisory(Some(2200), Some(0.58), "Sure, we could potentially try Friday.")
            .expect("expected soft advisory");
        assert_eq!(adv.advisory_tag, "Check alignment?");
        assert!(adv.recommendation.contains("advisory only"));
        assert!(!adv.recommendation.to_ascii_lowercase().contains("fake yes"));
        assert!(!adv.recommendation.to_ascii_lowercase().contains("meant no"));
    }

    #[test]
    fn skips_advisory_on_clear_firm_turn_and_nudges_monologue() {
        assert!(analyze_turn_advisory(Some(420), Some(0.95), "Yes, confirmed for Friday.").is_none());
        assert!(check_monologue_nudge(95.0).is_none());
        assert!(check_monologue_nudge(125.0).is_some());
    }
}
