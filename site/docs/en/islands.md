---
title: Islands
description: Make parts of a server-rendered page interactive with WebAssembly islands: declare them, pass props, hydrate them in the browser, avoid mismatches, and fetch per-visitor parts of a cached page with server islands.
---

An island is an interactive part of a server-rendered page: a counter, a search box, a product configurator. The server renders it to HTML like the rest of the page and marks it. In the browser, the WebAssembly bundle finds the marked parts and makes only those interactive. Everything outside the islands stays plain HTML and costs nothing.

## Declaring an island

An island component is a function that takes its props as a string and returns a `Node`:

```rust
use active::prelude::*;

pub fn counter(props: &str) -> Node {
    let count = use_state(props.parse::<i32>().unwrap_or(0));
    button()
        .on_click(move |_| count.update(|n| *n += 1))
        .text_dyn(move || count.get().to_string())
        .into()
}

pub fn page() -> Element {
    div()
        .child(h1().text("Hello"))
        .child(island("counter", "5", counter))
}

assert_eq!(
    Node::from(page()).render(),
    r#"<div><h1>Hello</h1><active-island data-island="counter" data-props="5"><button><!--#-->5</button></active-island></div>"#
);
```

`island(name, props, component)` calls the component with the props, renders its view inside an `<active-island>` element, and records the name and props in `data-island` and `data-props` attributes.

The component's type is `active::IslandFn`, which is `fn(&str) -> Node`: a plain function (or a closure that captures nothing). Everything the island needs must come from its props.

## Registering islands in the browser

The browser bundle calls `active::hydrate` once, with every island the pages use, under the same names:

```rust
use active::prelude::*;

pub fn counter(props: &str) -> Node {
    let count = use_state(props.parse::<i32>().unwrap_or(0));
    button().on_click(move |_| count.update(|n| *n += 1)).text_dyn(move || count.get().to_string()).into()
}

pub fn search(_props: &str) -> Node {
    input().attr("type", "search").into()
}

/// Every island, by name: used by the server pages and by the browser bundle.
pub const ISLANDS: [(&str, active::IslandFn); 2] = [("counter", counter), ("search", search)];

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    active::hydrate(&ISLANDS);
}
```

