//! How a note is opened in Obsidian.  Obsidian opens a note only in a folder
//! it has as a vault, and says "Vault not found" for any other; so its own
//! list of vaults is read first, and the note is asked for by the vault's
//! name in that list.  A note in a folder Obsidian does not have as a vault
//! is left to the usual text editor.

use std::path::{Path, PathBuf};

/// The address that opens `note` in Obsidian, or none when Obsidian's list
/// of vaults is there and no vault in it holds the note: then the text
/// editor opens it.  Where the list cannot be found, the note is asked for
/// by its path, as Obsidian also allows.
pub fn link(note: &Path) -> Option<String> {
    let lists: Vec<String> = config_dirs().iter().filter_map(|d| std::fs::read_to_string(d.join("obsidian.json")).ok()).collect();
    if lists.is_empty() { return Some(format!("obsidian://open?path={}", escaped(&note.to_string_lossy()))) }
    lists.iter().find_map(|list| link_in(list, note))
}

/// Where Obsidian keeps its list of vaults: as installed in the usual way, and on Linux as a Flatpak or a snap.
fn config_dirs() -> Vec<PathBuf> {
    let home = PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default());
    if cfg!(target_os = "macos") { return vec![home.join("Library/Application Support/obsidian")] }
    if cfg!(windows) { return vec![std::env::var_os("APPDATA").map_or(home.join("AppData/Roaming"), PathBuf::from).join("obsidian")] }
    vec![std::env::var_os("XDG_CONFIG_HOME").map_or(home.join(".config"), PathBuf::from).join("obsidian"),
         home.join(".var/app/md.obsidian.Obsidian/config/obsidian"), home.join("snap/obsidian/current/.config/obsidian")]
}

/// The address for `note` given Obsidian's list of vaults: the vault that
/// holds it, the innermost when one vault lies inside another, and the
/// note's place in it.
fn link_in(list: &str, note: &Path) -> Option<String> {
    // As the folders really are: one may be reached through a link.
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let list: serde_json::Value = serde_json::from_str(list).ok()?;
    let note = real(note);
    let (id, inside) = list["vaults"].as_object()?.iter()
        .filter_map(|(id, v)| Some((id, note.strip_prefix(real(Path::new(v["path"].as_str()?))).ok()?.to_path_buf())))
        .min_by_key(|(_, inside)| inside.components().count())?;
    let file: Vec<String> = inside.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    Some(format!("obsidian://open?vault={}&file={}", escaped(id), escaped(&file.join("/"))))
}

/// A text as it goes into an address: all but letters, digits and - . _ ~ / as %XX.
fn escaped(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_asked_for_in_the_vault_obsidian_knows_it_by() {
        let t = tempfile::tempdir().unwrap();
        let vault = t.path().join("notes");
        std::fs::create_dir_all(vault.join("Meetings")).unwrap();
        std::fs::create_dir_all(vault.join("Work/wiki")).unwrap();
        let note = vault.join("Meetings/2026-12-18 First test & more.md");
        std::fs::write(&note, "x").unwrap();
        let inner = vault.join("Work/wiki/Page.md");
        std::fs::write(&inner, "x").unwrap();
        let list = serde_json::json!({"vaults": {"aaa111": {"path": vault, "open": true}, "bbb222": {"path": vault.join("Work/wiki")}}}).to_string();
        assert_eq!(link_in(&list, &note).as_deref(), Some("obsidian://open?vault=aaa111&file=Meetings/2026-12-18%20First%20test%20%26%20more.md"));
        assert_eq!(link_in(&list, &inner).as_deref(), Some("obsidian://open?vault=bbb222&file=Page.md"), "the vault inside the other one");
        // A folder Obsidian does not have as a vault: no address, so no "Vault not found".
        let elsewhere = t.path().join("other/Meetings/Note.md");
        assert_eq!(link_in(&list, &elsewhere), None);
        assert_eq!(link_in(&list, &t.path().join("notes-old/Note.md")), None, "a folder whose name only starts the same");
        assert_eq!(link_in("not json", &note), None);
        assert_eq!(link_in("{}", &note), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_vault_reached_through_a_link_is_the_same_vault() {
        let t = tempfile::tempdir().unwrap();
        let real = t.path().join("disk/notes");
        std::fs::create_dir_all(real.join("Meetings")).unwrap();
        std::fs::write(real.join("Meetings/Sync.md"), "x").unwrap();
        std::os::unix::fs::symlink(&real, t.path().join("notes")).unwrap();
        // Obsidian has it by its real place, Elg by the link; and the other way round.
        let list = serde_json::json!({"vaults": {"aaa111": {"path": real}}}).to_string();
        assert_eq!(link_in(&list, &t.path().join("notes/Meetings/Sync.md")).as_deref(), Some("obsidian://open?vault=aaa111&file=Meetings/Sync.md"));
        let list = serde_json::json!({"vaults": {"aaa111": {"path": t.path().join("notes")}}}).to_string();
        assert_eq!(link_in(&list, &real.join("Meetings/Sync.md")).as_deref(), Some("obsidian://open?vault=aaa111&file=Meetings/Sync.md"));
    }
}
