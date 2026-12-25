//! The summariser.  It does not write anything of its own: it picks the
//! lines of the transcript that carry the most of what the meeting was
//! about, and quotes them.  So a summary can only ever say what was said
//! (the spec's EnhancementGrounded), it needs no model, and it is instant.
//!
//! How it picks: each line is compared with every other line by the words
//! they share, weighted so that rare words count more than common ones.  A
//! line that overlaps with many others is central to the conversation.  The
//! most central lines are taken, skipping any that mostly repeat one already
//! taken, and are shown in the order they were said.
use crate::meeting::{Kind, Meeting};
use std::collections::HashMap;

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2).map(str::to_lowercase).collect()
}

fn cosine(a: &HashMap<&str, f32>, b: &HashMap<&str, f32>) -> f32 {
    let dot: f32 = a.iter().filter_map(|(w, x)| b.get(w).map(|y| x * y)).sum();
    let norm = |v: &HashMap<&str, f32>| v.values().map(|x| x * x).sum::<f32>().sqrt();
    let n = norm(a) * norm(b);
    if n == 0.0 { 0.0 } else { dot / n }
}

/// Indexes of the segments that make up the summary, in meeting order.
/// Dropped lines and lines already listed as a decision, action item or
/// question are left out.
pub fn key_points(m: &Meeting) -> Vec<usize> { key_points_upto(m, m.segments.len()) }

/// The same, looking only at the first `upto` segments: the summary asked
/// for while the meeting is still going.
pub fn key_points_upto(m: &Meeting, upto: usize) -> Vec<usize> {
    let lines: Vec<(usize, Vec<String>)> = m.segments.iter().enumerate().take(upto)
        .filter(|(_, s)| s.keep && s.kind == Kind::Other)
        .map(|(i, s)| (i, words(&s.text))).filter(|(_, w)| w.len() >= 5).collect();
    if lines.len() < 4 { return vec![] }                       // too short to need a summary
    let mut seen_in: HashMap<&str, f32> = HashMap::new();
    for (_, w) in &lines {
        let mut uniq: Vec<&str> = w.iter().map(String::as_str).collect();
        uniq.sort_unstable(); uniq.dedup();
        for u in uniq { *seen_in.entry(u).or_default() += 1.0 }
    }
    let n = lines.len() as f32;
    let vectors: Vec<HashMap<&str, f32>> = lines.iter().map(|(_, w)| {
        let mut v: HashMap<&str, f32> = HashMap::new();
        for x in w { *v.entry(x.as_str()).or_default() += (n / seen_in[x.as_str()]).ln() + 0.1 }
        v
    }).collect();
    let mut ranked: Vec<(f32, usize)> = (0..lines.len()).map(|a| {
        ((0..lines.len()).filter(|&b| b != a).map(|b| cosine(&vectors[a], &vectors[b])).sum::<f32>(), a)
    }).collect();
    ranked.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
    let want = (lines.len() / 6).clamp(3, 7);
    let mut picked: Vec<usize> = vec![];
    for (_, a) in ranked {
        if picked.len() == want { break }
        if picked.iter().all(|&p| cosine(&vectors[a], &vectors[p]) < 0.6) { picked.push(a) }
    }
    picked.sort_unstable();
    picked.into_iter().map(|a| lines[a].0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meeting::{Channel, Phase, Segment};

    fn meeting(lines: &[&str]) -> Meeting {
        Meeting { phase: Phase::Stopped, title: String::new(), date: String::new(), notes: String::new(), loaded_from: vec![], carried: String::new(), saving_as: String::new(), elapsed: 0.0, voices: Default::default(), names: Default::default(), people: vec![], user_boxes: vec![], ticks: Default::default(), waiting: vec![], captured: 0, offered: vec![], pauses: vec![], stopped_at: String::new(), listened: false, answered: 0, flushing: vec![], unheard: vec![], in_room: false,
            segments: lines.iter().enumerate().map(|(i, t)| Segment { at: i as f32, chan: Channel::System, speaker: "Speaker 1".into(),
                fixed: false, text: t.to_string(), kind: Kind::Other, keep: true, lang: String::new() }).collect() }
    }

    #[test]
    fn picks_the_lines_the_meeting_was_about_and_only_real_ones() {
        let mut m = meeting(&[
            "Good morning everyone, how was the weekend for you all",
            "The pricing page needs the new enterprise tier before launch",
            "I had a lovely walk by the lake with the dog",
            "Customers keep asking about the enterprise tier pricing and the launch date",
            "The launch of the new pricing page is planned for December",
            "Can somebody share the screen please, thanks a lot",
            "Enterprise customers want annual pricing on the new page at launch",
            "Okay that is everything from my side for today then",
        ]);
        let picked = key_points(&m);
        assert_eq!(picked.len(), 3);
        assert!(picked.windows(2).all(|w| w[0] < w[1]));
        assert!(picked.iter().all(|&i| m.segments[i].text.to_lowercase().contains("pricing")), "{picked:?}");
        // Dropped lines and lines already listed elsewhere never appear.
        m.segments[picked[0]].keep = false;
        m.segments[picked[1]].kind = Kind::Decision;
        let again = key_points(&m);
        assert!(!again.contains(&picked[0]) && !again.contains(&picked[1]));
        assert!(key_points(&meeting(&["just one line that is long enough to count"])).is_empty());
    }
}
