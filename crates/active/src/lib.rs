#![doc = include_str!("../README.md")]
// No `unsafe` in Active: only the physics engine (physics::engine) allows it.
#![deny(unsafe_code)]
#![warn(missing_docs, rust_2018_idioms)]

// The crates the physics engine names from anywhere, as from a crate root.
#[cfg(feature = "physics")]
extern crate alloc;
#[cfg(feature = "physics")]
extern crate nalgebra as na;
#[cfg(feature = "physics")]
extern crate num_traits as num;
#[cfg(feature = "physics")]
extern crate parry3d as parry;

mod boundary;
mod cache;
mod command;
mod context;
mod data;
pub mod debug;
mod document;
pub mod ecs;
mod escape;
mod event;
pub mod forms;
pub mod i18n;
mod island;
mod optimistic;
pub mod physics;
pub mod pwa;
mod reactive;
mod resource;
mod router;
pub mod scene;
mod seo;
pub mod ssr;
mod store;
mod view;

#[cfg(feature = "client")]
mod client;

/// The version of this crate, e.g. `"0.1.0"`: handy for a footer or an `X-Powered-By` header.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub use boundary::{ErrorBoundary, error_boundary, report_error};
pub use cache::{
    Mutation, Query, QueryClient, QueryOptions, invalidate, set_query_data, use_mutation,
    use_query, use_query_with,
};
pub use command::{Command, Popover};
pub use context::{expect_context, provide, use_context};
pub use data::Data;
pub use document::{Document, Prefetch};
pub use event::{Dom, Event};
pub use island::{
    Hydrate, IslandFn, SERVER_ISLAND_TAG, island, island_with, server_island, server_island_script,
    server_island_with,
};
pub use optimistic::{Optimistic, optimistic};
pub use reactive::{
    Scope, State, Watcher, batch, effect, linked, memo, on_cleanup, scope, untrack, use_state,
    watch, watch_immediate,
};
pub use resource::{Resource, resource, suspense};
pub use router::{
    Navigation, PageResponse, Params, Routes, before_navigate, match_path, redirect, set_status,
};
pub use seo::Seo;
pub use store::{Storage, persisted, persisted_in};
pub use view::{
    Element, Node, Str, el, fragment, fragment_dyn, html, indexed, keyed, portal, switch, text,
    text_dyn, transition_group,
};

#[cfg(feature = "client")]
pub use client::{
    hydrate, location, mount, mount_to, navigate, navigate_replace, on_link_hover, query,
    query_param, set_view_transitions, update_head,
};

/// Everything a component file usually needs: `use active::prelude::*;`.
pub mod prelude {
    pub use crate::html::*;
    pub use crate::{
        Command, Document, Element, Event, Node, Popover, Seo, State, effect, el, expect_context,
        fragment, fragment_dyn, indexed, island, keyed, linked, match_path, memo, on_cleanup,
        optimistic, provide, server_island, switch, text, text_dyn, untrack, use_context,
        use_mutation, use_query, use_state, watch, watch_immediate,
    };
    #[cfg(feature = "client")]
    pub use crate::{location, navigate, query_param};
}
