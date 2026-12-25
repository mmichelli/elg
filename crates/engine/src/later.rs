//! A model loaded the first time a meeting needs it, and let go when it has
//! not been needed for a while.  Most meetings never need most models: memory
//! goes to the ones that are used.

/// How long a model stays in memory without being needed, in seconds of talk.
#[derive(Debug, Clone, Copy)]
pub struct Stays {
    /// One that has been needed since it was loaded.
    pub needed: f32,
    /// One that was loaded on a guess and has not been needed yet.
    pub tried: f32,
}

pub struct Later<T> {
    what: &'static str,
    load: Option<Box<dyn FnMut() -> Result<T, String>>>,
    model: Option<T>,
    /// Needed since `rest` last looked.
    fresh: bool,
    /// Needed since it was loaded.
    used: bool,
    /// Seconds of talk that have gone by without it.
    unused: f32,
}

impl<T> Later<T> {
    pub fn new(what: &'static str, load: impl FnMut() -> Result<T, String> + 'static) -> Self {
        Later { what, load: Some(Box::new(load)), model: None, fresh: false, used: false, unused: 0.0 }
    }

    pub fn none() -> Self { Later { what: "", load: None, model: None, fresh: false, used: false, unused: 0.0 } }

    /// There, or still to load.  A model that failed to load is not.
    pub fn installed(&self) -> bool { self.model.is_some() || self.load.is_some() }

    /// In memory now.
    pub fn loaded(&self) -> bool { self.model.is_some() }

    /// The model, loaded if need be, for a question whose answer may not be
    /// used: asking does not count as needing it.  `needed` says it was.
    pub fn consult(&mut self) -> Option<&mut T> {
        if self.model.is_none() {
            match (self.load.as_mut()?)() {
                Ok(m) => { eprintln!("elg-engine: loaded {}", self.what); self.model = Some(m); self.used = false; self.unused = 0.0 }
                // Not tried again: it would fail the same way at every turn.
                Err(e) => { eprintln!("elg-engine: {} could not be loaded: {e}", self.what); self.load = None }
            }
        }
        self.model.as_mut()
    }

    /// What it was consulted for was used.
    pub fn needed(&mut self) { self.fresh = true }

    /// Called after each turn, of `talk` seconds: lets the model go once
    /// it has gone without being needed for as much talk as it `stays`.  It
    /// loads again when it is next needed.  Talk is counted and not the
    /// clock, so that a silence in the meeting lets nothing go.
    pub fn rest(&mut self, talk: f32, stays: Stays) {
        if std::mem::take(&mut self.fresh) { self.used = true; self.unused = 0.0; return }
        if self.model.is_none() { return }
        self.unused += talk;
        if self.unused >= if self.used { stays.needed } else { stays.tried } {
            self.model = None;
            eprintln!("elg-engine: let go of {}, not needed for {:.0} min of talk", self.what, self.unused / 60.0);
        }
    }

    pub fn get(&mut self) -> Option<&mut T> {
        self.needed();
        self.consult()
    }

