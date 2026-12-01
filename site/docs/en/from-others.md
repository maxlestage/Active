---
title: Coming from other frameworks
description: What React, Svelte, Solid, Angular, Qwik, Astro, Next.js, Nuxt, TanStack Query and SWR features are called in active, from Suspense, error boundaries, query caching, optimistic values and server islands to transitions, view transitions, form validation and island hydration.
---

`active` borrows the ideas that work best in each front-end framework and gives them one consistent Rust API. If you come from Vue, read [Coming from Vue](../from-vue/) first; this page maps the other frameworks.

## React

| React | active |
| --- | --- |
| `useState` | `use_state(value)`; read with `get()`, write with `set()` / `update()` |
| `useMemo` | `memo(move \|\| …)` |
| `useEffect` | `effect(move \|\| …)`, cleanup with `on_cleanup` |
| `useContext`, `<Provider>` | `use_context::<T>()`, `provide(value, \|\| view)` |
| `<Suspense fallback>` | `suspense(fallback, \|\| view)` with [resources](../async-data/) |
| `useTransition` (keep the old UI while loading) | `Resource::loading()`: the previous value stays shown during a reload |
| `useOptimistic` (React 19) | `optimistic(state).run(change, action)`: the change shows while the action runs ([optimistic values](../async-data/#optimistic-values-optimistic)) |
| TanStack Query's `useQuery`, SWR's `useSWR` | `use_query(key, fetch)`: one request and one value per key, reloaded in the background ([shared queries](../async-data/#shared-queries-use-query-and-use-mutation)) |
| `useMutation` and `invalidateQueries` | `use_mutation(send).invalidates(prefix)`, `invalidate(prefix)`; optimistic updates with `set_query_data` / `Query::set` |
| error boundaries | `error_boundary(view, fallback)`; components return `Result` |
| `createPortal` | `portal("body", view)` |
| automatic batching | `batch(\|\| …)` |
| `key` on list items | `keyed(items, key, row)` |
| Server Components | server-rendered pages: only [islands](../islands/) ship code |

The main difference: there is no re-render. A component function runs **once**; only the closures that read a state run again. Hooks have no rules of order, and can be called in conditions and loops.

## Svelte and SvelteKit

| Svelte | active |
| --- | --- |
| `let count = $state(0)` | `let count = use_state(0)` |
| `$derived` | `memo(move \|\| …)` |
| writable `$derived` (Svelte 5) | `linked(move \|\| …)`: a state you can `set`, computed again when its source changes ([linked](../state/#a-derived-value-you-can-change-linked)) |
| `$effect` | `effect(move \|\| …)` |
| stores (`writable`) | a `State` (or a struct of states) shared with `provide` |
| `bind:value` | `bind_value(state)` |
| `transition:fade` | `.transition("fade", move \|\| visible.get())` with CSS classes |
| `in:fly` | `.transition_in("fly")` |
| actions (`use:tooltip`) | `.on_mount(\|element\| …)` |
| `{#await promise}` | `resource` and `suspense` |
| form actions with progressive enhancement | a `<form action method>` the server handles, enhanced with `on_submit` and [validation](../forms/) |
| `+layout.svelte` | a layout component that takes the page as a `Node` |

## Solid

Solid is the closest relative: fine-grained reactivity without a virtual DOM.

| Solid | active |
| --- | --- |
| `createSignal` | `use_state` |
| `createMemo` | `memo` |
| `createEffect` | `effect` |
| `createResource` | `resource(source, fetch)` |
| `isPending`, `latest` (Solid 2.0) | `Resource::is_pending()` (a reload behind a value already shown), `Resource::latest()` |
| `createOptimistic` (Solid 2.0) | `optimistic(state)` |
| `<Suspense>` | `suspense(fallback, view)` |
| `<ErrorBoundary>` | `error_boundary(view, fallback)` |
| `batch` | `batch` |
| `untrack` | `untrack` |
| `<Show when>` | `children_dyn(move \|\| if … { vec![…] } else { vec![] })` |
| `<For each>` | `keyed(items, key, row)` |
| `<Index each>` | `indexed(items, row)` |
| `<Switch>` / `<Match>` | `switch(value, kind, view)` |
| `<Portal>` | `portal(target, view)` |
| `onCleanup` | `on_cleanup` |

## Angular

| Angular | active |
| --- | --- |
| signals, `computed`, `effect` | `use_state`, `memo`, `effect` |
| `linkedSignal` | `linked(move \|\| …)` |
| dependency injection | `provide` / `use_context` (a struct of states or of services) |
| reactive forms and validators | [`active::forms`](../forms/): `Form`, `Field`, `required`, `email`, `rule`… |
| route guards (`canActivate`) | `before_navigate(\|to\| …)` returning `Navigation::Redirect` |
| pipes (`date`, `currency`) | plain Rust functions called in `text_dyn` |
| `@if`, `@for` | `children_dyn`, `keyed` |

## Qwik and Astro

Both send HTML first and as little JavaScript as possible. `active` does the same with islands: the server renders the whole page, and only the islands are hydrated. `island_with` chooses **when**:

| Astro / Qwik | active |
| --- | --- |
| `client:load` | `island(name, props, component)` |
| `client:idle` | `island_with(name, props, component, Hydrate::Idle)` |
| `client:visible` | `island_with(…, Hydrate::Visible)` |
| `client:media="(max-width: 50em)"` | `island_with(…, Hydrate::Media("(max-width: 50em)".into()))` |
| Qwik's resumability (code loaded on interaction) | `island_with(…, Hydrate::Interaction)` |
| `<ClientRouter />` (view transitions) | `Document::view_transitions()` ([routing](../routing/#animated-page-changes-view-transitions)) |
| content collections | Markdown read and rendered by the server ([Vitesse](../vitesse/)) |
| server islands (`server:defer`) | `server_island(src, fallback)`: per-visitor HTML fetched after the page loads ([server islands](../islands/#server-islands-personal-parts-of-a-cached-page)) |

See [Islands](../islands/) for the details.

## Next.js and Nuxt

| Next / Nuxt | active |
| --- | --- |
| file-based pages | a `Routes` table: `.route("/posts/:id", post)` |
| layouts | a layout component wrapping each page |
| `<Head>`, `useHead` | a `Seo` in each page, merged with the layout's |
| `router.push`, `router.replace` | `navigate(to)`, `navigate_replace(to)` |
| middleware, `definePageMeta({ middleware })` | `before_navigate(guard)` in the browser, your server's middleware on the server |
| scroll restoration | built in: the back button brings the scroll position back |
| `getServerSideProps`, `useFetch` | the server loads the data and renders the page; `resource` in the browser |
| view transitions (`viewTransition`) | `Document::view_transitions()`, or `active::set_view_transitions(true)` in a client-side app |
| static export | [static sites](../static-site/) |
| Partial Prerendering (a static shell with dynamic holes) | a cacheable page with `server_island(src, fallback)` for the personal parts |

## Lit and Web Components

An island renders as an `<active-island>` element with its props in an attribute, much like a custom element, and works in any page, whatever produced it. Use `el("my-widget")` to render any custom element, with attributes and children, and `on("my-event", …)` to listen to its custom events.

## HTML itself

Some interactivity no longer needs a framework at all. Invoker commands and popovers, Baseline in every major browser since Chrome 135, Firefox 144 and Safari 26.2, open dialogs, menus and tooltips from HTML alone; `active` writes them with typed methods ([commands](../events/#dialogs-and-popovers-without-code-commands)):

| HTML | active |
| --- | --- |
| `<button commandfor="d" command="show-modal">` | `button().command_for("d", Command::ShowModal)` |
| `command="--rotate"` and the `command` event | `Command::custom("--rotate")`, `.on_command(Command::custom("--rotate"), …)`, `e.command()` |
| `popover="auto"`, `"manual"`, `"hint"` | `.popover(Popover::Auto)`, `Popover::Manual`, `Popover::Hint` |
| `<dialog>` | `dialog()` |
