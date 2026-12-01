//! Islands: the interactive parts of a page. The server renders them like any view and
//! marks them; the browser hydrates only them, so static content ships no code.
//!
//! Server islands are the other way round: the parts of a page rendered **per visitor**,
//! fetched as HTML after the page loads, so that the rest of the page can be cached.

use crate::escape::escape_into;
use crate::view::{Node, Str, el};

/// A component that can become an island: it builds its view from a props string, the same
/// way on the server and in the browser.
pub type IslandFn = fn(&str) -> Node;

#[doc(hidden)]
#[derive(Clone)]
pub struct IslandNode {
    pub(crate) name: &'static str,
    pub(crate) props: Str,
    pub(crate) view: Node,
    pub(crate) hydrate: Hydrate,
}

impl IslandNode {
    pub(crate) fn render_into(&self, out: &mut String) {
        out.push_str("<active-island data-island=\"");
        escape_into(out, self.name);
        out.push_str("\" data-props=\"");
        escape_into(out, &self.props);
        if let Some(when) = self.hydrate.attribute() {
            out.push_str("\" data-hydrate=\"");
            escape_into(out, &when);
        }
        out.push_str("\">");
        // Inside the island, text separators restart like inside an element.
        out.push_str(&self.view.render());
        out.push_str("</active-island>");
    }
}

/// Marks `component` as an island named `name`, rendered with `props`.
///
/// The browser bundle registers the same component under the same name with
/// [`hydrate`](crate::hydrate); the props string travels in the HTML (use JSON, a number,
/// anything you can parse back).
///
/// ```
/// use active::{html::button, island, use_state, Node};
///
/// fn counter(props: &str) -> Node {
///     let count = use_state(props.parse::<i32>().unwrap_or(0));
///     button().on_click(move |_| count.update(|n| *n += 1)).text_dyn(move || count.get().to_string()).into()
/// }
///
/// let html = island("counter", "5", counter).render();
/// assert_eq!(html, r#"<active-island data-island="counter" data-props="5"><button><!--#-->5</button></active-island>"#);
/// ```
pub fn island(name: &'static str, props: impl Into<Str>, component: IslandFn) -> Node {
    island_with(name, props, component, Hydrate::Load)
}

/// When the browser hydrates an island: Astro's `client:*` directives, Qwik's hydration on
/// interaction. Give it to [`island_with`].
///
/// Until it is hydrated, an island is the HTML rendered by the server: readable, styled, its
/// links working, but its buttons doing nothing yet. Delaying the hydration of what is
/// below the fold, rarely used or only for some screens leaves the main thread free for what
/// the visitor sees first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Hydrate {
    /// As soon as the bundle starts (`client:load`): what [`island`] does.
    #[default]
    Load,
    /// Once the browser is idle (`client:idle`), or after 200 ms where `requestIdleCallback`
    /// does not exist: a chat button, a newsletter form.
    Idle,
    /// When the island scrolls into view (`client:visible`): comments, a map, a chart at the
    /// bottom of the page.
    Visible,
    /// While a CSS media query matches, from the first time it does (`client:media`): a
    /// mobile menu with `"(max-width: 50em)"`.
    Media(Str),
    /// At the first interaction with the island: the pointer over it, a touch, the focus
    /// (Qwik's resumability, simplified). The hydration happens before the click that
    /// follows the pointer, so the click works.
    Interaction,
}

impl Hydrate {
    /// The `data-hydrate` attribute of an island (`data-load` of a server island), `None`
    /// for [`Hydrate::Load`].
    fn attribute(&self) -> Option<String> {
        match self {
            Hydrate::Load => None,
            Hydrate::Idle => Some("idle".into()),
            Hydrate::Visible => Some("visible".into()),
            Hydrate::Media(query) => Some(format!("media:{query}")),
            Hydrate::Interaction => Some("interaction".into()),
        }
    }
}

/// Like [`island`], hydrated in the browser when `when` says ([`Hydrate::Visible`],
/// [`Hydrate::Idle`]…) rather than as soon as the bundle starts. The server renders the same
/// HTML, plus a `data-hydrate` attribute read by [`hydrate`](crate::hydrate).
///
/// ```
/// use active::{html::*, island_with, Hydrate, Node};
///
/// fn comments(post: &str) -> Node {
///     section().text(format!("Comments of {post}")).into()
/// }
///
/// let html = island_with("comments", "42", comments, Hydrate::Visible).render();
/// assert_eq!(
///     html,
///     r#"<active-island data-island="comments" data-props="42" data-hydrate="visible"><section>Comments of 42</section></active-island>"#
/// );
/// ```
pub fn island_with(
    name: &'static str,
    props: impl Into<Str>,
    component: IslandFn,
    when: Hydrate,
) -> Node {
    let props = props.into();
    let view = component(&props);
    Node::Island(Box::new(IslandNode {
        name,
        props,
        view,
        hydrate: when,
    }))
}

/// The tag name of the element written by [`server_island`]. It does not start with
/// `active-island`: a page with server islands only needs no WebAssembly.
pub const SERVER_ISLAND_TAG: &str = "active-server-island";

/// How [`Document`](crate::Document) finds a server island in a page's HTML.
pub(crate) const SERVER_ISLAND_OPEN: &str = "<active-server-island";

