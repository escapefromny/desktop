//! What snake knows of cabbie's chords, per app, for the current cabbie
//! owner and keymap generation, and the lookups in flight.
//!
//! Pure bookkeeping, under one std mutex held only for these steps: the
//! calls to cabbie happen outside it. Every invalidation (a new keymap
//! generation, a new owner, a Status without a generation) bumps `epoch`,
//! and a lookup that started under an older epoch is dropped when it
//! lands, so a chord from before a reload is never cached after it.

use std::collections::{BTreeSet, HashMap};

/// The app cabbie is asked about: (app_id, wm_class).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct App {
    pub(crate) app_id: String,
    pub(crate) wm_class: String,
}

impl App {
    /// The app of a focus. FocusChanged carries no WM class: the app id
    /// it does carry is the GTK application id or, failing that, the WM
    /// class, so it stands in for both.
    pub(crate) fn of(app_id: &str) -> Self {
        App {
            app_id: app_id.into(),
            wm_class: app_id.into(),
        }
    }
}

/// How many apps' chords are kept; past it the cache starts over.
pub(crate) const MAX_APPS: usize = 64;

/// What one DisplayChords call gave.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Outcome {
    /// One chord per accelerator asked, in order; "" for none.
    Chords(Vec<String>),
    /// The owner has no DisplayChords (an older cabbie).
    UnknownMethod,
    /// No owner, an error, no reply in time, or a reply of the wrong
    /// length: the raw accelerators are shown until the next invalidation.
    Failed,
}

/// A lookup snake started and has not landed yet.
#[derive(Debug)]
struct Flight {
    id: u64,
    app: App,
    accels: BTreeSet<String>,
    done: async_channel::Receiver<()>,
    /// The focus generation whose menu open stopped waiting for it.
    notify: Option<u64>,
}

/// A lookup to make: the caller calls cabbie with `accels`, then `land`s
/// the outcome and drops `done`, which wakes everyone waiting on it.
#[derive(Debug)]
pub(crate) struct Start {
    pub(crate) id: u64,
    pub(crate) epoch: u64,
    pub(crate) app: App,
    pub(crate) accels: Vec<String>,
    pub(crate) done: async_channel::Sender<()>,
}

/// What `plan` found for a set of accelerators.
#[derive(Debug, Default)]
pub(crate) struct Plan {
    /// A new lookup for those not cached nor already being looked up.
    pub(crate) start: Option<Start>,
    /// The lookups to wait for (the new one included), by id, with the
    /// receivers that close when each lands.
    pub(crate) wait: Vec<(u64, async_channel::Receiver<()>)>,
}

/// What landing a lookup did.
#[derive(Debug, PartialEq)]
pub(crate) struct Landed {
    /// The outcome was kept (its epoch is the current one).
    pub(crate) kept: bool,
    /// The focus generation to raise MenusChanged for: a menu open
    /// answered without this lookup, and it brought a chord to show.
    pub(crate) notify: Option<u64>,
}

/// What a keymap generation read from Status changes.
#[derive(Debug, PartialEq)]
pub(crate) enum StatusEffect {
    /// The same generation: nothing.
    Same,
    /// A new generation: the cache was cleared; MenusChanged follows.
    Changed,
    /// No generation in Status (or no Status): cleared, no MenusChanged.
    Cleared,
}

#[derive(Debug, Default)]
pub(crate) struct Cache {
    epoch: u64,
    next_id: u64,
    generation: Option<u64>,
    /// The current owner has no DisplayChords; cleared on an owner change.
    no_method: bool,
    /// Per app: accelerator → chord ("" for none, or not known).
    apps: HashMap<App, HashMap<String, String>>,
    flights: Vec<Flight>,
    /// The last focus generation a late lookup raised MenusChanged for.
    notified: Option<u64>,
}

