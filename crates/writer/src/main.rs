//! Writes the notes of a meeting with a small language model, on this computer.
//!
//!   notetaker-writer MODEL_DIR < request > notes
//!
//! The request is plain text: what to write, then the meeting (the user's own
//! notes and the transcript).  The notes come out on standard output as they
//! are written, so the app can show them growing.  MODEL_DIR holds one .gguf
//! file and its tokenizer.json.  Nothing is read from or sent to a network;
//! the program ends when the notes are written, giving its memory back.
use candle_core::{quantized::gguf_file, Device, Tensor};
use candle_transformers::generation::{LogitsProcessor, Sampling};
use candle_transformers::models::{quantized_lfm2, quantized_qwen3};
use std::io::{Read, Write};

const SYSTEM: &str = "You are an expert meeting analyst. Analyze the transcript carefully and provide clear, accurate information based on the content.";
/// The longest notes, in tokens (about 900 words).
const LONGEST: usize = 1200;
/// The prompt is read in pieces, so memory does not grow with the square of the meeting's length.
const PIECE: usize = 256;

enum Model { Lfm2(quantized_lfm2::ModelWeights), Qwen3(quantized_qwen3::ModelWeights) }

impl Model {
    fn forward(&mut self, tokens: &[u32], at: usize) -> candle_core::Result<Tensor> {
        let x = Tensor::new(tokens, &Device::Cpu)?.unsqueeze(0)?;
        match self { Model::Lfm2(m) => m.forward(&x, at), Model::Qwen3(m) => m.forward(&x, at) }?.squeeze(0)
    }
}

fn main() {
    if let Err(e) = run() { eprintln!("notetaker-writer: {e}"); std::process::exit(1) }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).ok_or("usage: notetaker-writer MODEL_DIR < request")?);
    let gguf = std::fs::read_dir(&dir)?.filter_map(|e| e.ok().map(|e| e.path())).find(|p| p.extension().is_some_and(|x| x == "gguf"))
        .ok_or("no .gguf model in the folder")?;
    let mut request = String::new();
    std::io::stdin().read_to_string(&mut request)?;
    let request = request.trim();

    let mut file = std::fs::File::open(&gguf)?;
    let content = gguf_file::Content::read(&mut file)?;
    let architecture = content.metadata.get("general.architecture").and_then(|v| v.to_string().ok()).cloned().unwrap_or_default();
    let window = content.metadata.get(&format!("{architecture}.context_length")).and_then(|v| v.to_u32().ok()).map_or(8192, |v| v as usize);
    let (mut model, prompt) = match architecture.as_str() {
        "lfm2" => (Model::Lfm2(quantized_lfm2::ModelWeights::from_gguf(content, &mut file, &Device::Cpu)?),
            format!("<|startoftext|><|im_start|>system\n{SYSTEM}<|im_end|>\n<|im_start|>user\n{request}<|im_end|>\n<|im_start|>assistant\n")),
        "qwen3" => (Model::Qwen3(quantized_qwen3::ModelWeights::from_gguf(content, &mut file, &Device::Cpu)?),
            format!("<|im_start|>system\n{SYSTEM}<|im_end|>\n<|im_start|>user\n{request} /no_think<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n")),
        other => return Err(format!("this program cannot run a \"{other}\" model").into()),
    };
    let tokenizer = tokenizers::Tokenizer::from_file(dir.join("tokenizer.json")).map_err(|e| e.to_string())?;
    let mut tokens = tokenizer.encode(prompt, false).map_err(|e| e.to_string())?.get_ids().to_vec();
    // A meeting too long for the model loses its middle, never its start or end.
    let room = window.saturating_sub(LONGEST + 16);
    if tokens.len() > room { let cut = tokens.len() - room; let from = room / 2; tokens.drain(from..from + cut); }
    let ends: Vec<u32> = ["<|im_end|>", "<|endoftext|>"].iter().filter_map(|t| tokenizer.token_to_id(t)).collect();

    let mut logits = None;
    for (n, piece) in tokens.chunks(PIECE).enumerate() { logits = Some(model.forward(piece, n * PIECE)?) }
    let mut logits = logits.ok_or("nothing to write about")?;
    if logits.rank() == 2 { let last = logits.dim(0)? - 1; logits = logits.get(last)? }

    let mut pick = LogitsProcessor::from_sampling(1, Sampling::TopP { p: 0.9, temperature: 0.3 });
    let (mut written, mut shown, mut out) = (Vec::new(), 0, std::io::stdout());
    for n in 0..LONGEST {
        let seen = &written[written.len().saturating_sub(64)..];
        let next = pick.sample(&candle_transformers::utils::apply_repeat_penalty(&logits, 1.05, seen)?)?;
        if ends.contains(&next) { break }
        written.push(next);
        let text = tokenizer.decode(&written, true).map_err(|e| e.to_string())?;
        // Only whole characters are shown; half of one waits for its other half.
        if text.len() > shown && !text.ends_with('\u{fffd}') { out.write_all(text[shown..].as_bytes())?; out.flush()?; shown = text.len() }
        logits = model.forward(&[next], tokens.len() + n)?;
        if logits.rank() == 2 { logits = logits.get(0)? }
    }
    out.write_all(b"\n")?;
    Ok(())
}
