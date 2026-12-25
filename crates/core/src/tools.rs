//! What Elg borrows from a Linux computer: a program that fetches an address, and one that
//! knows which programs have the microphone.  A stock Ubuntu desktop has neither `curl`
//! nor `pactl`; it has `wget` and `pw-dump`, and Elg uses those there.  Where both of a
//! pair are missing, Elg says so, with the command that fetches one.

use crate::words::fill;
use std::{ffi::OsStr, path::Path, process::{Command, Stdio}};

/// Whether the computer has a program of this name.
pub fn have(program: &str) -> bool { among(std::env::var_os("PATH").as_deref(), program) }

pub(crate) fn among(path: Option<&OsStr>, program: &str) -> bool {
    path.is_some_and(|path| std::env::split_paths(path).any(|dir| dir.join(program).is_file()))
}

/// What a program comes in, for apt, dnf, pacman and zypper, in that order.
pub const CURL: [&str; 4] = ["curl"; 4];
pub const BZIP2: [&str; 4] = ["bzip2"; 4];
pub const PACTL: [&str; 4] = ["pulseaudio-utils", "pulseaudio-utils", "libpulse", "pulseaudio-utils"];
pub const GTK: [&str; 4] = ["libgtk-4-1", "gtk4", "gtk4", "libgtk-4-1"];
pub const ADWAITA: [&str; 4] = ["libadwaita-1-0", "libadwaita", "libadwaita", "libadwaita-1-0"];

/// The command that puts a missing program on this computer, such as "sudo apt install curl".
/// Nothing on a system that installs with none of the four.
pub fn how(package: [&str; 4]) -> Option<String> { how_among(std::env::var_os("PATH").as_deref(), package) }

pub(crate) fn how_among(path: Option<&OsStr>, package: [&str; 4]) -> Option<String> {
    [("apt", "sudo apt install"), ("dnf", "sudo dnf install"), ("pacman", "sudo pacman -S"), ("zypper", "sudo zypper install")].into_iter().zip(package)
        .find(|((installer, _), _)| among(path, installer)).map(|((_, install), package)| format!("{install} {package}"))
}

/// What to type to get a missing program, as a sentence, where Elg knows that.  The command ends it,
/// and whatever is said with it comes before, so that nothing can be taken for a part of the command.
pub fn to_type(package: [&str; 4]) -> Option<String> { how(package).map(|command| typed(&command)) }

/// The same sentence for a command that is known.
pub fn typed(command: &str) -> String { fill("Type this in a terminal: {command}", &[("command", &command)]) }

/// A program that fetches an address.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fetcher { Curl, Wget }

/// The one this computer has: `curl`, or `wget` where there is none.  A Mac and Windows come with `curl`.
pub fn fetcher() -> Option<Fetcher> {
    if cfg!(target_os = "linux") { fetcher_among(std::env::var_os("PATH").as_deref()) } else { Some(Fetcher::Curl) }
}

pub(crate) fn fetcher_among(path: Option<&OsStr>) -> Option<Fetcher> {
    if among(path, "curl") { Some(Fetcher::Curl) } else if among(path, "wget") { Some(Fetcher::Wget) } else { None }
}

