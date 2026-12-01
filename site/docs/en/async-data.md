---
title: Async data and errors
description: Load data with resource, show a fallback with suspense while it loads, keep the old data during reloads, show optimistic values while an action runs, and replace a failed part of the page with error_boundary.
---

Pages wait for things: a user profile from an API, search results, a file read from IndexedDB. `active` gives that waiting a shape: a **resource** holds data loaded asynchronously, **suspense** shows a fallback until the data of a view is there, and an **error boundary** shows something else when a part of the page fails. The ideas come from Solid (`createResource`, `<Suspense>`, `<ErrorBoundary>`) and React (Suspense, error boundaries, transitions).

All examples on this page start with:

```rust
use active::prelude::*;
use active::{error_boundary, resource, suspense, ErrorBoundary, Resource};
```

## resource

`resource(source, fetch)` calls `fetch` with the value of `source` and stores what the returned future gives:

```rust
#[derive(Clone, PartialEq)]
struct User {
    name: String,
}

async fn load_user(id: u32) -> Result<User, String> {
    // In the browser: gloo-net, reqwest or web-sys's fetch.
    Ok(User { name: format!("User {id}") })
}

fn profile(id: State<u32>) -> Element {
    let user = resource(move || id.get(), load_user);
    div().children_dyn(move || match user.get() {
        None => vec![p().text("Loading…").into()],
        Some(Ok(user)) => vec![h2().text(user.name).into()],
        Some(Err(error)) => vec![p().class("error").text(error).into()],
    })
}
```

- `source` is followed like an effect: when `id` changes, `fetch` is called again with the new id. If an earlier request ends after a newer one, its result is ignored, so a slow answer never overwrites a recent one.
- The value is `None` until the first result arrives, then the latest result. Make `T` a `Result` to keep errors, as above.
- A `Resource` is `Copy`, like a state: move it into as many closures as needed.

| Method | What it does |
| --- | --- |
| `get()` / `with(f)` | The latest value (`None` before the first one); reading it subscribes the view. |
| `loading()` | Whether a load is in progress, the first one or a reload. |
| `is_pending()` | Whether a reload is in progress **while a value is shown** (not the first load). |
| `latest()` | The latest value, kept during reloads: the same as `get()`, named for stale-while-revalidate views. |
| `refetch()` | Loads again with the current source: a "Refresh" or "Retry" button. |
| `set(value)` | Replaces the value at once, for an optimistic update. |
| `state()` | The `State<Option<T>>` holding the value, for a `memo` or a `watch`. |

### In the browser and on the server

In the browser (feature `client`), the future runs on the browser's event loop through `wasm-bindgen-futures`. On the server there is no event loop: the future is polled **once**. A value that is already there (a cache, `async { value }`, data the page was rendered with) is rendered at once; a real request stays loading, and the server renders the loading state or the suspense fallback. The browser then loads the data after hydration.

## Shared queries: use_query and use_mutation

The best of TanStack Query (React Query) and SWR. `use_query(key, fetch)` keeps the data in a cache shared by key: ten components asking for `"users/7"` make one request and show the same value. Data already in the cache shows at once and reloads in the background when it is older than its stale time (`use_query_with(key, QueryOptions::default().stale_time(..), fetch)`; 0 by default: on every mount). `invalidate("users")` reloads every shown query whose key starts with `users`, `set_query_data` / `Query::set` make optimistic updates, and `use_mutation(send).invalidates(prefix)` sends a change then reloads what it affects. Inside a `suspense`, the fallback shows until the first data arrives.

```rust
use active::prelude::*;

fn user_card(id: u32) -> Node {
    // Shared by every component asking for the same key: one request, one value.
    let user = use_query(move || format!("users/{id}"), |key| async move { api::get(&key).await });
    let rename = use_mutation(move |name: String| async move { api::rename(id, name).await })
        .invalidates("users"); // reloads "users", "users/7"… once saved
    div().child(p().text_dyn(move || match user.get() {
        None => "Loading…".into(),
        Some(Ok(u)) => u.name,
        Some(Err(e)) => format!("Error: {e}"),
    }))
    .child(button().on_click(move |_| rename.mutate("Ada".into())).text("Rename"))
    .into()
}
```

On the server, each render has its own cache, so one visitor's data never reaches another; `provide(QueryClient::new(), || page())` shares one between a page's components. Write keys like paths, so that a prefix names a family.

## Keeping the old data during a reload

While a reload runs, the previous value stays readable: the page keeps showing it instead of flashing back to "Loading…" (`latest()` says it in the code; `get()` does the same). Show a discreet indicator with `is_pending()`, as Solid 2.0's `isPending` and React's `useTransition` do:

```rust
fn results(query: State<String>) -> Element {
    let found = resource(move || query.get(), |q| async move { vec![format!("Result for {q}")] });
    div()
        .class_if("dimmed", move || found.is_pending())
        .attr_dyn("aria-busy", move || found.loading().to_string())
        .children_dyn(move || {
            found
                .latest()
                .unwrap_or_default()
                .into_iter()
                .map(|r| p().text(r).into())
                .collect()
        })
}
```

The two flags differ on the first load:

