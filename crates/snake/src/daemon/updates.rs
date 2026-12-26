//! Frame first (R4-1, B1-12): the AT-SPI reads a focus started, awaited
//! off the FocusChanged call, and the update they may give.
//!
//! When the reads land (each within `LATE_REPLY_CAP`), snake builds the
//! context and the reply the focus would have got with them, and compares
//! that with what FocusChanged returns for the installed context (the
//! reply, the step and the keystroke convention; a step or convention
//! change alters what the menus show when opened even where the bar's
//! labels stay the same). Only when it differs, and the focus is still
//! current (`late_reads::same_focus`), is the result kept for the
//! extension's refetch and MenusChanged emitted. A result for a focus that
//! is no longer current is dropped. While an earlier result of the same
//! focus still waits for its refetch, a newer one replaces it without a
//! second MenusChanged.
//!
//! A focus answered from A1's cached walk (B1-13, R4-2) has a second
//! result: the walk A1 makes next. When its action set differs from the
//! answer's, it is offered the same way, against what the focus (or its
//! refetch) was then sent. So a focus gets two updates at most: its reads,
//! then the walk. Neither the refetch nor a late harvest's starts a read.

use std::sync::Arc;

use futures_lite::future;

use crate::app_call::{within, LATE_REPLY_CAP};
use crate::atspi::gtk3::Gtk3Menu;
use crate::atspi::WindowInfo;
use crate::resolve::harvested::Harvested;
use crate::resolve::Step;
use crate::state::FrameContext;

use super::a11y::{ActionsRead, LateRead};
use super::late_reads::{emit_menus_changed, same_focus, settled, Kept};
use super::Daemon;

/// The AT-SPI reads a focus started, still running, and the harvest
/// resolution used beside them.
pub(crate) struct Pending {
    /// G1's menus (steps 3 to 5 only).
    pub(crate) menus: Option<LateRead<Vec<Gtk3Menu>>>,
    /// A1's action names, and its background walk's.
    pub(crate) actions: Option<ActionsRead>,
    pub(crate) harvest: Option<Arc<Harvested>>,
}

/// What `Daemon::offer_update` did.
#[derive(Debug, PartialEq)]
pub(crate) enum Offered {
    /// The focus is no longer current: nothing kept, nothing emitted.
    MovedOn,
    /// What FocusChanged returns is unchanged: nothing to send.
    Same,
    /// Kept, and MenusChanged emitted.
    Emitted,
    /// Kept in place of an earlier result whose refetch is still due.
    Replaced,
}

async fn settle<T>(read: Option<LateRead<T>>) -> Option<T> {
    within(LATE_REPLY_CAP, read?).await.flatten()
}

impl Daemon {
    /// Awaits, off the FocusChanged call, the reads `pending` that focus
    /// `ctx` started, and offers their result as an update.
    pub(super) fn watch_reads(&self, ctx: &FrameContext, pending: Pending) {
        let daemon = Daemon {
            state: self.state.clone(),
        };
        let (origin, window) = (ctx.origin, ctx.window.clone());
        self.state.tokio_handle.spawn(async move {
            let Pending {
                menus,
                actions,
                harvest,
            } = pending;
            let (answer, walk) = match actions {
                Some(ActionsRead { answer, walk }) => (Some(answer), Some(walk)),
                None => (None, None),
            };
            let (menus, actions) = future::zip(settle(menus), settle(answer)).await;
            let kept = Kept { menus, actions };
            let first = daemon
                .offer_update(origin, &window, harvest.as_ref(), kept.clone())
                .await;
            if first == Offered::MovedOn {
                return;
            }
            // B1-13: the walk after a focus answered from the cache. Its
            // update follows the same rules: the second and last one for
            // this focus.
            let Some(walked) = settle(walk).await else {
                return;
            };
            if kept.actions.as_ref() == Some(&walked) {
                println!("  [late] the background walk found the same actions");
                return;
            }
            let kept = Kept {
                actions: Some(walked),
                ..kept
            };
            daemon
                .offer_update(origin, &window, harvest.as_ref(), kept)
                .await;
        });
    }

    /// Offers `kept`, read for focus `origin` of `window`, as an update
    /// (see the module doc).
    pub(super) async fn offer_update(
        &self,
        origin: u64,
        window: &WindowInfo,
        harvest: Option<&Arc<Harvested>>,
        kept: Kept,
    ) -> Offered {
        let (seq, current) = settled(&self.state).await;
        if !same_focus(seq, &current, origin, window) {
            println!("  [late] the AT-SPI reads came after focus moved on");
            return Offered::MovedOn;
        }
        let mut updated = current.clone();
        self.apply_reads(&mut updated, &kept, harvest.cloned())
            .await;
        if !self.state.late_reads.lock().unwrap().is_due(origin, window) {
            let (was, now) = (
                self.focus_reply(&current).await.1.to_json(),
                self.focus_reply(&updated).await.1.to_json(),
            );
            if was == now
                && current.step == updated.step
                && current.convention == updated.convention
            {
                // Kept all the same, for a refetch a late harvest asks for.
                self.state
                    .late_reads
                    .lock()
                    .unwrap()
                    .landed(origin, window, kept);
                println!(
                    "  [late] the AT-SPI reads keep the frame (step {})",
                    updated.step.name()
                );
                return Offered::Same;
            }
        }
        // Building the frame took time: check again.
        let (seq, current) = settled(&self.state).await;
        if !same_focus(seq, &current, origin, window) {
            println!("  [late] the AT-SPI reads came after focus moved on");
            return Offered::MovedOn;
        }
        let armed = {
            let mut late = self.state.late_reads.lock().unwrap();
            late.landed(origin, window, kept);
            late.arm(origin, window)
        };
        if !armed {
            println!(
                "  [late] newer AT-SPI reads for the refetch still due (step {})",
                updated.step.name()
            );
            return Offered::Replaced;
        }
        println!(
            "  [late] the AT-SPI reads change the frame (step {}): emitting MenusChanged",
            updated.step.name()
        );
        emit_menus_changed(&self.state).await;
        Offered::Emitted
    }

    /// `ctx` as its focus would be with the reads `kept`: a curated menu
    /// with the actions read; steps 3 to 5 picked again.
    async fn apply_reads(
        &self,
        ctx: &mut FrameContext,
        kept: &Kept,
        harvest: Option<Arc<Harvested>>,
    ) {
        if ctx.step == Step::Curated {
            ctx.focus_actions = kept.actions.clone();
            return;
        }
        self.pick_step(ctx, kept.menus.as_deref(), kept.actions.clone(), harvest)
            .await;
    }
}
