//! For measuring writers of notes, outside the app:
//!
//!   notes request NOTE.md             what the writer is asked, on standard output
//!   notes honest NOTE.md < written    the written notes with what the meeting does not
//!                                     bear out taken from them; how many lines on standard error
//!   notes thin NOTE.md                "thin" when there is too little to write notes from
use std::io::Read;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [what, note] = args.as_slice() else { eprintln!("usage: notes request|honest|thin NOTE.md"); std::process::exit(2) };
    let whole = elg_core::meeting::whole(std::path::Path::new(note)).unwrap_or_else(|e| { eprintln!("{note}: {e}"); std::process::exit(1) });
    match what.as_str() {
        "request" => print!("{}", elg_core::writer::request(&whole).unwrap_or_default()),
        "thin" => println!("{}", if elg_core::writer::too_thin(&whole) { "thin" } else { "enough" }),
        "honest" => {
            let mut written = String::new();
            std::io::stdin().read_to_string(&mut written).unwrap();
            let (kept, dropped) = elg_core::writer::honest(&whole, &written);
            println!("{kept}");
            eprintln!("{dropped}");
        }
        _ => { eprintln!("usage: notes request|honest|thin NOTE.md"); std::process::exit(2) }
    }
}