impl Fetcher {
    /// The command that fetches `address` within `secs`, into `file` or else to its standard
    /// output: quietly, going where the address sends it on, over https alone unless `http`
    /// may be used too, and with no window on Windows.
    pub fn command(self, address: &str, secs: u32, http: bool, header: Option<&str>, file: Option<&Path>) -> Command {
        let mut c = match self {
            Fetcher::Curl => {
                let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
                c.args(["-fsSL", "--max-time", &secs.to_string(), "--proto", if http { "=https,http" } else { "=https" }]);
                if let Some(header) = header { c.args(["-H", header]); }
                if let Some(file) = file { c.arg("-o").arg(file); }
                c
            }
            // wget has no time for the whole of it, only for each answer it waits for: a minute at most.
            Fetcher::Wget => {
                let mut c = Command::new("wget");
                c.args(["-q", "--tries=1", &format!("--timeout={}", secs.min(60)), "-O"]).arg(file.map_or(OsStr::new("-"), Path::as_os_str));
                if let Some(header) = header { c.arg(format!("--header={header}")); }
                c
            }
        };
        c.arg(address).stdin(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }   // no console window
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A computer with these programs, as the place they are looked for in.
    fn computer(programs: &[&str]) -> (tempfile::TempDir, std::ffi::OsString) {
        let t = tempfile::tempdir().unwrap();
        for program in programs { std::fs::write(t.path().join(program), "").unwrap() }
        let path = std::env::join_paths([t.path().join("not there"), t.path().to_path_buf()]).unwrap();
        (t, path)
    }
    fn said(c: &Command) -> String {
        std::iter::once(c.get_program()).chain(c.get_args()).map(|a| a.to_string_lossy().trim_end_matches(".exe").to_string()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn wget_fetches_where_there_is_no_curl() {
        let (_t, stock_ubuntu) = computer(&["wget", "pw-dump", "apt"]);
        assert!(among(Some(&stock_ubuntu), "pw-dump") && !among(Some(&stock_ubuntu), "pactl") && !among(None, "wget"));
        assert_eq!(fetcher_among(Some(&stock_ubuntu)), Some(Fetcher::Wget));
        let (_t, both) = computer(&["wget", "curl"]);
        assert_eq!(fetcher_among(Some(&both)), Some(Fetcher::Curl));
        let (_t, neither) = computer(&["bash"]);
        assert_eq!((fetcher_among(Some(&neither)), fetcher_among(None)), (None, None));
    }

    #[test]
    fn each_is_told_the_same_in_its_own_words() {
        let file = Path::new("/tmp/update.json");
        assert_eq!(said(&Fetcher::Curl.command("https://x/y", 30, false, Some("Accept: a/b"), None)), "curl -fsSL --max-time 30 --proto =https -H Accept: a/b https://x/y");
        assert_eq!(said(&Fetcher::Curl.command("http://x/y", 20, true, None, Some(file))), "curl -fsSL --max-time 20 --proto =https,http -o /tmp/update.json http://x/y");
        assert_eq!(said(&Fetcher::Wget.command("https://x/y", 30, false, Some("Accept: a/b"), None)), "wget -q --tries=1 --timeout=30 -O - --header=Accept: a/b https://x/y");
        // wget has no time for the whole of it: a wait of half an hour would be for one answer.
        assert_eq!(said(&Fetcher::Wget.command("https://x/y", 1800, false, None, Some(file))), "wget -q --tries=1 --timeout=60 -O /tmp/update.json https://x/y");
    }

    #[test]
    fn a_missing_program_comes_with_the_command_that_fetches_it() {
        let (_t, ubuntu) = computer(&["apt", "wget"]);
        assert_eq!(how_among(Some(&ubuntu), CURL).as_deref(), Some("sudo apt install curl"));
        assert_eq!(how_among(Some(&ubuntu), PACTL).as_deref(), Some("sudo apt install pulseaudio-utils"));
        let (_t, fedora) = computer(&["dnf"]);
        assert_eq!(how_among(Some(&fedora), GTK).as_deref(), Some("sudo dnf install gtk4"));
        let (_t, arch) = computer(&["pacman"]);
        assert_eq!(how_among(Some(&arch), PACTL).as_deref(), Some("sudo pacman -S libpulse"));
        let (_t, suse) = computer(&["zypper"]);
        assert_eq!(how_among(Some(&suse), ADWAITA).as_deref(), Some("sudo zypper install libadwaita-1-0"));
        let (_t, other) = computer(&["nix"]);
        assert_eq!(how_among(Some(&other), CURL), None);
    }
}
