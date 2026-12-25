//! A model's large tables stay in its file.  The first one has a row for each of a quarter of a
//! million pieces of words, in every language, and a meeting uses a few thousand of them; the
//! others the runtime packs its own way as it reads them.  So the runtime is given the rest of
//! the model, and is told where in the file each large table stands.  Every number in them is
//! one byte, so it may stand anywhere.
//!
//! The file is an ONNX model: a protobuf message with messages inside it.
use std::{fs::File, io::{self, BufReader, ErrorKind, Read}, path::Path};

/// What is at least as large as this stays in the file.
const LARGE: u64 = 256 << 10;

/// The model in `file` without its large tables, and with where they stand.
pub fn without(file: &Path) -> io::Result<Vec<u8>> {
    let name = file.file_name().and_then(|n| n.to_str()).ok_or(ErrorKind::InvalidInput)?;
    let model = File::open(file)?;
    let end = model.metadata()?.len();
    copy(&mut Wire { file: BufReader::new(model), at: 0, end }, end, Message::Model, name)
}

/// The messages a table is inside of.
#[derive(Clone, Copy)]
enum Message { Model, Graph, Table }

/// The message that ends at `end`, copied, but for the numbers of a large table: in their place it
/// says where in the file called `name` they are.
fn copy(from: &mut Wire, end: u64, message: Message, name: &str) -> io::Result<Vec<u8>> {
    let mut out = vec![];
    while from.at < end {
        let key = from.number()?;
        let (field, kind) = (key >> 3, key & 7);
        if kind != 2 {
            put(&mut out, key);
            match kind {
                0 => put(&mut out, from.number()?),
                1 => out.extend(from.bytes(8)?),
                5 => out.extend(from.bytes(4)?),
                _ => return Err(ErrorKind::InvalidData.into()),
            }
            continue
        }
        let long = from.number()?;
        let part = match (message, field) {
            (Message::Model, 7) => copy(from, from.after(long)?, Message::Graph, name)?,
            (Message::Graph, 5) => copy(from, from.after(long)?, Message::Table, name)?,
            (Message::Table, 9) if long >= LARGE => { put_place(&mut out, name, from.at, long); from.pass(long)?; continue }
            _ => from.bytes(long)?,
        };
        put_part(&mut out, key, &part);
    }
    if from.at == end { Ok(out) } else { Err(ErrorKind::InvalidData.into()) }
}

/// Where the numbers of a table are: outside the message, `long` bytes from `at` on in the file called `name`.
fn put_place(out: &mut Vec<u8>, name: &str, at: u64, long: u64) {
    for (key, value) in [("location", name), ("offset", &at.to_string()), ("length", &long.to_string())] {
        let mut entry = vec![];
        put_part(&mut entry, 1 << 3 | 2, key.as_bytes());
        put_part(&mut entry, 2 << 3 | 2, value.as_bytes());
        put_part(out, 13 << 3 | 2, &entry);
    }
    put(out, 14 << 3);
    put(out, 1);
}

fn put(out: &mut Vec<u8>, mut n: u64) {
    while n > 127 { out.push(n as u8 | 128); n >>= 7 }
    out.push(n as u8);
}

fn put_part(out: &mut Vec<u8>, key: u64, part: &[u8]) {
    put(out, key);
    put(out, part.len() as u64);
    out.extend(part);
}

/// A file read from its start to its end, and how far.
struct Wire { file: BufReader<File>, at: u64, end: u64 }

impl Wire {
    /// The place `long` bytes on, if the file is that long: a length that is none must not ask for memory.
    fn after(&self, long: u64) -> io::Result<u64> { self.at.checked_add(long).filter(|&at| at <= self.end).ok_or(ErrorKind::UnexpectedEof.into()) }

    fn bytes(&mut self, long: u64) -> io::Result<Vec<u8>> {
        self.at = self.after(long)?;
        let mut out = vec![0; long as usize];
        self.file.read_exact(&mut out)?;
        Ok(out)
    }

    fn pass(&mut self, long: u64) -> io::Result<()> {
        self.at = self.after(long)?;
        self.file.seek_relative(long as i64)
    }

    /// A number as protobuf writes it: seven bits in a byte, the smallest first.
    fn number(&mut self) -> io::Result<u64> {
        let mut n = 0;
        for bits in (0..64).step_by(7) {
            let byte = self.bytes(1)?[0];
            n |= u64::from(byte & 127) << bits;
            if byte < 128 { return Ok(n) }
        }
        Err(ErrorKind::InvalidData.into())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn value(field: u64, n: u64) -> Vec<u8> { let mut out = vec![]; put(&mut out, field << 3); put(&mut out, n); out }
    fn part(field: u64, bytes: &[u8]) -> Vec<u8> { let mut out = vec![]; put_part(&mut out, field << 3 | 2, bytes); out }

    /// A model that looks rows up: a table with `rows` rows of a hundred numbers, each row filled with the last digits of its own number.
    pub fn rows(rows: u64) -> Vec<u8> {
        let table: Vec<u8> = (0..rows).flat_map(|r| [(r % 100) as u8; 100]).collect();
        let sizes = |all: &[u64]| all.iter().map(|&n| part(1, &value(1, n))).collect::<Vec<_>>().concat();
        let shaped = |name: &str, kind: u64, all: &[u64]| [part(1, name.as_bytes()), part(2, &part(1, &[value(1, kind), part(2, &sizes(all))].concat()))].concat();
        let graph = [
            part(1, &[part(1, b"table"), part(1, b"ids"), part(2, b"found"), part(4, b"Gather")].concat()),
            part(2, b"rows"),
            part(5, &[value(1, rows), value(1, 100), value(2, 2), part(8, b"table"), part(9, &table)].concat()),
            part(11, &shaped("ids", 7, &[2])),
            part(12, &shaped("found", 2, &[2, 100])),
        ].concat();
        [value(1, 8), part(7, &graph), part(8, &value(2, 13))].concat()
    }

    fn cut(model: &[u8]) -> io::Result<Vec<u8>> {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("rows.onnx");
        std::fs::write(&file, model).unwrap();
        without(&file)
    }

    #[test]
    fn a_large_table_stays_in_the_file() {
        let model = rows(4000);
        let rest = cut(&model).unwrap();
        assert!(rest.len() < 400, "{} bytes of {}", rest.len(), model.len());
        let start = [[0; 100], [1; 100]].concat();
        let at = model.windows(200).position(|w| w == start).unwrap();
        for (key, value) in [("location", "rows.onnx".to_string()), ("offset", at.to_string()), ("length", "400000".to_string())] {
            let entry = part(13, &[part(1, key.as_bytes()), part(2, value.as_bytes())].concat());
            assert!(rest.windows(entry.len()).any(|w| w == entry), "{key} {value}");
        }
    }

    #[test]
    fn a_model_with_small_tables_only_is_as_it_was() {
        let model = rows(80);
        assert_eq!(cut(&model).unwrap(), model);
    }

    #[test]
    fn what_is_no_model_or_ends_too_early_is_refused() {
        let model = rows(4000);
        for bad in [&model[..300_000], &model[..40], b"<html>Not found</html>", &[255; 64]] { assert!(cut(bad).is_err(), "{} bytes", bad.len()) }
    }
}
