//! A pretend checker for trying the app and for tests: a turn is about an item
//! when it has every one of the item's words in it, and asks a question it was
//! told when it has every longer word of one of its wordings.  Asked for a
//! list, it gives the questions that share a longer word with what was said.  Point the app
//! at it with ELG_CHECKER=/path/to/elg-checker-demo.
use serde_json::{json, Value};
use std::io::{BufRead, Write};

fn words(v: &Value) -> Vec<String> {
    v.as_str().unwrap_or_default().to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

fn main() {
    let mut out = std::io::stdout();
    let mut questions: Vec<Value> = vec![];
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(q) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(told) = q["questions"].as_array() { questions = told.clone(); continue }
        // Asked for a list: every question that shares a longer word with what was said, in the folder's order.
        if let Some(said) = q["find"].as_array() {
            let said: Vec<String> = said.iter().flat_map(words).collect();
            let fits = |wordings: &Value| wordings.as_array().into_iter().flatten().flat_map(words).any(|w| w.chars().count() > 3 && said.contains(&w));
            let found: Vec<usize> = questions.iter().enumerate().filter(|(_, w)| fits(w)).map(|(i, _)| i).take(3).collect();
            if writeln!(out, "{}", json!({"id": q["id"], "found": found})).and_then(|_| out.flush()).is_err() { return }
            continue;
        }
        let turn = q["turn"].as_str().unwrap_or_default().to_lowercase();
        let has = |words: Vec<String>| !words.is_empty() && words.iter().all(|w| turn.contains(w.as_str()));
        let about: Vec<usize> = q["items"].as_array().into_iter().flatten().enumerate().filter(|(_, item)| has(words(item))).map(|(i, _)| i).collect();
        let asks = turn.trim_end().ends_with('?');
        let asked = |wordings: &Value| wordings.as_array().into_iter().flatten().any(|w| has(words(w).into_iter().filter(|w| w.chars().count() > 3).collect()));
        let answer = if asks { questions.iter().position(asked) } else { None };
        let kind = if asks { json!("question") } else { Value::Null };
        if writeln!(out, "{}", json!({"id": q["id"], "about": about, "kind": kind, "answer": answer})).and_then(|_| out.flush()).is_err() { return }
    }
}
