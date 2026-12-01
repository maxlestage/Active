//! Tentative values shown while an action runs: [`optimistic`] (React 19's `useOptimistic`,
//! Solid 2.0's `createOptimistic`).

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use crate::reactive::{State, batch, untrack, use_state};
use crate::resource::{Task, spawn};

/// A tentative change, replayed on the real value as long as its action runs.
type Change<T> = Rc<dyn Fn(&mut T)>;

/// The changes of the actions still running, in the order they started.
struct Tentative<T> {
    next: u64,
    changes: Vec<(u64, Change<T>)>,
}

/// A [`State`] seen with the tentative changes of the actions still running: made by
/// [`optimistic`]. `Copy`, like a [`State`].
pub struct Optimistic<T> {
    base: State<T>,
    tentative: State<Tentative<T>>,
}

impl<T> Clone for Optimistic<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Optimistic<T> {}

impl<T> std::fmt::Debug for Optimistic<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Optimistic")
            .field("base", &self.base)
            .finish()
    }
}

/// Shows the result of an action before it is confirmed, and drops it when the action
/// settles: React 19's `useOptimistic`, Solid 2.0's `createOptimistic`.
///
/// `base` holds the real value (what the server confirmed). [`Optimistic::run`] applies a
/// tentative change at once and starts the action, a future; while it runs, the
/// `Optimistic` reads as the real value **with** the change (a like counted, a message in
/// the list, a box checked). When the future ends, successful or not, the change is dropped
/// and the real value shows again: the action writes the confirmed value into `base` on
/// success, and on failure there is nothing to undo.
///
/// Changes are closures, replayed on the real value whenever it changes while their action
/// runs (React's reducer): a like added while the list reloads stays added. Several actions
/// can run at once; each drops its own change.
///
/// For data loaded with [`use_query`](crate::use_query), the cache has its own optimistic
/// updates: [`set_query_data`](crate::set_query_data) before
/// [`Mutation::mutate`](crate::Mutation::mutate).
///
/// ```
/// use active::{html::*, optimistic, use_state};
///
/// async fn like(post: u32) -> Result<u32, String> {
///     // `Request::post(&format!("/api/posts/{post}/like")).send().await` …
///     Ok(42)
/// }
///
/// let likes = use_state(41u32);
/// let shown = optimistic(likes);
/// let button = button()
///     .on_click(move |_| {
///         shown.run(|n| *n += 1, async move {
///             if let Ok(n) = like(7).await
///                 && likes.is_alive()
///             {
///                 likes.set(n);
///             }
///         })
///     })
///     .class_if("saving", move || shown.is_pending())
///     .text_dyn(move || format!("♥ {}", shown.get()));
/// ```
pub fn optimistic<T: 'static>(base: State<T>) -> Optimistic<T> {
    Optimistic {
        base,
        tentative: use_state(Tentative {
            next: 0,
            changes: Vec::new(),
        }),
    }
}

impl<T: Clone + 'static> Optimistic<T> {
    /// The value to show (a clone): the real value with the tentative changes applied.
    /// Reading it in a view or an effect follows both.
    pub fn get(self) -> T {
        self.with(T::clone)
    }

    /// Reads the value to show through a reference.
    pub fn with<R>(self, f: impl FnOnce(&T) -> R) -> R {
        let changes: Vec<Change<T>> = self
            .tentative
            .with(|t| t.changes.iter().map(|(_, change)| change.clone()).collect());
        if changes.is_empty() {
            return self.base.with(f);
        }
        let mut value = self.base.get();
        for change in changes {
            change(&mut value);
        }
        f(&value)
    }

    /// Whether an action started by [`run`](Optimistic::run) is still running: dim the item,
    /// show "Saving…".
    pub fn is_pending(self) -> bool {
        self.tentative.with(|t| !t.changes.is_empty())
    }

    /// The state holding the real value, the one given to [`optimistic`].
    pub fn state(self) -> State<T> {
        self.base
    }

    /// Applies `change` at once and runs `action`; the change is dropped when the future
    /// ends. Call it from an event handler: the future runs on the browser's event loop.
    ///
    /// `action` does the work and handles its own result: write the confirmed value into
    /// the [`state`](Optimistic::state) on success (checking
    /// [`is_alive`](State::is_alive) if the view may be gone), show an error on failure.
    /// Its writes and the removal of the change are made together, so the view never shows
    /// the change applied twice. A future that is already done never shows the change.
    pub fn run<F>(self, change: impl Fn(&mut T) + 'static, action: F)
    where
        F: Future<Output = ()> + 'static,
    {
        let tentative = self.tentative;
        let change: Change<T> = Rc::new(change);
        let mut task: Option<Task<()>> = None;
        // One batch for the change and the first steps of the action: a future already done
        // settles there, and the view never shows its change.
        batch(|| {
            let id = untrack(|| {
                let mut id = 0;
                tentative.update(|t| {
                    t.next += 1;
                    id = t.next;
                    t.changes.push((id, change));
                });
                id
            });
            let mut action: Task<()> = Box::pin(Settle {
                action: Box::pin(action),
                settle: Some(Box::new(move || {
                    if tentative.is_alive() {
                        tentative.update(|t| t.changes.retain(|(i, _)| *i != id));
                    }
                })),
            });
            if action
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
            {
                task = Some(action);
            }
        });
        if let Some(task) = task {
            spawn(task, Box::new(|()| {}));
        }
    }
}

