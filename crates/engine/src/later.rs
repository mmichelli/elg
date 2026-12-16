//! A model loaded the first time a meeting needs it.  Most meetings never
//! need most models: memory goes to the ones that are used.

pub struct Later<T> {
    what: &'static str,
    load: Option<Box<dyn FnMut() -> Result<T, String>>>,
    model: Option<T>,
}

impl<T> Later<T> {
    pub fn new(what: &'static str, load: impl FnMut() -> Result<T, String> + 'static) -> Self {
        Later { what, load: Some(Box::new(load)), model: None }
    }

    pub fn none() -> Self { Later { what: "", load: None, model: None } }

    /// Loaded now, for a model the meeting is known to need.
    pub fn now(mut self) -> Self { self.get(); self }

    /// There, or still to load.  A model that failed to load is not.
    pub fn installed(&self) -> bool { self.model.is_some() || self.load.is_some() }

    pub fn get(&mut self) -> Option<&mut T> {
        if self.model.is_none() {
            let mut load = self.load.take()?;
            match load() {
                Ok(m) => { eprintln!("elg-engine: loaded {}", self.what); self.model = Some(m) }
                Err(e) => eprintln!("elg-engine: {} could not be loaded: {e}", self.what),
            }
        }
        self.model.as_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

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
    fn no_model_is_never_installed() {
        let mut m: Later<u32> = Later::none();
        assert!(!m.installed());
        assert_eq!(m.get(), None);
    }
}
