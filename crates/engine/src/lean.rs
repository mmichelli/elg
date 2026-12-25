//! A Whisper's steps said again without the copying, for the models people
//! have downloaded already.
//!
//! sherpa-onnx's export of a Whisper copies all that each layer keeps for
//! every piece of a word, which is most of what a turn costs.  The files in
//! `lean/` hold the same steps without that, and refer to the large tables
//! where they stand in the export (`scripts/lean-whisper.py` writes them).
//! What comes out is the same to the last bit.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// A file of a model whose steps Elg carries, and how it is known.
struct Export { name: &'static str, length: u64, mark: u64, steps: &'static [u8] }

const EXPORTS: &[Export] = &[
    Export { name: "nb-whisper-small-encoder", length: 112_445_311, mark: 0x3756_fc68_dd2d_a8b5, steps: include_bytes!("../lean/nb-whisper-small-encoder.onnx") },
    Export { name: "nb-whisper-small-decoder", length: 262_210_171, mark: 0xd81a_d403_a73e_7892, steps: include_bytes!("../lean/nb-whisper-small-decoder.onnx") },
    Export { name: "tiny-encoder", length: 12_937_772, mark: 0xabc0_0a68_04c5_16fb, steps: include_bytes!("../lean/tiny-encoder.onnx") },
    Export { name: "tiny-decoder", length: 89_855_401, mark: 0x8587_3d5c_8967_5925, steps: include_bytes!("../lean/tiny-decoder.onnx") },
];

/// The files to open in place of a Whisper's `encoder` and `decoder`: both or
/// neither, because only the one can read what the other hands over.
/// Nothing for a model Elg has no steps of, and where they can't be written.
pub fn in_place_of(encoder: &Path, decoder: &Path) -> Option<(PathBuf, PathBuf)> { of(EXPORTS, encoder, decoder) }

fn of(exports: &[Export], encoder: &Path, decoder: &Path) -> Option<(PathBuf, PathBuf)> {
    // A link leads out of its folder, and the runtime reads no table from there: the steps go beside the model itself.
    let itself = |file: &Path| if file.is_symlink() { file.canonicalize().ok() } else { Some(file.to_path_buf()) };
    let (encoder, decoder) = (itself(encoder)?, itself(decoder)?);
    let (first, second) = (known(exports, &encoder)?, known(exports, &decoder)?);
    let written = first.put_beside(&encoder).and_then(|first| Ok((first, second.put_beside(&decoder)?)));
    written.inspect_err(|e| eprintln!("elg-engine: the steps for {} cannot be written beside it ({e}): it runs as it was downloaded", encoder.display())).ok()
}

/// What Elg knows of `file`, if it is one of the `exports`.
fn known<'a>(exports: &'a [Export], file: &Path) -> Option<&'a Export> {
    let name = file.file_name()?.to_str()?.strip_suffix(".int8.onnx")?;
    let export = exports.iter().find(|e| e.name == name)?;
    let same = file.metadata().ok()?.len() == export.length && mark(file, export.length).ok()? == export.mark;
    same.then_some(export)
}

/// What tells one export from another of the same length: 64 pieces of it, from
/// its beginning to its end, made into one number.
fn mark(file: &Path, length: u64) -> std::io::Result<u64> {
    let mut file = std::fs::File::open(file)?;
    let mut piece = [0; 1024];
    let mut mark: u64 = 0xcbf2_9ce4_8422_2325;
    for i in 0..64 {
        file.seek(SeekFrom::Start(length / 64 * i))?;
        file.read_exact(&mut piece)?;
        for byte in piece { mark = (mark ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3) }
    }
    Ok(mark)
}

