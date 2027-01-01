// Which screen is looked at, ported from app/share.js (MIT). A choice lasts until quit.
// Not used by the engine yet. Left out: the X11 parts.

const MISSING: &str = "Choose a screen in Settings \u{203a} More."; // shown when the screen is gone
const SAFE: i64 = (1 << 53) - 1; // the largest number the original accepts

/// One screen.
#[derive(Clone, PartialEq, Debug)]
pub struct Display {
    pub id: i64,       // its number
    pub label: String, // its name
    pub width: i32,    // dots across
    pub height: i32,   // dots down
}

/// The screens there are now.
pub struct Screens {
    pub all: Vec<Display>, // every screen
    pub primary: i64,      // the main one's number
}

/// One picture source the system offers.
#[derive(Clone, PartialEq, Debug)]
pub struct Source {
    pub id: String,         // such as "screen:0:0"
    pub display_id: String, // which screen, empty when unknown
}

/// One line of the screen list. `id` None = "automatic".
pub struct Choice {
    pub id: Option<i64>, // the screen
    pub main: bool,      // is it the main one?
    pub label: String,   // its name
    pub selected: bool,  // is it picked?
}

/// The person's choice.
#[derive(Default)] // starts as automatic
pub struct WorkScreen {
    id: Option<i64>,       // the chosen screen
    followed: Option<i64>, // where the work moved to while automatic
    disconnected: bool,    // the chosen screen was unplugged
}

// The one screen with this number, if the number is usable and not shared.
fn unique(screens: &Screens, id: i64) -> Option<&Display> {
    if !(-SAFE..=SAFE).contains(&id) || id == -1 || id == -10 {
        return None; // not a real number
    }
    let mut found = screens.all.iter().filter(|d| d.id == id); // all with this number
    let first = found.next()?; // none: nothing
    found.next().is_none().then_some(first) // two: nothing
}

impl WorkScreen {
    pub fn automatic(&self) -> bool {
        self.id.is_none() // nothing chosen
    }

    /// The list to show. Empty when there is nothing to choose.
    pub fn options(&self, screens: &Screens) -> Vec<Choice> {
        if screens.all.len() < 2 && self.automatic() {
            return Vec::new(); // one screen only
        }
        let mut list: Vec<Choice> = screens
            .all
            .iter()
            .filter(|d| unique(screens, d.id).is_some()) // only clear numbers
            .map(|d| Choice {
                id: Some(d.id),
                main: d.id == screens.primary,
                label: d.label.clone(),
                selected: !self.disconnected && self.id == Some(d.id),
            })
            .collect();
        list.sort_by_key(|c| !c.main); // the main screen first
        list.insert(0, Choice { id: None, main: false, label: String::new(), selected: self.automatic() }); // "automatic" on top
        list
    }

    /// Take the person's pick.
    pub fn choose(&mut self, screens: &Screens, id: Option<i64>) -> Result<(), &'static str> {
        if !self.options(screens).iter().any(|c| c.id == id) {
            return Err(MISSING); // not on the list
        }
        self.id = id; // remember it
        self.followed = None; // forget where we followed to
        self.disconnected = false; // it is there
        Ok(())
    }

    /// Work on this screen from now on, unless one was chosen. True = another than before.
    pub fn follow(&mut self, screens: &Screens, id: i64) -> bool {
        if !self.automatic() || unique(screens, id).is_none() || self.display(screens).is_ok_and(|d| d.id == id) {
            return false; // nothing changes
        }
        self.followed = Some(id); // move there
        true
    }

    /// A screen was unplugged.
    pub fn removed(&mut self, id: i64) {
        if self.id == Some(id) {
            self.disconnected = true; // never use a replacement unasked
        }
        if self.followed == Some(id) {
            self.followed = None; // back to the main screen
        }
    }

    /// The screen to work on.
    pub fn display<'a>(&self, screens: &'a Screens) -> Result<&'a Display, &'static str> {
        match self.id {
            None => self
                .followed
                .and_then(|id| unique(screens, id)) // where we followed to
                .or_else(|| screens.all.iter().find(|d| d.id == screens.primary)) // else the main one
                .ok_or(MISSING),
            Some(id) => unique(screens, id).filter(|_| !self.disconnected).ok_or(MISSING), // the chosen one
        }
    }

    /// The picture source of that screen. `number` asks Windows for a screen's number.
    pub fn source(
        &self,
        screens: &Screens,
        sources: &[Source],
        number: Option<&dyn Fn(&Display) -> Option<i64>>,
    ) -> Result<Option<Source>, &'static str> {
        let display = self.display(screens)?; // the screen wanted
        let id = display.id; // its number
        if sources.len() == 1 && sources[0].display_id.is_empty() && (screens.all.len() > 1 || id != screens.primary) {
            return Ok(None); // one unnamed source could be any screen
        }
        if let Some(ask) = number {
            if unlisted(sources, &screens.all, id) {
                return Ok(numbered(sources, ask(display))); // ask for it by number
            }
        }
        let ask = || number.filter(|_| sources.len() == screens.all.len()).and_then(|f| f(display)); // only with a full list
        Ok(primary_source(sources, id, ask))
    }
}

