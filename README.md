[![Active: front end, real SEO, all Rust. A counter island written in Rust](https://raw.githubusercontent.com/maxlestage/Active/master/site/static/og.png)](https://active-c1883a966650.herokuapp.com/)

# Active

**English** · [Français](README.fr.md) · [Español](README.es.md)

**A simple, fast front-end library for Rust: components, state, routing and complete SEO tags, rendered on the server and run in the browser as WebAssembly.**

```rust
use active::prelude::*;

fn counter(props: &str) -> Node {
    let count = use_state(props.parse::<i32>().unwrap_or(0));
    button()
        .on_click(move |_| count.update(|n| *n += 1))
        .text_dyn(move || format!("Clicked {} times", count.get()))
        .into()
}

fn page() -> String {
    let body = div()
        .child(Seo::new().title("Home").description("My site, in Rust."))
        .child(h1().text("Hello"))
        .child(island("counter", "0", counter)); // the only part sent to the browser
    Document::new(body)
        .lang("en")
        .seo(Seo::new().site_name("Acme").title_template("%s · Acme"))
        .client("/pkg/app.js", "/pkg/app_bg.wasm")
        .render()
}
```

The server sends finished HTML with every SEO tag. In the browser, the same `counter` function, compiled to WebAssembly, takes over the button that is already on screen. No JavaScript to write, no virtual DOM, no second render of the static content.

The same components also make **client-side apps**: `active::mount_to("#app", app())` renders the whole app in the browser, `active::location()` and `active::navigate()` route without reloading, and each page's `Seo` updates the title and meta tags ([`examples/spa`](examples/spa)). Or write them to files for a **static site**.

📚 **Documentation in English, French and Spanish**: the website in [`site/`](site), itself built with `active`. Run it with `cargo run -p active-site` or deploy your own copy on Heroku from a phone (below). The pages are also readable on GitHub in [`site/docs/`](site/docs).

## Why

- **Simple.** Components are Rust functions returning a view, the ideas of React hooks without the JavaScript. State is `use_state`, a `Copy` handle you move into closures. There are no macros to learn and no build plugin.
- **SEO first.** The server always renders the full page. `Seo` covers title, description, robots, canonical, hreflang, Open Graph, Twitter and JSON-LD; put one in a layout, a page and a component, they are merged with no duplicate tag.
- **Fast.** Server rendering writes straight into a `String`. In the browser, only islands are hydrated, with fine-grained bindings: a state change updates the exact text, attribute or class that depends on it. See the [benchmarks](#benchmarks).
- **Light.** Without the `physics` feature (on by default), the server build has no dependency. The browser bundle adds `wasm-bindgen` (with its `js-sys`, `web-sys` and `wasm-bindgen-futures`), nothing else.
- **Familiar to Vue developers.** `watch`, `provide` / `use_context`, `v-model`-style `bind_value`, event modifiers (`on_submit`, `on_key`), `style_dyn` and a route table with `:params` and nested routes (`Routes`) ([guide](site/docs/en/from-vue.md)).
- **The best of the other frameworks.** Async `resource`s with `suspense` fallbacks (Solid, React), `error_boundary` (React), `batch` (Solid), navigation guards with scroll restoration (Vue Router, Next), `Element::transition` enter/leave classes (Vue, Svelte), validated forms (`active::forms`, Angular), islands hydrated when idle, visible, on a media query or at the first interaction (`island_with`, Astro, Qwik), server islands that fetch per-visitor HTML into a cacheable page (`server_island`, Astro's `server:defer`, Next's Partial Prerendering), writable derived state (`linked`, Angular's `linkedSignal`, Svelte 5), reloads behind the value shown (`Resource::is_pending`, Solid 2.0), tentative values while an action runs (`optimistic`, React 19's `useOptimistic`, Solid 2.0), dialogs and popovers with no script through HTML invoker commands (`command_for`, `popover`) and `portal` (Vue's Teleport) ([guide](site/docs/en/from-others.md)).
- **Streaming, full-stack routing, i18n.** Out-of-order streaming of `suspense` boundaries and resources sent with the page (`active::ssr`, React 18, Next), layouts, nested routes, per-route data loading, status codes and redirects (`Routes::layout`, `nest`, `route_with_data`, `respond`, SvelteKit, Nuxt), link prefetching and prerendering (`Document::prefetch`), animated lists with FLIP (`transition_group`, Vue), actions (`use_action`, Svelte), `localStorage` stores (`persisted`), ICU translations with plural rules and number, currency and date formatting (`active::i18n`), typed fields and async validation in `active::forms`, and `active::debug` counters ([streaming](site/docs/en/streaming.md), [routing](site/docs/en/routing.md), [i18n](site/docs/en/i18n.md)).
- **Shared queries and smooth navigations.** `use_query` / `use_mutation`, a query cache shared by key with background revalidation, invalidation by prefix and optimistic updates (TanStack Query, SWR), and `Document::view_transitions`, page changes animated by the browser's View Transitions API (Astro, Next) ([guide](site/docs/en/async-data.md)).
- **Installable.** `active::pwa` writes the web app manifest and an offline service worker, and `Document::manifest` / `Document::service_worker` add their tags: your site goes on the home screen and keeps working without a network, with no JavaScript to write. The project's website is a PWA ([guide](site/docs/en/pwa.md)).
- **3D, games and physics.** Scenes drawn with WebGL 2 (`active::scene`), a game engine (`active::ecs`) and physics for every object (`active::physics`), in Rust, without JavaScript ([details below](#3d-games-and-physics), [guide](site/docs/en/3d.md)).

## 3D, games and physics

Three engines, in the same crate as your pages, written for Active:

- **`active::scene`**, the 3D scene. Meshes, groups, sprites, lights in physical units (directional, point, spot), shadows, cameras, physically based materials with textures (color, emissive, normal and roughness-metalness maps), ready-made geometries or your own, a WebGL 2 renderer and orbit controls. One shader draws every material; the scene, its geometries and what it would draw can be checked on the server.
- **`active::ecs`**, the game engine. Entities, components and systems, an `App` with plugins and schedules, states, messages, observers, input, time and timers, 3D in physical light units with textures, spots and shadows, and 2D (`Camera2d`, sprites, flat shapes). Systems run in the order they were added, so a game gives the same result every time, and a whole game runs in `cargo test`: you step the world and check it.
- **`active::physics`**, the physics (feature `physics`, on by default; `default-features = false` leaves it out). Every 3D object has a mass from its volume, falls, slides, rolls, bounces, stacks and falls asleep when still; bodies can attract each other. It is checked against the formulas of mechanics: a thrown ball's parabola to a tenth of a millimeter, rolling at 5/7 g sin θ, angular momentum kept, nothing through a 2 cm wall at 120 m/s.

What it brings: **one language** from the server to the canvas, with the same types end to end; **nothing to install** beyond Active (the renderer uses the WebGL 2 bindings `web-sys` already has); **tests without a browser**; and pages that stay light, since 3D, like every island, only reaches the pages that use it. The home page of the website runs a game with physics.

## Benchmarks

Measured against the main Rust frameworks on the same pages, all in Rust ([method and raw data](bench/RESULTS.md)):

| | Server render of a product page | WebAssembly + glue for a counter (gzip) | Interactive at 100 ms latency |
| --- | ---: | ---: | ---: |
| **active** | **5.6 µs** | **36.8 kB** | **224 ms** |
| Leptos 0.8 + leptos_meta | 13.4 µs | 60.9 kB | 227 ms |
| Leptos 0.8, `<head>` by hand | 5.2 µs | — | — |
| Sycamore 0.9 | 33.0 µs | 45.8 kB | 227 ms |
| Yew 0.23 | 17.2 µs | 96.3 kB | 228 ms |
| Dioxus 0.7 | 24.2 µs | 170.4 kB | 339 ms |
| maud 0.27 (template only) | 1.4 µs | — | — |

The smallest bundle of all, and server rendering 2.4 times faster than the other framework that merges SEO tags from components (Leptos with leptos_meta). Intel Xeon 2.8 GHz, Rust 1.97, Chromium 141; run it yourself with `cd bench && cargo run --release -p runner`.

## Install

```sh
cargo add active --git https://github.com/maxlestage/Active                      # server
cargo add active --git https://github.com/maxlestage/Active --features client    # browser bundle, for wasm32-unknown-unknown
```

Two complete apps: [`examples/hello`](examples/hello), a server page with an island (one crate for both sides), and [`examples/spa`](examples/spa), a client-side to-do app with routing. Run the first:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130
cargo build -p hello --lib --target wasm32-unknown-unknown --profile wasm-release
wasm-bindgen --target web --no-typescript --out-dir examples/hello/pkg target/wasm32-unknown-unknown/wasm-release/hello.wasm
cargo run -p hello   # http://localhost:3000
```

## Repository

| Folder | Contents |
| --- | --- |
| [`crates/active`](crates/active) | The `active` crate: views, state, SEO, documents, islands, hydration |
| [`examples/hello`](examples/hello) | The smallest app: a page and a counter island, std-only server |
| [`examples/spa`](examples/spa) | A client-side app: to-do list, routing, forms, `localStorage` |
| [`site`](site) | Presentation website and documentation (en/fr/es): Vitesse server, WebAssembly animations, search and playground, installable and offline (PWA) |
| [`bench`](bench) | Benchmarks against Leptos, Dioxus, Yew, Sycamore, maud and hand-written HTML |

## Publish your own site on GitHub Pages (free)

A site built with `active` can be exported to static files and hosted for free on GitHub Pages, from a phone: see [`site/docs/en/static-site.md`](site/docs/en/static-site.md) and [`site/docs/en/deploy-pages.md`](site/docs/en/deploy-pages.md). This project's own website is served by Heroku only.

## Deploy the site on Heroku from a phone

1. Open `https://heroku.com/deploy?template=https://github.com/maxlestage/Active` in your phone's browser, choose a name and tap **Deploy app**. Heroku reads [`app.json`](app.json) and builds the site with the [`emk/rust`](https://elements.heroku.com/buildpacks/emk/heroku-buildpack-rust) buildpack on the `heroku-26` stack: the buildpack installs Rust ([`RustConfig`](RustConfig)), then [`heroku-build.sh`](heroku-build.sh) builds the server and the WebAssembly bundle, all from the Rust sources; [`Procfile`](Procfile) starts it. The [`Dockerfile`](Dockerfile) (see [`heroku.yml`](heroku.yml)) remains for apps on the container stack.
2. To redeploy on every change: in the app's **Deploy** tab, connect the repository and **Enable Automatic Deploys** from `master`.

Heroku has no free plan: an Eco dyno costs about $5 a month. Step-by-step guide: [`site/docs/en/deploy-heroku.md`](site/docs/en/deploy-heroku.md).

## Publish to crates.io from a phone

1. Create a token on [crates.io/settings/tokens](https://crates.io/settings/tokens) and add it as the repository secret `CARGO_REGISTRY_TOKEN` (GitHub → Settings → Secrets and variables → Actions).
2. Change `version` in [`crates/active/Cargo.toml`](crates/active/Cargo.toml) (pencil icon on GitHub) and commit it to `master`.

Once CI passes, the [`release.yml`](.github/workflows/release.yml) workflow tags the new version (`v0.1.0` for `0.1.0`), creates the GitHub release with notes generated from the commits, runs the tests and publishes `active`. A GitHub release published by hand works too: the version is then taken from its tag. Guide: [`site/docs/en/publishing.md`](site/docs/en/publishing.md).

## Development

```sh
cargo test --workspace                     # library, site and examples
cargo run -p active --example page         # print a complete page
cargo run -p active-site                   # the website on http://localhost:3000
```

The website's browser bundle is built like the example above (`-p active-site`, output in `site/pkg`); see [`heroku-build.sh`](heroku-build.sh) or the [`Dockerfile`](Dockerfile). Every branch that passes CI is merged into `master` automatically, except branches named `wip/…` ([`ci.yml`](.github/workflows/ci.yml)). The website is served by Heroku only, at <https://active-c1883a966650.herokuapp.com/>; GitHub only hosts the code.

## License

Active is proprietary software: © 2026 Maxime Nathan Lestage, all rights reserved. It is not open source. The source code is published on crates.io and GitHub so that it can be read, audited and built, and you may use it freely as a dependency of your own programs, commercial ones included. Modifying it or redistributing its source needs the author's written permission. Full terms: [LICENSE](LICENSE).

The exception is the physics engine in [`crates/active/src/physics/engine`](crates/active/src/physics/engine) (and its tests in `crates/active/tests/physics_engine`): Copyright 2020 Sébastien Crozet, under the [Apache License 2.0](crates/active/src/physics/engine/LICENSE), whose terms apply to it.

## Credits

Designed and developed by Maxime Nathan Lestage, as part of one family of Rust projects: [Active](https://active-c1883a966650.herokuapp.com/), [Vitesse](https://vitesse-f16135654c3d.herokuapp.com/), [Securite](https://securite-2db4c1994be7.herokuapp.com/), [Memoire](https://memoire-7f4525f1fdaf.herokuapp.com/), [Nuage DB](https://github.com/maxlestage/Nuage) and [Paquets](https://paquets-90dfc06b6fea.herokuapp.com/).