impl Export {
    /// Its steps in a file beside `file`, which holds the tables.
    fn put_beside(&self, file: &Path) -> std::io::Result<PathBuf> {
        let lean = file.with_file_name(format!("{}.lean.onnx", self.name));
        if std::fs::read(&lean).is_ok_and(|there| there == self.steps) { return Ok(lean) }
        // Whole when it gets its name: another Elg may be opening it.
        let aside = file.with_file_name(format!("{}.{}.part", self.name, std::process::id()));
        std::fs::write(&aside, self.steps).and_then(|()| std::fs::rename(&aside, &lean)).inspect_err(|_| { let _ = std::fs::remove_file(&aside); })?;
        Ok(lean)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LENGTH: usize = 70_000;

    /// A model of two files in a folder of its own, and what Elg knows of them.
    fn model() -> (tempfile::TempDir, PathBuf, PathBuf, [Export; 2]) {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str, seed: usize| {
            let file = folder.path().join(format!("{name}.int8.onnx"));
            std::fs::write(&file, (0..LENGTH).map(|i| (i * seed % 251) as u8).collect::<Vec<u8>>()).unwrap();
            file
        };
        let (encoder, decoder) = (file("small-encoder", 3), file("small-decoder", 7));
        let known = |name, file: &Path, steps| Export { name, length: LENGTH as u64, mark: mark(file, LENGTH as u64).unwrap(), steps };
        let exports = [known("small-encoder", &encoder, b"steps of the encoder"), known("small-decoder", &decoder, b"steps of the decoder")];
        (folder, encoder, decoder, exports)
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    const AS_DOWNLOADED: [&str; 2] = ["small-decoder.int8.onnx", "small-encoder.int8.onnx"];

    #[test]
    fn the_steps_are_put_beside_the_model_they_belong_to() {
        let (folder, encoder, decoder, exports) = model();
        let (lean_encoder, lean_decoder) = of(&exports, &encoder, &decoder).expect("a model Elg knows");
        assert_eq!(std::fs::read(&lean_encoder).unwrap(), b"steps of the encoder");
        assert_eq!(std::fs::read(&lean_decoder).unwrap(), b"steps of the decoder");
        assert_eq!(names(folder.path()), ["small-decoder.int8.onnx", "small-decoder.lean.onnx", "small-encoder.int8.onnx", "small-encoder.lean.onnx"], "and nothing else");
        // Those an older Elg left there make way for the ones this one brings.
        std::fs::write(&lean_decoder, "older steps").unwrap();
        assert_eq!(of(&exports, &encoder, &decoder), Some((lean_encoder, lean_decoder.clone())));
        assert_eq!(std::fs::read(&lean_decoder).unwrap(), b"steps of the decoder");
    }

    #[test]
    fn a_model_elg_does_not_know_is_left_as_it_is() {
        for change in ["another training", "another length", "another name"] {
            let (folder, encoder, decoder, exports) = model();
            let mut bytes = std::fs::read(&decoder).unwrap();
            let mut decoder = decoder;
            match change {
                "another training" => { for b in &mut bytes[LENGTH / 2..] { *b ^= 1 } std::fs::write(&decoder, bytes).unwrap() }
                "another length" => { bytes.push(0); std::fs::write(&decoder, bytes).unwrap() }
                _ => { let other = folder.path().join("large-decoder.int8.onnx"); std::fs::rename(&decoder, &other).unwrap(); decoder = other }
            }
            assert_eq!(of(&exports, &encoder, &decoder), None, "{change}");
            assert_eq!(names(folder.path()).len(), 2, "{change}: nothing is written, not for the other file either");
        }
        let (folder, encoder, _, exports) = model();
        assert_eq!(of(&exports, &encoder, &folder.path().join("gone.int8.onnx")), None);
    }

    #[test]
    fn where_the_steps_cannot_be_written_the_model_is_left_as_it_is() {
        let (folder, encoder, decoder, exports) = model();
        std::fs::create_dir_all(folder.path().join("small-encoder.lean.onnx/in the way")).unwrap();
        assert_eq!(of(&exports, &encoder, &decoder), None);
        std::fs::remove_dir_all(folder.path().join("small-encoder.lean.onnx")).unwrap();
        assert_eq!(names(folder.path()), AS_DOWNLOADED, "nothing half done is left");
    }

    /// The runtime reads tables from the folder of the file that names them, and refuses a link that leads out of it.
    #[cfg(unix)]
    #[test]
    fn of_a_model_that_is_a_link_the_steps_stand_beside_the_model_itself() {
        let (folder, encoder, decoder, exports) = model();
        let links = tempfile::tempdir().unwrap();
        let link = |file: &Path| { let link = links.path().join(file.file_name().unwrap()); std::os::unix::fs::symlink(file, &link).unwrap(); link };
        let (lean_encoder, _) = of(&exports, &link(&encoder), &link(&decoder)).unwrap();
        assert_eq!(lean_encoder.parent().unwrap(), folder.path().canonicalize().unwrap());
        assert_eq!(names(links.path()), AS_DOWNLOADED);
    }
}