// Windows may list only some screens (two graphics cards). Is ours the missing one?
fn unlisted(sources: &[Source], displays: &[Display], id: i64) -> bool {
    let names: std::collections::HashSet<&str> = sources.iter().map(|s| s.display_id.as_str()).collect(); // the listed ones
    !sources.is_empty()
        && names.len() == sources.len() // no name twice
        && !names.contains(id.to_string().as_str()) // ours is not there
        && names.iter().all(|n| displays.iter().any(|d| d.id.to_string() == *n)) // all others are real
}

// A source asked for by Windows' own number.
fn numbered(sources: &[Source], number: Option<i64>) -> Option<Source> {
    let number = number.filter(|n| (-SAFE..=SAFE).contains(n))?; // a usable number
    let id = format!("screen:{number}:0"); // its source name
    let plain = sources.iter().all(|s| screen_number(&s.id).is_some()); // all others look normal
    let free = sources.iter().all(|s| s.id != id); // nobody has this name
    (plain && free).then(|| Source { id, display_id: String::new() })
}

// The number inside "screen:<number>:0".
fn screen_number(id: &str) -> Option<i64> {
    let digits = id.strip_prefix("screen:")?.strip_suffix(":0")?; // the middle
    let clean = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) && (digits == "0" || !digits.starts_with('0')); // no leading zero
    clean.then(|| digits.parse().ok()).flatten().filter(|n| *n <= SAFE)
}

/// Pick the source of screen `id`. Nothing when it is not clear which one it is.
pub fn primary_source(sources: &[Source], id: i64, number: impl FnOnce() -> Option<i64>) -> Option<Source> {
    let only = |list: Vec<&Source>| (list.len() == 1).then(|| list[0].clone()); // exactly one
    let named: Vec<&Source> = sources.iter().filter(|s| s.display_id == id.to_string()).collect(); // named for us
    if !named.is_empty() {
        return only(named); // two claims = nothing
    }
    if sources.len() <= 1 {
        return sources.first().filter(|s| s.display_id.is_empty()).cloned(); // a lone unnamed one
    }
    if sources.iter().any(|s| !s.display_id.is_empty()) {
        return None; // others are named, ours is not
    }
    let mut screens = std::collections::HashMap::new(); // number -> source
    for source in sources {
        let index = screen_number(&source.id)?; // every one must be clear
        if screens.insert(index, source).is_some() {
            return None; // the same number twice
        }
    }
    screens.get(&number()?).map(|s| (*s).clone()) // Windows' number decides
}

/// Finding screens takes a moment; Stop or a screen change must cancel it.
#[derive(Default)] // starts at session 0
pub struct Share {
    session: u64, // counts the cancels
}

impl Share {
    pub fn begin(&self) -> u64 {
        self.session // remember when the search began
    }

    pub fn end(&mut self) {
        self.session += 1; // cancel what is under way
    }

    pub fn answer(&self, mine: u64, found: Option<Source>) -> Option<Source> {
        found.filter(|_| mine == self.session) // nothing when cancelled
    }
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the code above

    // Two screens, the second is the main one.
    fn two() -> Screens {
        let screen = |id| Display { id, label: String::new(), width: 100, height: 100 }; // a plain screen
        Screens { all: vec![screen(1), screen(2)], primary: 2 }
    }

    // A source with these two names.
    fn source(id: &str, display_id: &str) -> Source {
        Source { id: id.into(), display_id: display_id.into() }
    }

    #[test]
    fn chooses_follows_and_loses_screens() {
        let screens = two(); // the screens
        let mut work = WorkScreen::default(); // automatic
        assert_eq!(work.display(&screens).unwrap().id, 2); // the main one
        assert!(work.follow(&screens, 1)); // move
        assert!(!work.follow(&screens, 1)); // already there
        assert_eq!(work.options(&screens)[1].id, Some(2)); // main listed first
        assert!(work.choose(&screens, Some(9)).is_err()); // unknown
        work.choose(&screens, Some(1)).unwrap(); // pick the first
        work.removed(1); // unplug it
        assert_eq!(work.display(&screens), Err(MISSING)); // no replacement
    }

    #[test]
    fn picks_only_a_clear_source() {
        let named = [source("screen:0:0", "1"), source("screen:1:0", "2")]; // both named
        let work = WorkScreen::default(); // main screen = 2
        assert_eq!(work.source(&two(), &named, None).unwrap(), Some(named[1].clone())); // by name
        let blank = [source("screen:5:0", ""), source("screen:7:0", "")]; // unnamed
        assert_eq!(primary_source(&blank, 2, || Some(7)), Some(blank[1].clone())); // by number
        assert_eq!(primary_source(&blank, 2, || None), None); // no number
        assert_eq!(primary_source(&[blank[0].clone(), source("screen:0:1", "")], 2, || Some(5)), None); // odd name
        let partial = [source("screen:0:0", "1")]; // Windows left ours out
        let ask = |_: &Display| Some(9); // its number
        assert_eq!(work.source(&two(), &partial, Some(&ask)).unwrap(), Some(source("screen:9:0", ""))); // asked for by number
    }

    #[test]
    fn a_stop_cancels_the_search() {
        let mut share = Share::default(); // fresh
        let mine = share.begin(); // search starts
        share.end(); // Stop
        assert_eq!(share.answer(mine, Some(source("screen:0:0", ""))), None); // dropped
    }
}
