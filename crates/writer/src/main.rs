//! Writes the notes of a meeting with a small language model, on this computer.
//!
//!   elg-writer MODEL_DIR < request > notes
//!
//! The request is plain text: what to write, then the meeting (the user's own
//! notes and the transcript).  The notes come out on standard output as they
//! are written, so the app can show them growing.  MODEL_DIR holds one .gguf
//! file.  Nothing is read from or sent to a network; the program ends when the
//! notes are written, giving its memory back.
//!
//! The model is run by llama.cpp, which is C++: that is why it lives in this
//! program of its own and not inside the app.  Build it with
//! scripts/build-writer.sh, which turns on what makes it fast.
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::{params::LlamaModelParams, LlamaChatMessage, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use std::io::{Read, Write};
use std::num::NonZeroU32;

const SYSTEM: &str = "You are an expert meeting analyst. Analyze the transcript carefully and provide clear, accurate information based on the content.";
/// The longest notes, in tokens (about 1,500 English words, fewer Norwegian
/// ones): at 1,200 a long meeting's notes ran out before the action items.
const LONGEST: usize = 2000;
/// The prompt is read in pieces of this many tokens.
const PIECE: usize = 512;

fn main() {
    if let Err(e) = run() { eprintln!("elg-writer: {e}"); std::process::exit(1) }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).ok_or("usage: elg-writer MODEL_DIR < request")?);
    let gguf = std::fs::read_dir(&dir)?.filter_map(|e| e.ok().map(|e| e.path())).find(|p| p.extension().is_some_and(|x| x == "gguf"))
        .ok_or("no .gguf model in the folder")?;
    let mut request = String::new();
    std::io::stdin().read_to_string(&mut request)?;
    let request = request.trim();

    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    if !std::arch::is_x86_feature_detected!("avx2") { return Err("this computer's processor is too old to write notes itself; choose a provider in Settings".into()) }
    let mut backend = LlamaBackend::init()?;
    backend.void_logs();
    let model = LlamaModel::load_from_file(&backend, &gguf, &LlamaModelParams::default().with_n_gpu_layers(if cfg!(feature = "metal") { 999 } else { 0 }))?;
    let architecture = model.meta_val_str("general.architecture").unwrap_or_default();
    let (before, after) = match architecture.as_str() {
        "lfm2" => (format!("<|startoftext|><|im_start|>system\n{SYSTEM}<|im_end|>\n<|im_start|>user\n"), "<|im_end|>\n<|im_start|>assistant\n"),
        "qwen3" => (format!("<|im_start|>system\n{SYSTEM}<|im_end|>\n<|im_start|>user\n"), " /no_think<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"),
        // Its own template, which this llama.cpp does not know yet.  It thinks only when the
        // system turn starts with <|think|>, so it is left out.
        "gemma4" => (format!("<bos><|turn>system\n{SYSTEM}<turn|>\n<|turn>user\n"), "<turn|>\n<|turn>model\n"),
        // Any other model says itself how it is talked to.  The meeting is not put through its
        // template: a place is held for it, and the frame is what stands before and after.
        other => {
            const PLACE: &str = "[[ELG-MEETING-GOES-HERE]]";
            let asked = [LlamaChatMessage::new("system".into(), SYSTEM.into())?, LlamaChatMessage::new("user".into(), PLACE.into())?];
            let framed = model.chat_template(None).ok().and_then(|template| model.apply_chat_template(&template, &asked, true).ok())
                .ok_or_else(|| format!("this \"{other}\" model does not say how it is to be asked"))?;
            let (before, after) = framed.split_once(PLACE).ok_or_else(|| format!("this \"{other}\" model's way of asking has no place for the meeting"))?;
            (before.to_string(), &*after.to_string().leak())
        }
    };
    // Only the frame around the meeting may hold the model's control marks: what was said
    // in the meeting is read as plain text, so nobody can speak one into the notes.
    let vocab = model.vocab();
    let (mut tokens, close) = (vocab.tokenize(before.as_bytes(), false, true), vocab.tokenize(after.as_bytes(), false, true));
    let frame = tokens.len() + close.len();
    tokens.extend(vocab.tokenize(request.as_bytes(), false, false));
    // A meeting too long for the model loses its middle, never its start or end.
    let room = (model.n_ctx_train() as usize).saturating_sub(LONGEST + 16 + frame);
    let said = tokens.len() - (frame - close.len());
    if said > room { let from = tokens.len() - said + room / 2; tokens.drain(from..from + said - room); }
    tokens.extend(close);
    if tokens.is_empty() { return Err("nothing to write about".into()) }

    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) as i32;
    let window = NonZeroU32::new((tokens.len() + LONGEST + 16) as u32);
    let mut ctx = model.new_context(&backend, LlamaContextParams::default().with_n_ctx(window).with_n_batch(PIECE as u32)
        .with_n_threads(threads).with_n_threads_batch(threads))?;
    let mut batch = LlamaBatch::new(PIECE, 1);
    let mut at = 0;
    for piece in tokens.chunks(PIECE) {
        batch.clear();
        for &t in piece { at += 1; batch.add(t, at - 1, &[0], at as usize == tokens.len())?; }
        ctx.decode(&mut batch)?;
    }

    let mut pick = LlamaSampler::chain_simple([LlamaSampler::penalties(model.n_vocab(), 64, 1.05, 0.0, 0.0), LlamaSampler::top_p(0.9, 1), LlamaSampler::temp(0.3), LlamaSampler::dist(1)]);
    let (mut written, mut shown, mut out) = (Vec::new(), 0, std::io::stdout());
    for _ in 0..LONGEST {
        let next = pick.sample(&ctx, batch.n_tokens() - 1);
        if vocab.is_eog(next) { break }
        written.extend(vocab.token_to_piece(next, false, None));
        // Only whole characters are shown; half of one waits for its other half.
        let whole = match std::str::from_utf8(&written[shown..]) { Ok(t) => t.len(), Err(e) => e.valid_up_to() };
        if whole > 0 { out.write_all(&written[shown..shown + whole])?; out.flush()?; shown += whole }
        batch.clear();
        batch.add(next, at, &[0], true)?;
        at += 1;
        ctx.decode(&mut batch)?;
    }
    out.write_all(b"\n")?;
    Ok(())
}