`#[wasm_bindgen(start)]` makes `start` run as soon as the module is loaded. The [client build](../client-build/) page shows how the bundle is compiled and loaded; [`Document::client`](../documents/#loading-the-browser-bundle) writes the loading code into the page.

An island whose name is not registered is left as static HTML, without any error. Check the spelling of names if an island does not react.

## Props

Props travel inside the HTML as a string, escaped in the `data-props` attribute. Use whatever format you can parse back:

- a number or a word: `island("counter", "5", counter)`, `island("search", "en", search)`;
- JSON for structured data, with [`serde_json`](https://docs.rs/serde_json).

```rust
use active::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
pub struct CartProps {
    pub product: String,
    pub price_cents: u32,
}

pub fn add_to_cart(props: &str) -> Node {
    let props: CartProps = serde_json::from_str(props).unwrap_or_default();
    let price = props.price_cents;
    let quantity = use_state(1u32);
    div()
        .class("cart")
        .child(strong().text(props.product))
        .child(
            input()
                .attr("type", "number")
                .attr("min", "1")
                .attr_dyn("value", move || quantity.get().to_string())
                .on_input(move |e| quantity.set(e.value().parse().unwrap_or(1))),
        )
        .child(span().text_dyn(move || {
            let total = quantity.get() * price;
            format!("{}.{:02} €", total / 100, total % 100)
        }))
        .into()
}

fn product_page() -> Element {
    let props = serde_json::to_string(&CartProps { product: "Oak chair".into(), price_cents: 24900 })
        .unwrap();
    section().child(h1().text("Oak chair")).child(island("add-to-cart", props, add_to_cart))
}
```

Keep props small: they are part of the page's HTML.

## What hydration does

When `hydrate` runs, for each `<active-island>` of the page that is not hydrated yet:

1. It reads the name and finds the registered component. Unknown names are skipped.
2. It calls the component with the props, in the browser. This creates the island's states.
3. It walks the HTML that is already in the page alongside the view, and **claims** the existing elements and text nodes instead of creating new ones.
4. It attaches event listeners, binds dynamic text, attributes and classes to their states, and runs `on_mount` callbacks.
5. Dynamic regions (`children_dyn`, `fragment_dyn`) are rebuilt from the browser's state.
6. It marks the element with `data-hydrated`, so calling `hydrate` again does nothing.

The visitor already sees the island's content before the bundle loads; hydration only makes it react. The `<head>` written by the server is never changed by islands.

### The island element

`<active-island>` is a custom element. `Document` adds the style `active-island{display:contents}` to every page, so the wrapper does not affect your layout: its children behave as if they were directly in the parent. If you render pages without `Document`, add that rule to your CSS.

## When islands hydrate

By default an island is hydrated as soon as the bundle starts. `island_with` delays it, like Astro's `client:*` directives:

```rust
use active::prelude::*;
use active::{island_with, Hydrate};

fn comments(post: &str) -> Node {
    section().text(format!("Comments of post {post}")).into()
}

fn post_page() -> Element {
    article()
        .child(h1().text("Hello"))
        .child(island_with("comments", "42", comments, Hydrate::Visible))
}
```

| `Hydrate` | Hydrated | Astro / Qwik |
| --- | --- | --- |
| `Load` | as soon as the bundle starts (what `island` does) | `client:load` |
| `Idle` | when the browser is idle (`requestIdleCallback`, or after 200 ms) | `client:idle` |
| `Visible` | when the island scrolls into view | `client:visible` |
| `Media(query)` | while the media query matches, from the first time it does | `client:media` |
| `Interaction` | at the first pointer over it, touch or focus, before the click that follows | Qwik's resumability |

The server renders the same HTML, plus a `data-hydrate` attribute that `hydrate` reads; nothing changes in the browser code. Until it is hydrated, an island is the HTML from the server: readable, its links working, its buttons doing nothing yet. Keep `Load` for what the visitor uses at once, and delay what is below the fold, rarely used or only for some screens.

## Hydration mismatches

Hydration expects the HTML to match the view the component builds in the browser. If it does not (an element where text was expected, a different tag), `active` prints a warning in the browser console:

```text
active: re-rendering island (tag mismatch)
```

and rebuilds that island from scratch. The page still works, but the island flickers and the work of the server is lost. Common causes:

- **Different input on each side.** The view depends on something the browser does not have: the current time, a random number, a value read from a database. Put every input the island needs into its props.
- **Code that differs by target.** A `#[cfg(target_arch = "wasm32")]` that changes the markup. Use it only for behaviour (handlers, effects), never for what is rendered.
- **HTML changed after rendering.** A proxy, a browser extension or a script that rewrites the page.

Text content is not compared, only the structure. Raw HTML set with `.html(...)` is never touched by hydration, which is useful for content only the server can produce, such as syntax-highlighted code: render it on the server, pass an empty string in the browser. This website's home page tabs work this way (see `site/src/islands.rs`).

## Islands inside islands

An island can contain other islands. The outer island hydrates the inner ones together with itself, using the inner views built by its own code, so they are hydrated once.

## SEO inside islands

A `Seo` inside an island's view is merged into the page's head on the server like any other (see [SEO](../seo/#merging)). In the browser, islands never change the head.

## Islands are independent

Each island has its own states, created when it hydrates, and lives as long as the page. Two islands cannot share a state. If two parts of the page must react to each other (a filter and a list), make them one island. For data that should survive a page load, use the browser storage from an [effect](../state/#effects).

## Server islands: personal parts of a cached page

Islands bring **code** to a static page. Server islands bring **per-visitor HTML** to it: the cart in the header, the avatar, "Logged in as Ada", prices for the visitor's country. With them, the page itself is the same for everyone, so a CDN can cache it and serve it instantly, and only the small personal parts are rendered for each visitor, after the page has loaded. This is Astro's server islands (`server:defer`) and the dynamic holes of Next.js's Partial Prerendering.

```rust
use active::prelude::*;
use active::server_island;

fn site_header() -> Element {
    header()
        .child(a().href("/").text("Shop"))
        // The fallback: what the cached page shows, and what stays if the request fails.
        .child(server_island("/fragments/cart", a().href("/cart").text("Cart")))
}
```

The server writes the fallback inside an `<active-server-island data-src="/fragments/cart">` element. Once the page is parsed, a small inline script fetches `/fragments/cart` and replaces the element with the HTML it returns. No WebAssembly is involved: a page with server islands only does not load the bundle.

The route behind `src` renders the fragment for the visitor who asked, with their cookies. Its body is just HTML, no document: `Node::render`.

```rust
// With your server's routing: GET /fragments/cart, `Cache-Control: private, no-store`.
fn cart_fragment(items: usize) -> String {
    Node::from(a().href("/cart").text(format!("Cart ({items})"))).render()
}
```

- **Same origin only.** `src` is a path of your site; the script refuses another origin, sends the visitor's cookies (`credentials: "same-origin"`) and `Accept: text/html`.
- **The fallback is real content.** Visitors without JavaScript, crawlers, and a request that fails (network error, a status other than 2xx) keep it: make it useful, a "Cart" link rather than an empty box. While the request runs, the element carries `aria-busy="true"`.
- **Fragments are plain HTML**: links and forms work; scripts inside do not run. Put server islands outside islands: an island is hydrated against the HTML the server sent.
- **When**: `server_island_with(src, fallback, Hydrate::Visible)` fetches when the element scrolls into view (recommendations at the bottom of a page); `Idle`, `Media(query)` and `Interaction` work as for islands.
- **Styling**: `<active-server-island>` is an inline element; give it `display: block` in your CSS if the fallback is a block. The fragment replaces it entirely.
- **The script is added only when needed.** `Document::render` (and `ssr::stream`) put it in the `<head>` only when the page contains a server island. Its text never changes, so a Content-Security-Policy can allow it by hash: `active::server_island_script()` returns it (the text inside `<script>…</script>`), and `active::SERVER_ISLAND_TAG` is the element's name.

## Islands or a client-side app?

| | Islands | [Client-side app](../client-app/) |
| --- | --- | --- |
| HTML from the server | complete pages | an empty shell |
| SEO | full, on every page | limited to what the shell and the browser provide |
| Code in the browser | only the interactive parts | the whole interface |
| Navigation | regular page loads | in the browser, without reloading |
| Good for | content sites, shops, docs | tools and dashboards behind a login |

Both use the same components, states and events, so moving a component from one to the other needs no rewrite.