impl Cache {
    #[cfg(test)]
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch
    }

    /// The chord cached for `accel` (GTK syntax) of `app`.
    pub(crate) fn chord(&self, app: &App, accel: &str) -> Option<&str> {
        self.apps.get(app)?.get(accel).map(String::as_str)
    }

    /// Plans the lookup of `accels` (GTK syntax) for `app`: nothing when
    /// all are cached or the owner has no DisplayChords; otherwise the
    /// lookups in flight that cover some of them, and a new one for the
    /// rest.
    pub(crate) fn plan(&mut self, app: &App, accels: &[String]) -> Plan {
        let mut plan = Plan::default();
        if self.no_method {
            return plan;
        }
        let mut rest: Vec<String> = Vec::new();
        for accel in accels {
            if self.chord(app, accel).is_some() || rest.contains(accel) {
                continue;
            }
            match self
                .flights
                .iter()
                .find(|f| f.app == *app && f.accels.contains(accel))
            {
                Some(f) if !plan.wait.iter().any(|(id, _)| *id == f.id) => {
                    plan.wait.push((f.id, f.done.clone()))
                }
                Some(_) => {}
                None => rest.push(accel.clone()),
            }
        }
        if rest.is_empty() {
            return plan;
        }
        self.next_id += 1;
        let (tx, rx) = async_channel::bounded(1);
        let id = self.next_id;
        self.flights.push(Flight {
            id,
            app: app.clone(),
            accels: rest.iter().cloned().collect(),
            done: rx.clone(),
            notify: None,
        });
        plan.wait.push((id, rx));
        plan.start = Some(Start {
            id,
            epoch: self.epoch,
            app: app.clone(),
            accels: rest,
            done: tx,
        });
        plan
    }

    /// A menu open of focus `focus` stopped waiting for the lookups `ids`:
    /// those still in flight raise MenusChanged when they land.
    pub(crate) fn stopped_waiting(&mut self, ids: &[u64], focus: u64) {
        for f in self.flights.iter_mut().filter(|f| ids.contains(&f.id)) {
            f.notify = Some(focus);
        }
    }

    /// Keeps the outcome of the lookup `start` began, unless an
    /// invalidation came since it started.
    pub(crate) fn land(
        &mut self,
        id: u64,
        epoch: u64,
        app: &App,
        accels: &[String],
        outcome: Outcome,
    ) -> Landed {
        let notify = match self.flights.iter().position(|f| f.id == id) {
            Some(i) => self.flights.remove(i).notify,
            None => None,
        };
        if epoch != self.epoch {
            return Landed {
                kept: false,
                notify: None,
            };
        }
        let chords = match outcome {
            Outcome::Chords(chords) if chords.len() == accels.len() => chords,
            Outcome::UnknownMethod => {
                self.no_method = true;
                return Landed {
                    kept: true,
                    notify: None,
                };
            }
            Outcome::Chords(_) | Outcome::Failed => vec![String::new(); accels.len()],
        };
        let shows = chords.iter().any(|c| !c.is_empty());
        if !self.apps.contains_key(app) && self.apps.len() >= MAX_APPS {
            self.apps.clear();
        }
        let known = self.apps.entry(app.clone()).or_default();
        known.extend(accels.iter().cloned().zip(chords));
        let notify = notify.filter(|focus| shows && self.notified != Some(*focus));
        if notify.is_some() {
            self.notified = notify;
        }
        Landed { kept: true, notify }
    }

    /// Forgets every chord and every lookup in flight.
    fn invalidate(&mut self) {
        self.epoch += 1;
        self.apps.clear();
        self.flights.clear();
    }

    /// cabbie's owner changed (appeared, vanished or was replaced): all
    /// is forgotten, the new owner may have DisplayChords, and its
    /// generation is not known yet.
    pub(crate) fn owner_changed(&mut self) {
        self.invalidate();
        self.no_method = false;
        self.generation = None;
    }

    /// The generation of the current owner, read without a change to
    /// report (at start, and after an owner change).
    pub(crate) fn prime(&mut self, generation: Option<u64>) {
        self.generation = generation;
    }

    /// A Status read after StatusChanged gave `generation`.
    pub(crate) fn status(&mut self, generation: Option<u64>) -> StatusEffect {
        match generation {
            None => {
                self.invalidate();
                self.generation = None;
                StatusEffect::Cleared
            }
            Some(g) if self.generation == Some(g) => StatusEffect::Same,
            Some(g) => {
                self.invalidate();
                self.generation = Some(g);
                StatusEffect::Changed
            }
        }
    }
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "cache_late_tests.rs"]
mod late_tests;