| | first load | reload with a value shown |
| --- | --- | --- |
| `loading()` | `true` | `true` |
| `is_pending()` | `false` (that is `suspense`'s job, or `get().is_none()`) | `true` |

So a view inside a `suspense` never dims its own fallback: `is_pending()` is only `true` when there is something on screen to dim.

## Optimistic values: optimistic

A "Like" button should count the like at once, not after the server answered; if the request fails, the count goes back. `optimistic(state)` wraps the `State` holding the real value; `run(change, action)` applies a **tentative** change at once and starts the action, a future. While it runs, the `Optimistic` reads as the real value with the change; when it ends, successful or not, the change is dropped. This is React 19's `useOptimistic` and Solid 2.0's `createOptimistic`.

```rust
async fn like(post: u32) -> Result<u32, String> {
    // In the browser: gloo-net, reqwest or web-sys's fetch.
    Ok(42)
}

fn like_button(post: u32, likes: State<u32>) -> Element {
    let shown = optimistic(likes);
    button()
        .on_click(move |_| {
            shown.run(|n| *n += 1, async move {
                // The action writes the confirmed value; on failure, nothing to undo.
                if let Ok(n) = like(post).await
                    && likes.is_alive()
                {
                    likes.set(n);
                }
            })
        })
        .class_if("saving", move || shown.is_pending())
        .text_dyn(move || format!("♥ {}", shown.get()))
}
```

- `get()` / `with(f)`: the value to show, the real one with the tentative changes. `is_pending()`: an action is running. `state()`: the real `State`.
- The change is a closure, replayed on the real value whenever it changes while the action runs: a like added while the counter reloads stays added. Several actions can overlap; each drops its own change.
- The action's last writes and the end of its change are made together (one `batch`): the view never shows the like counted twice. A future that is already done never shows its change.
- Call `run` from an event handler: in the browser the future runs on the event loop, like a `use_mutation`.

For data from [`use_query`](#shared-queries-use-query-and-use-mutation), the cache has its own optimistic updates, shared by every component showing the key: `set_query_data(key, value)` or `Query::set` before `mutation.mutate(input)`, then `invalidates` reloads the truth. `optimistic` is the small general version, for any `State`.

## suspense

`suspense(fallback, view)` shows `fallback` until every resource created by `view`, however deep, has its first value, then shows the view:

```rust
fn dashboard() -> Node {
    suspense(p().class("skeleton").text("Loading the dashboard…"), || {
        let stats = resource(|| (), |()| async { 42 });
        let news = resource(|| (), |()| async { String::from("Release 1.0") });
        div()
            .child(p().text_dyn(move || format!("{} visits", stats.get().unwrap_or(0))))
            .child(p().text_dyn(move || news.get().unwrap_or_default()))
            .into()
    })
}
```

- `view` is built once, right away, so its resources load in parallel.
- Only first loads count: a later reload keeps the view on screen with its previous data (use `loading()` there).
- Suspense boundaries nest: a resource counts in the closest one.
- On the server, a resource that is not ready at once leaves the fallback in the HTML.

## error_boundary

`error_boundary(view, fallback)` builds `view`, and replaces it with `fallback` as soon as an error is reported inside:

```rust
fn price(raw: &str) -> Result<Node, std::num::ParseFloatError> {
    let value: f64 = raw.parse()?;
    Ok(span().text(format!("{value:.2} €")).into())
}

fn product() -> Node {
    error_boundary(
        || div().child(price("nine")).into(),
        |boundary| {
            div()
                .class("error")
                .child(p().text(format!("Something went wrong: {}", boundary.errors().join(", "))))
                .child(button().text("Try again").on_click(move |_| boundary.reset()))
                .into()
        },
    )
}
```

Errors reach the closest boundary in three ways:

- **A `Result` in the view.** `Result<T, E>` converts into a `Node` when `T` does and `E: Display`: an `Ok` shows its node, an `Err` is reported and shows nothing. A component can simply return `Result<Node, MyError>` and use `?`.
- **`report_error(error)`** while building the view.
- **`ErrorBoundary::report(error)`** later, from an event handler or the end of a request: get the boundary with `use_context::<ErrorBoundary>()` while building, then move it into the closure.

```rust
fn save_button() -> Element {
    let boundary = use_context::<ErrorBoundary>();
    button().text("Save").on_click(move |_| {
        if let Some(boundary) = boundary {
            boundary.report("The server did not answer");
        }
    })
}
```

The fallback receives the `ErrorBoundary`: `errors()` lists the messages, `has_errors()` says whether there are any, and `reset()` forgets them and builds the view again. Everything the failed view created (states, effects, listeners) is released when the fallback replaces it.

Without a boundary, `report_error` writes the error to the browser console (or to the standard error on the server) and the `Err` shows nothing.

> Rust components do not throw exceptions. A **panic** is not caught: in the browser it stops the WebAssembly module. Return `Result`s for errors that can happen.

## Grouping writes: batch

When a result sets several states, wrap the writes in `active::batch` so that the views reading them update once (see [State and effects](../state/)):

```rust
fn load_more(items: State<Vec<String>>, page: State<u32>, more: Vec<String>) {
    active::batch(|| {
        items.update(|list| list.extend(more));
        page.update(|p| *p += 1);
    });
}
```