/// The action of [`Optimistic::run`], whose last step drops the tentative change in the
/// same [`batch`] as the action's own writes.
struct Settle<F> {
    action: Pin<Box<F>>,
    settle: Option<Box<dyn FnOnce()>>,
}

impl<F: Future<Output = ()>> Future for Settle<F> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        batch(|| match self.action.as_mut().poll(cx) {
            Poll::Ready(()) => {
                if let Some(settle) = self.settle.take() {
                    settle();
                }
                Poll::Ready(())
            }
            Poll::Pending => Poll::Pending,
        })
    }
}

#[cfg(all(test, not(feature = "client")))]
mod tests {
    use super::*;
    use crate::reactive::{effect, scope};
    use crate::resource::tests_support::Later;
    use std::cell::RefCell;

    #[test]
    fn a_change_shows_while_its_action_runs_and_is_dropped_when_it_ends() {
        let likes = use_state(41u32);
        let shown = optimistic(likes);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let log = seen.clone();
        effect(move || log.borrow_mut().push((shown.get(), shown.is_pending())));
        let saved = Later::<u32>::default();
        let answer = saved.clone();
        shown.run(|n| *n += 1, async move {
            let n = answer.await;
            likes.set(n);
        });
        assert_eq!(
            (shown.get(), likes.get(), shown.is_pending()),
            (42, 41, true)
        );
        // The real value changes meanwhile (a reload): the change is replayed on it.
        likes.set(50);
        assert_eq!(shown.get(), 51);
        saved.resolve(51);
        assert_eq!((shown.get(), shown.is_pending()), (51, false));
        // Never 52: the confirmed value and the end of the change come together.
        assert_eq!(
            *seen.borrow(),
            [(41, false), (42, true), (51, true), (51, false)]
        );
    }

    #[test]
    fn a_failed_action_goes_back_to_the_real_value() {
        let done = use_state(false);
        let shown = optimistic(done);
        let error = use_state(None::<String>);
        let failed = Later::<Option<String>>::default();
        let answer = failed.clone();
        shown.run(|d| *d = true, async move {
            if let Some(e) = answer.await {
                error.set(Some(e));
            }
        });
        assert!(shown.get());
        failed.resolve(Some("offline".into()));
        assert!(!shown.get());
        assert_eq!(error.get(), Some("offline".into()));
    }

    #[test]
    fn actions_overlap_and_each_drops_its_own_change() {
        let items = use_state(vec!["a".to_string()]);
        let shown = optimistic(items);
        let (first, second) = (Later::<()>::default(), Later::<()>::default());
        let (f, s) = (first.clone(), second.clone());
        shown.run(|l| l.push("b".into()), f);
        shown.run(|l| l.push("c".into()), s);
        assert_eq!(shown.get(), ["a", "b", "c"]);
        second.resolve(());
        assert_eq!(shown.get(), ["a", "b"]);
        assert!(shown.is_pending());
        first.resolve(());
        assert_eq!(shown.get(), ["a"]);
        assert!(!shown.is_pending());
    }

    #[test]
    fn a_ready_action_never_shows_its_change_and_a_released_view_is_left_alone() {
        let n = use_state(1);
        let shown = optimistic(n);
        let runs = Rc::new(RefCell::new(Vec::new()));
        let log = runs.clone();
        effect(move || log.borrow_mut().push(shown.get()));
        shown.run(|n| *n += 100, async move { n.set(2) });
        assert_eq!(shown.get(), 2);
        assert!(!runs.borrow().contains(&101));

        let later = Later::<()>::default();
        let (view, owner) = scope(|| optimistic(use_state(0)));
        let l = later.clone();
        view.run(|n| *n += 1, l);
        owner.dispose();
        later.resolve(());
    }
}
