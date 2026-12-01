//! Invoker commands, popovers and dialogs: buttons that open a dialog or a popover with
//! HTML alone (`commandfor`, `command`, `popover`), Baseline in every major browser since
//! Chrome 135, Firefox 144 and Safari 26.2. A server-rendered page gets menus, tooltips and
//! modal dialogs that work before any WebAssembly has loaded, and without it.

use crate::event::Event;
use crate::view::{Element, Str};

/// What a button asks of the element it controls: the `command` attribute written by
/// [`Element::command_for`], the command read by [`Element::on_command`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Command {
    /// Opens a `<dialog>` as a modal (`show-modal`): the rest of the page is inert, Escape
    /// closes it, the focus moves into it and comes back to the button.
    ShowModal,
    /// Closes a `<dialog>` (`close`).
    Close,
    /// Asks a `<dialog>` to close (`request-close`): it fires a cancelable `cancel` event
    /// first, as Escape does ("Discard the draft?").
    RequestClose,
    /// Shows a popover, or hides it if it is shown (`toggle-popover`).
    TogglePopover,
    /// Shows a popover (`show-popover`).
    ShowPopover,
    /// Hides a popover (`hide-popover`).
    HidePopover,
    /// A command of your own, which must start with `--` (`--rotate`, `--next-slide`): the
    /// browser does nothing with it but fire a `command` event on the target, handled with
    /// [`Element::on_command`].
    Custom(Str),
}

impl Command {
    /// A [`Command::Custom`]. Panics if `name` does not start with `--`.
    pub fn custom(name: impl Into<Str>) -> Self {
        let command = Command::Custom(name.into());
        command.check();
        command
    }

    /// The value of the `command` attribute (`"show-modal"`, `"--rotate"`…).
    pub fn as_str(&self) -> &str {
        match self {
            Command::ShowModal => "show-modal",
            Command::Close => "close",
            Command::RequestClose => "request-close",
            Command::TogglePopover => "toggle-popover",
            Command::ShowPopover => "show-popover",
            Command::HidePopover => "hide-popover",
            Command::Custom(name) => name,
        }
    }

    /// Browsers ignore a custom command that does not start with `--`: a mistake caught
    /// when the view is built rather than a button that silently does nothing.
    fn check(&self) {
        if let Command::Custom(name) = self {
            assert!(
                name.starts_with("--") && name.len() > 2,
                "active: a custom command starts with `--`, like `--rotate` (got {name:?})"
            );
        }
    }
}

/// How a popover behaves: the value of the `popover` attribute written by
/// [`Element::popover`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Popover {
    /// Light dismiss (`popover="auto"`): a click outside or Escape closes it, and opening
    /// another `auto` popover closes it (menus, pickers). The usual choice.
    #[default]
    Auto,
    /// Opened and closed only by its buttons or your code (`popover="manual"`): toasts,
    /// several panels open at once.
    Manual,
    /// A tooltip (`popover="hint"`): closes on light dismiss like `auto`, but opening it
    /// leaves the `auto` popovers open. Browsers that do not know `hint` treat it as
    /// `manual`.
    Hint,
}

impl Popover {
    fn as_str(self) -> &'static str {
        match self {
            Popover::Auto => "auto",
            Popover::Manual => "manual",
            Popover::Hint => "hint",
        }
    }
}

impl Element {
    /// Makes this button run `command` on the element whose id is `id` (the `commandfor`
    /// and `command` attributes): open a dialog, close it, toggle a popover, with no code.
    /// The target must be in the same page (or the same shadow root).
    ///
    /// ```
    /// use active::{html::*, Command, Node};
    ///
    /// let view = div()
    ///     .child(button().command_for("confirm", Command::ShowModal).text("Delete…"))
    ///     .child(
    ///         dialog()
    ///             .id("confirm")
    ///             .child(p().text("Delete this file?"))
    ///             .child(button().command_for("confirm", Command::Close).text("Cancel")),
    ///     );
    /// assert_eq!(
    ///     Node::from(view).render(),
    ///     r#"<div><button commandfor="confirm" command="show-modal">Delete…</button><dialog id="confirm"><p>Delete this file?</p><button commandfor="confirm" command="close">Cancel</button></dialog></div>"#
    /// );
    /// ```
    ///
    /// Panics if `command` is a [`Command::Custom`] that does not start with `--`.
    #[must_use]
    pub fn command_for(self, id: impl Into<Str>, command: Command) -> Self {
        command.check();
        let value = match command {
            Command::Custom(name) => name,
            builtin => Str::Owned(builtin.as_str().to_owned()),
        };
        self.attr("commandfor", id).attr("command", value)
    }