    /// The model, loaded if need be, to do a piece of work: its `own`, or
    /// another model's that made nothing of a turn.  Standing in does not
    /// count as being needed: a model loaded for one such turn is let go as
    /// one loaded on a guess is.
    pub fn ask(&mut self, own: bool) -> Option<&mut T> {
        if own { self.needed() }
        self.consult()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    const STAYS: Stays = Stays { needed: 600.0, tried: 60.0 };

    fn counted(result: Result<u32, String>) -> (Later<u32>, Rc<Cell<u32>>) {
        let calls = Rc::new(Cell::new(0));
        let c = calls.clone();
        (Later::new("test", move || { c.set(c.get() + 1); result.clone() }), calls)
    }

    #[test]
    fn nothing_is_loaded_until_it_is_needed() {
        let (m, calls) = counted(Ok(7));
        assert!(m.installed());
        assert_eq!(calls.get(), 0);
    }

    #[test]
    fn it_is_loaded_once_and_kept() {
        let (mut m, calls) = counted(Ok(7));
        assert_eq!(m.get().copied(), Some(7));
        assert_eq!(m.get().copied(), Some(7));
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn a_model_that_fails_to_load_is_not_tried_again() {
        let (mut m, calls) = counted(Err("broken".into()));
        assert_eq!(m.get(), None);
        assert_eq!(m.get(), None);
        assert_eq!(calls.get(), 1);
        assert!(!m.installed());
    }

    #[test]
    fn a_model_not_needed_for_ten_minutes_of_talk_is_let_go_and_comes_back() {
        let (mut m, calls) = counted(Ok(7));
        m.get();
        m.rest(20.0, STAYS);                          // the turn it was needed for
        for _ in 0..29 { m.rest(20.0, STAYS) }        // 580 s of talk that other models took
        assert!(m.loaded(), "not yet ten minutes of talk without it");
        m.rest(20.0, STAYS);
        assert!(!m.loaded());
        assert!(m.installed(), "it can be loaded again");
        assert_eq!(m.get().copied(), Some(7));
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn a_model_that_was_needed_and_is_then_only_consulted_is_let_go() {
        let (mut m, calls) = counted(Ok(7));
        m.get();
        m.rest(20.0, STAYS);
        for _ in 0..29 {
            assert_eq!(m.consult().copied(), Some(7));
            m.rest(20.0, STAYS);
        }
        assert!(m.loaded());
        m.consult();
        m.rest(20.0, STAYS);
        assert!(!m.loaded(), "asked at every turn, and what it said was no longer used");
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn a_model_never_needed_since_it_was_loaded_is_let_go_after_a_minute() {
        let (mut m, _) = counted(Ok(7));
        m.consult();                                  // loaded on a guess that came to nothing
        m.rest(20.0, STAYS);
        m.rest(20.0, STAYS);
        assert!(m.loaded(), "not yet a minute of talk");
        m.rest(20.0, STAYS);
        assert!(!m.loaded(), "it held its memory for ten minutes on one wrong guess");
    }

    #[test]
    fn a_model_needed_again_after_it_was_let_go_stays_as_one_that_is_needed() {
        let (mut m, _) = counted(Ok(7));
        m.consult();
        for _ in 0..3 { m.rest(20.0, STAYS) }
        assert!(!m.loaded());
        m.get();
        for _ in 0..10 { m.rest(20.0, STAYS) }
        assert!(m.loaded());
    }

    #[test]
    fn a_consulted_model_whose_answer_is_used_stays() {
        let (mut m, _) = counted(Ok(7));
        for _ in 0..40 {
            m.consult();
            m.needed();
            m.rest(20.0, STAYS);
        }
        assert!(m.loaded());
    }

    #[test]
    fn a_model_loaded_again_is_not_let_go_at_the_next_turn() {
        let (mut m, calls) = counted(Ok(7));
        m.get();
        for _ in 0..31 { m.rest(20.0, STAYS) }
        assert!(!m.loaded());
        m.consult();
        m.rest(20.0, STAYS);
        assert!(m.loaded(), "let go after one turn, it would be loaded again at every turn");
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn a_model_that_only_stands_in_for_another_is_let_go_after_a_minute() {
        let (mut m, calls) = counted(Ok(7));
        assert_eq!(m.ask(false).copied(), Some(7));
        for _ in 0..3 { m.rest(20.0, STAYS) }
        assert!(!m.loaded(), "it read one turn that another model made nothing of");
        assert_eq!(m.ask(false).copied(), Some(7), "and comes back for the next");
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn a_model_asked_to_do_its_own_work_stays_as_one_that_is_needed() {
        let (mut m, _) = counted(Ok(7));
        m.ask(true);
        for _ in 0..10 { m.rest(20.0, STAYS) }
        assert!(m.loaded());
    }

    #[test]
    fn a_model_in_use_stays() {
        let (mut m, calls) = counted(Ok(7));
        for _ in 0..3 {
            m.get();
            m.rest(20.0, STAYS);
            m.rest(500.0, STAYS);
        }
        assert!(m.loaded());
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn a_model_that_was_never_loaded_has_nothing_to_let_go() {
        let (mut m, calls) = counted(Ok(7));
        m.rest(5000.0, STAYS);
        assert!(m.installed());
        assert_eq!(calls.get(), 0);
    }

    #[test]
    fn no_model_is_never_installed() {
        let mut m: Later<u32> = Later::none();
        assert!(!m.installed());
        assert_eq!(m.get(), None);
    }
}
