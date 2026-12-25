//! Memory the models give back goes back to the computer.
//!
//! The C library on Linux keeps what a program frees for the program's next
//! request, and the larger the blocks it has seen freed, the larger the ones
//! it keeps: after the first turns the megabytes a model works in are never
//! returned, and a model that is let go leaves most of its memory behind.
//! Told at the start to take every large block straight from the system, it
//! hands each back when it is freed.  The library reads this from the
//! environment and only as the program starts, so the engine starts itself
//! a second time with it.

/// What the allocator is told.
const SETTINGS: &[(&str, &str)] = &[("MALLOC_MMAP_THRESHOLD_", "131072")];

/// The mark of an engine that has been started again.
const AGAIN: (&str, &str) = ("ELG_ENGINE_STARTED_AGAIN", "1");

/// What the engine is started again with, given which variables its
/// environment `has`: each setting it lacks (one the user chose stands) and
/// the mark.  Nothing when it lacks none, and nothing when it bears the mark:
/// it is tried once, wherever the settings then fail to arrive.
pub fn settings(has: impl Fn(&str) -> bool) -> Vec<(&'static str, &'static str)> {
    if has(AGAIN.0) { return Vec::new() }
    let mut with: Vec<_> = SETTINGS.iter().copied().filter(|(name, _)| !has(name)).collect();
    if !with.is_empty() { with.push(AGAIN) }
    with
}

/// Starts the engine again with the allocator's settings, in the place of
/// this start: same arguments, same pipes to the app.  An engine that has
/// them, or cannot be started again, goes on as it is.
pub fn start_again() {
    use std::os::unix::process::CommandExt;
    let with = settings(|name| std::env::var_os(name).is_some());
    if with.is_empty() { return }
    let Ok(engine) = std::env::current_exe() else { return };
    // Returns only when it could not be done.
    let why = std::process::Command::new(engine).args(std::env::args_os().skip(1)).envs(with).exec();
    eprintln!("elg-engine: going on as it is, not started again for its memory: {why}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_engine_started_plainly_is_started_again_with_the_setting_and_the_mark() {
        assert_eq!(settings(|_| false), [("MALLOC_MMAP_THRESHOLD_", "131072"), ("ELG_ENGINE_STARTED_AGAIN", "1")]);
        assert_eq!(settings(|name| name == "PATH"), settings(|_| false));
    }

    #[test]
    fn an_engine_that_has_the_setting_is_not_started_again() {
        // One the user chose stands, whatever its value.
        assert!(settings(|name| name == "MALLOC_MMAP_THRESHOLD_").is_empty());
    }

    #[test]
    fn an_engine_is_started_again_once_even_where_the_setting_does_not_reach_it() {
        // Something between the two starts took the setting away: it would start itself for ever.
        assert!(settings(|name| name == "ELG_ENGINE_STARTED_AGAIN").is_empty());
    }
}