/// The loader of server islands (see [`server_island_script`]).
const SERVER_ISLAND_JS: &str = r##"(function(w,d){if(w.__activeServerIslands)return;w.__activeServerIslands=1;var load=function(e){if(e.__activeLoad)return;e.__activeLoad=1;var u;try{u=new URL(e.getAttribute("data-src"),location.href)}catch(x){return}if(u.origin!==location.origin)return;e.setAttribute("aria-busy","true");fetch(u,{credentials:"same-origin",mode:"same-origin",headers:{Accept:"text/html"}}).then(function(r){if(!r.ok)throw r.status;return r.text()}).then(function(h){var t=d.createElement("template");t.innerHTML=h;e.replaceWith(t.content)}).catch(function(){e.removeAttribute("aria-busy")})},start=function(e){var m=e.getAttribute("data-load")||"",f=function(){load(e)};if(m==="idle")(w.requestIdleCallback||function(c){setTimeout(c,200)})(f);else if(m==="visible"&&w.IntersectionObserver){var o=new IntersectionObserver(function(n){n.forEach(function(x){if(x.isIntersecting){o.disconnect();f()}})});o.observe(e)}else if(m.indexOf("media:")===0){var q=w.matchMedia(m.slice(6)),c=function(){if(q.matches){q.removeEventListener("change",c);f()}};q.addEventListener("change",c);c()}else if(m==="interaction")["pointerover","focusin","touchstart"].forEach(function(n){e.addEventListener(n,f,{once:true,passive:true})});else f()},all=function(){d.querySelectorAll("active-server-island[data-src]").forEach(start)};d.readyState==="loading"?d.addEventListener("DOMContentLoaded",all):all()})(window,document)"##;

/// The JavaScript that loads the [`server_island`]s of a page: the text of an inline
/// `<script>` (without the tags), always the same, so that a Content-Security-Policy can
/// allow it by its hash.
///
/// [`Document::render`](crate::Document::render) and [`ssr::stream`](crate::ssr::stream)
/// add `<script>{server_island_script()}</script>` to the `<head>` by themselves when the
/// page has a server island, and only then. A page written without [`Document`](crate::Document)
/// adds it itself. Running it twice does nothing more.
///
/// Once the page is parsed, it fetches the `data-src` of each server island (same origin
/// only, with the visitor's cookies, `Accept: text/html`), at the moment chosen by its
/// [`Hydrate`] value, and replaces the element with the HTML received. The element
/// carries `aria-busy="true"` while the request runs; when the request fails (network
/// error, status other than 2xx), the fallback stays. Scripts in the fragment do not run.
pub fn server_island_script() -> &'static str {
    SERVER_ISLAND_JS
}

/// `<script>` + [`server_island_script`] + `</script>`.
pub(crate) fn server_island_loader() -> String {
    format!("<script>{SERVER_ISLAND_JS}</script>")
}

/// A part of the page rendered per visitor, fetched from `src` after the page has loaded:
/// Astro's server islands (`server:defer`), the dynamic holes of Next.js's Partial
/// Prerendering.
///
/// The server writes `fallback` in an `<active-server-island data-src="…">` element; once
/// the page is parsed, a small inline script (no WebAssembly) fetches `src` and replaces
/// the element with the HTML it returns. The page itself is then the same for every
/// visitor and can be cached by a CDN, while the personal parts — the cart, the avatar,
/// "Logged in as…" — are rendered for each one by the route behind `src`. Render that
/// route's body with [`Node::render`]: just the fragment's HTML, no document.
///
/// - `src` is a path of the same site (`/fragments/cart`); another origin is never
///   fetched, and the fallback stays.
/// - The fallback is what visitors without JavaScript, crawlers and a failed request get:
///   make it useful (a "Cart" link rather than an empty box). While the request runs, the
///   element carries `aria-busy="true"`.
/// - The fragment can contain links, forms, and anything plain HTML does; its scripts do
///   not run. Place server islands outside [`island`]s: the browser hydrates islands
///   against the HTML the server sent.
///
/// [`Document`](crate::Document) adds the loading script only to pages that have a server
/// island (see [`server_island_script`]).
///
/// ```
/// use active::{html::*, server_island, Node};
///
/// let header = header()
///     .child(a().href("/").text("Shop"))
///     .child(server_island("/fragments/cart", a().href("/cart").text("Cart")));
/// assert_eq!(
///     Node::from(header).render(),
///     r#"<header><a href="/">Shop</a><active-server-island data-src="/fragments/cart"><a href="/cart">Cart</a></active-server-island></header>"#
/// );
///
/// // The route behind `/fragments/cart`, for the visitor who asked:
/// let fragment = Node::from(a().href("/cart").text("Cart (3)")).render();
/// ```
pub fn server_island(src: impl Into<Str>, fallback: impl Into<Node>) -> Node {
    server_island_with(src, fallback, Hydrate::Load)
}

/// Like [`server_island`], fetched when `when` says: [`Hydrate::Idle`] once the browser is
/// idle, [`Hydrate::Visible`] when the element scrolls into view (recommendations at the
/// bottom of a page), [`Hydrate::Media`] while a media query matches,
/// [`Hydrate::Interaction`] at the first pointer over it, touch or focus. The same values
/// as for [`island_with`], read by the loading script from a `data-load` attribute.
///
/// ```
/// use active::{html::*, server_island_with, Hydrate};
///
/// let html = server_island_with("/fragments/recommended", p().text("Recommended for you"), Hydrate::Visible).render();
/// assert_eq!(
///     html,
///     r#"<active-server-island data-src="/fragments/recommended" data-load="visible"><p>Recommended for you</p></active-server-island>"#
/// );
/// ```
pub fn server_island_with(src: impl Into<Str>, fallback: impl Into<Node>, when: Hydrate) -> Node {
    let mut element = el(SERVER_ISLAND_TAG).attr("data-src", src);
    if let Some(when) = when.attribute() {
        element = element.attr("data-load", when);
    }
    element.child(fallback).into()
}
