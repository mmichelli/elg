//! A pretend checklist checker for trying the app and for tests: an item is
//! settled by a turn that has every one of the item's words in it.  Point the
//! app at it with NOTETAKER_CHECKER=/path/to/notetaker-checker-demo.
use std::io::{BufRead, Write};

fn main() {
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(q) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
        let turn = q["turn"].as_str().unwrap_or_default().to_lowercase();
        let settled: Vec<usize> = q["items"].as_array().into_iter().flatten().enumerate()
            .filter(|(_, item)| item.as_str().is_some_and(|i| i.to_lowercase().split_whitespace().all(|w| turn.contains(w))))
            .map(|(i, _)| i).collect();
        if writeln!(out, "{}", serde_json::json!({"id": q["id"], "settled": settled, "kind": null})).and_then(|_| out.flush()).is_err() { return }
    }
}
