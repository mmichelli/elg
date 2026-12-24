//! Text in, its meaning out: one of the two small models, run by the ONNX
//! Runtime the app ships with the speech engine (elg_core::onnx_runtime).
use ort::{environment::Environment, session::Session, value::Tensor};
use crate::pieces::Reader;
use std::{path::Path, rc::Rc, sync::OnceLock};
use tokenizers::TruncationParams;

/// Longer text than this many pieces is cut at its end.
const LONGEST: usize = 384;

pub fn failed<E: std::fmt::Display>(what: &'static str) -> impl Fn(E) -> String { move |e| format!("{what}: {e}") }

/// The runtime beside this program, opened once: a process may have only one.
fn runtime() -> Result<&'static Environment, String> {
    static RUNTIME: OnceLock<Result<Environment, String>> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        let exe = std::env::current_exe().map_err(failed("runtime"))?;
        let library = exe.parent().and_then(elg_core::onnx_runtime).ok_or(format!("runtime: no {} beside {}", elg_core::ONNX_RUNTIME, exe.display()))?;
        ort::init_from(library).map_err(failed("runtime"))?.build().map_err(failed("runtime"))
    }).as_ref().map_err(String::clone)
}

pub struct Model { session: Session, pieces: Rc<Reader> }

/// What cuts text into the pieces both models know.
pub fn reader(dir: &Path) -> Result<Rc<Reader>, String> {
    let mut pieces = Reader::from_file(dir.join("tokenizer.json")).map_err(failed("tokenizer"))?;
    pieces.with_truncation(Some(TruncationParams { max_length: LONGEST, ..Default::default() })).map_err(failed("tokenizer"))?;
    pieces.with_padding(None);
    Ok(Rc::new(pieces))
}

impl Model {
    pub fn open(dir: &Path, name: &str, pieces: Rc<Reader>) -> Result<Model, String> {
        let session = Session::builder(runtime()?).map_err(failed("model"))?
            .with_intra_threads(2).map_err(failed("model"))?
            // Between turns its threads sleep instead of spinning for work.
            .with_intra_op_spinning(false).map_err(failed("model"))?
            .commit_from_file(dir.join(name)).map_err(failed("model"))?;
        Ok(Model { session, pieces })
    }

    /// The meaning of `text`: a list of numbers of length one, close to that of text that means the same.
    pub fn meaning(&mut self, text: &str) -> Result<Vec<f32>, String> {
        let cut = self.pieces.encode(text, true).map_err(failed("reading"))?;
        let ids: Vec<i64> = cut.get_ids().iter().map(|&i| i64::from(i)).collect();
        let shape = (1, ids.len());
        let mask = Tensor::from_array(ndarray::Array2::<i64>::ones(shape)).map_err(failed("reading"))?;
        let ids = Tensor::from_array(ndarray::Array2::from_shape_vec(shape, ids).map_err(failed("reading"))?).map_err(failed("reading"))?;
        let out = self.session.run(ort::inputs!["input_ids" => ids, "attention_mask" => mask]).map_err(failed("reading"))?;
        let (_, vector) = out["vector"].try_extract_tensor::<f32>().map_err(failed("reading"))?;
        Ok(vector.to_vec())
    }

    /// How well `text` answers `question`: higher is better.  For the model that reads both together.
    pub fn fits(&mut self, question: &str, text: &str) -> Result<f64, String> {
        let cut = self.pieces.encode((question, text), true).map_err(failed("reading"))?;
        let ids: Vec<i64> = cut.get_ids().iter().map(|&i| i64::from(i)).collect();
        let shape = (1, ids.len());
        let mask = Tensor::from_array(ndarray::Array2::<i64>::ones(shape)).map_err(failed("reading"))?;
        let ids = Tensor::from_array(ndarray::Array2::from_shape_vec(shape, ids).map_err(failed("reading"))?).map_err(failed("reading"))?;
        let out = self.session.run(ort::inputs!["input_ids" => ids, "attention_mask" => mask]).map_err(failed("reading"))?;
        let (_, score) = out[0].try_extract_tensor::<f32>().map_err(failed("reading"))?;
        score.first().map(|&s| f64::from(s)).ok_or_else(|| "reading: no score".into())
    }
}