    /// Makes the element a popover (the `popover` attribute): hidden until a button with
    /// [`command_for`](Element::command_for) shows it, drawn above the page (no `z-index`
    /// to fight with), closed by Escape and, for [`Popover::Auto`], by a click outside.
    ///
    /// ```
    /// use active::{html::*, Command, Node, Popover};
    ///
    /// let menu = nav()
    ///     .child(button().command_for("menu", Command::TogglePopover).text("Menu"))
    ///     .child(ul().id("menu").popover(Popover::Auto).child(li().child(a().href("/docs").text("Docs"))));
    /// assert!(Node::from(menu).render().contains(r#"<ul id="menu" popover="auto">"#));
    /// ```
    #[must_use]
    pub fn popover(self, kind: Popover) -> Self {
        self.attr("popover", kind.as_str())
    }

    /// Calls `handler` when a button sends `command` to this element (the `command` event,
    /// in the browser): give a dialog, a carousel or any element commands of its own
    /// ([`Command::custom`]). On a built-in command, the handler runs before the browser
    /// acts, and can cancel it with [`Event::prevent_default`].
    ///
    /// ```
    /// use active::{html::*, use_state, Command};
    ///
    /// let angle = use_state(0);
    /// let view = div()
    ///     .child(button().command_for("photo", Command::custom("--rotate")).text("Rotate"))
    ///     .child(
    ///         img()
    ///             .id("photo")
    ///             .attr("src", "/cat.jpg")
    ///             .on_command(Command::custom("--rotate"), move |_| angle.update(|a| *a += 90))
    ///             .style_dyn("rotate", move || format!("{}deg", angle.get())),
    ///     );
    /// ```
    ///
    /// Panics if `command` is a [`Command::Custom`] that does not start with `--`.
    #[must_use]
    pub fn on_command(self, command: Command, handler: impl Fn(Event) + 'static) -> Self {
        command.check();
        self.on("command", move |e| {
            if e.command() == command.as_str() {
                handler(e);
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html::*;
    use crate::view::Node;

    #[test]
    fn commands_and_popovers_are_plain_escaped_attributes() {
        let html = |e: Element| Node::from(e).render();
        let cases = [
            (Command::ShowModal, "show-modal"),
            (Command::Close, "close"),
            (Command::RequestClose, "request-close"),
            (Command::TogglePopover, "toggle-popover"),
            (Command::ShowPopover, "show-popover"),
            (Command::HidePopover, "hide-popover"),
            (Command::custom("--next"), "--next"),
        ];
        for (command, value) in cases {
            assert_eq!(command.as_str(), value);
            assert_eq!(
                html(button().command_for("d", command)),
                format!(r#"<button commandfor="d" command="{value}"></button>"#)
            );
        }
        assert_eq!(
            html(button().command_for(r#"a"<b>&"#, Command::custom(r#"--x"y<"#))),
            r#"<button commandfor="a&quot;&lt;b&gt;&amp;" command="--x&quot;y&lt;"></button>"#
        );
        for (kind, value) in [
            (Popover::Auto, "auto"),
            (Popover::Manual, "manual"),
            (Popover::Hint, "hint"),
        ] {
            assert_eq!(
                html(div().popover(kind)),
                format!(r#"<div popover="{value}"></div>"#)
            );
        }
        assert_eq!(Popover::default(), Popover::Auto);
        // A handler adds nothing to the server's HTML.
        assert_eq!(
            html(dialog().id("d").on_command(Command::Close, |_| {})),
            r#"<dialog id="d"></dialog>"#
        );
    }

    #[test]
    #[should_panic(expected = "starts with `--`")]
    fn a_custom_command_without_dashes_is_refused() {
        let _ = button().command_for("d", Command::Custom("rotate".into()));
    }

    #[test]
    #[should_panic(expected = "starts with `--`")]
    fn a_bare_double_dash_is_refused() {
        let _ = Command::custom("--");
    }
}
