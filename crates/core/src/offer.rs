//! The two questions Elg asks about a call, and when: "Take notes of this call?" when a call
//! app takes the microphone, and "Has the call ended?" while Elg listens.  Elg never starts
//! listening unasked and never stops by itself: it asks, and not too often.
use std::time::{Duration, Instant};

/// How long an offer waits for its answer before it is made once more.
const AGAIN: Duration = Duration::from_secs(60);
/// How long both sides are silent before Elg asks whether the meeting is over.
const QUIET: Duration = Duration::from_secs(10 * 60);
/// Once that was asked, how long before it is asked again.
const BETWEEN: Duration = Duration::from_secs(30 * 60);

/// "Take notes of this call?"  Asked when a call app takes the microphone, and once more a
/// minute later while it still has it and nobody answered.  Never more than twice for a call.
#[derive(Debug, Default)]
pub struct Offer { call: Option<String>, asked: u8, last: Option<Instant> }

impl Offer {
    /// `caller` is the call app that has the microphone at `now`.  True when it is time to ask.
    pub fn ask(&mut self, caller: Option<&str>, now: Instant) -> bool {
        if self.call.as_deref() != caller { *self = Offer { call: caller.map(str::to_string), ..Offer::default() } }
        let due = caller.is_some() && match (self.asked, self.last) {
            (0, _) => true,
            (1, Some(then)) => now.duration_since(then) >= AGAIN,
            _ => false,
        };
        if due { self.asked += 1; self.last = Some(now) }
        due
    }

    /// It was answered, with yes or with "Not now": this call is not asked about again.
    pub fn answered(&mut self) { if self.asked > 0 { self.asked = 2 } }
}

/// "Has the call ended?"  Asked once when the call app lets go of the microphone, and when
/// nobody on either side has said anything for ten minutes, in a room as well; once asked, not
/// again for half an hour.  The answer is the user's.
#[derive(Debug, Default)]
pub struct Ended { left: bool, last: Option<Instant> }

impl Ended {
    /// Whether the question still stands: the call app back at the microphone, or a word
    /// from anybody, takes it away.
    pub fn stands(left: bool, quiet: Duration) -> bool { left || quiet >= QUIET }

    /// `left`: the call app has let go of the microphone.  `quiet`: for how long nobody has
    /// said anything.  True when it is time to ask.
    pub fn ask(&mut self, left: bool, quiet: Duration, now: Instant) -> bool {
        let rested = self.last.is_none_or(|then| now.duration_since(then) >= BETWEEN);
        let due = (left && !self.left) || (quiet >= QUIET && rested);
        self.left |= left;
        if due { self.last = Some(now) }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: Duration = Duration::from_secs(60);

    #[test]
    fn the_offer_is_made_when_a_call_starts_and_once_more_a_minute_later() {
        let (mut offer, start) = (Offer::default(), Instant::now());
        assert!(!offer.ask(None, start), "nobody has the microphone");
        assert!(offer.ask(Some("Zoom"), start));
        assert!(!offer.ask(Some("Zoom"), start + Duration::from_secs(3)));
        assert!(!offer.ask(Some("Zoom"), start + Duration::from_secs(57)));
        assert!(offer.ask(Some("Zoom"), start + MIN), "not answered, and the call is still on");
        assert!(!offer.ask(Some("Zoom"), start + 2 * MIN), "never more than twice");
        assert!(!offer.ask(Some("Zoom"), start + 60 * MIN));
        // The next call is another question.
        assert!(!offer.ask(None, start + 61 * MIN));
        assert!(offer.ask(Some("Zoom"), start + 62 * MIN));
        // And so is another app taking the microphone.
        assert!(offer.ask(Some("Teams"), start + 62 * MIN + Duration::from_secs(3)));
    }

    #[test]
    fn an_offer_that_was_answered_is_not_made_again() {
        let (mut offer, start) = (Offer::default(), Instant::now());
        assert!(offer.ask(Some("Zoom"), start));
        offer.answered();
        assert!(!offer.ask(Some("Zoom"), start + MIN));
        assert!(!offer.ask(Some("Zoom"), start + 5 * MIN));
        // A call that began while a meeting was open was never asked about: answered or not, it is asked once.
        let mut offer = Offer::default();
        offer.answered();
        assert!(offer.ask(Some("Zoom"), start));
    }

    #[test]
    fn whether_the_call_has_ended_is_asked_when_the_app_lets_go_and_when_it_is_quiet_for_long() {
        let (mut ended, start, none) = (Ended::default(), Instant::now(), Duration::ZERO);
        assert!(!ended.ask(false, none, start));
        assert!(ended.ask(true, none, start + MIN), "the call app let go of the microphone");
        assert!(!ended.ask(true, none, start + 2 * MIN), "once for that");
        // Ten minutes without a word from anybody, in a room as well: but not so soon after the last time.
        assert!(!ended.ask(false, 10 * MIN, start + 12 * MIN));
        assert!(ended.ask(false, 29 * MIN, start + 31 * MIN), "half an hour after it was asked");
        assert!(!ended.ask(false, 40 * MIN, start + 42 * MIN));
        assert!(ended.ask(false, 59 * MIN, start + 61 * MIN), "and at most every half hour from then on");
        assert!(Ended::stands(true, none) && Ended::stands(false, 10 * MIN));
        assert!(!Ended::stands(false, 9 * MIN), "somebody spoke, and no call app has left");
        // A meeting in a room, where no call app ever had the microphone.
        let mut room = Ended::default();
        assert!(!room.ask(false, 9 * MIN, start + 9 * MIN));
        assert!(room.ask(false, 10 * MIN, start + 10 * MIN));
        assert!(!room.ask(false, 11 * MIN, start + 11 * MIN));
        assert!(!room.ask(false, MIN, start + 45 * MIN), "they are talking again");
        assert!(room.ask(false, 10 * MIN, start + 55 * MIN));
    }
}
