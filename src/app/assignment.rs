//! Shared assignment dialog. The only write made here is to the active draft.
use super::devices::keyboard_ui::{binding_summary, key_change, key_name};
use super::*;
use crate::hardware::mouse_bindings::{self as mouse, Action};
use crate::keyboard::{Assignment, Pulse, Turbo};
mod input;
mod view;
pub(crate) use input::{disarm, window_key};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Category {
    Keyboard,
    Mouse,
    Macro,
    Media,
    Sensitivity,
    Device,
    Profile,
    Lighting,
}
use Category::{Device, Keyboard, Lighting, Macro, Media, Mouse, Profile, Sensitivity};

impl Category {
    fn name(self) -> &'static str {
        match self {
            Keyboard => "Keyboard",
            Mouse => "Mouse",
            Macro => "Macro",
            Media => "Media",
            Sensitivity => "Sensitivity",
            Device => "Device",
            Profile => "Profile",
            Lighting => "Lighting",
        }
    }
    fn icon(self) -> u32 {
        match self {
            Keyboard => 0xe765,
            Mouse => 0xe962,
            Macro => 0xe768,
            Media => 0xe8d6,
            Sensitivity => 0xe81d,
            Device => 0xe8b7,
            Profile => 0xe80a,
            Lighting => 0xe790,
        }
    }
    fn action(action: Action) -> Self {
        match action {
            Action::Dpi(_) | Action::Clutch(_) => Sensitivity,
            Action::Keyboard(..) => Keyboard,
            Action::Media(_) => Media,
            Action::Mouse(_) | Action::DoubleClick | Action::ScrollMode => Mouse,
            _ => Device,
        }
    }
}
#[derive(Clone)]
pub(super) enum Target {
    Mouse(mouse::Edit),
    Key {
        source: u16,
        shifted: bool,
        current: Option<Assignment>,
    },
}
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Mouse(Action),
    Key(Option<Assignment>),
}
impl Value {
    fn same_option(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Mouse(Action::Clutch(_)), Self::Mouse(Action::Clutch(_))) => true,
            (
                Self::Key(Some(Assignment::Effect(a, _))),
                Self::Key(Some(Assignment::Effect(b, _))),
            ) => a == b,
            _ => self == other,
        }
    }
    fn label(&self) -> String {
        match self {
            Self::Mouse(a) => a.label(),
            Self::Key(Some(k)) => binding_summary(k),
            Self::Key(None) => "Restore default".into(),
        }
    }
}
#[derive(Clone)]
pub(super) struct Editor {
    device: String,
    target: Target,
    category: Category,
    choice: Option<Value>,
    extended: bool,
    repeat: Repeat,
    interval: u16,
    count: u16,
    show_turbo: bool,
    listening: bool,
    error: Option<&'static str>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Repeat {
    Standard,
    Held,
    Fixed,
}
impl Editor {
    #[cfg(feature = "visual-fixtures")]
    pub(super) fn preview(&mut self) {
        if !self.mouse() {
            self.pick(5);
            if std::env::args().any(|a| a == "--turbo-fixture") {
                self.select(Mouse);
                self.choice = Some(Value::Key(Some(Assignment::Mouse(
                    crate::keyboard::MouseAction::Left,
                ))));
                self.repeat = Repeat::Fixed;
            } else if std::env::args().any(|a| a == "--held-fixture") {
                self.listening = false;
                self.show_turbo = true;
                self.repeat = Repeat::Held;
            }
            return;
        }
        self.pick(224);
        self.pick(225);
        self.pick(19);
        if std::env::args().any(|a| a == "--extended") {
            self.extended = true;
        }
        if std::env::args().any(|a| a == "--sensitivity") {
            self.select(Sensitivity);
            self.choice = Some(Value::Mouse(Action::Clutch(400)));
        }
    }
    fn new(device: String, target: Target) -> Self {
        let mut editor = Self {
            device,
            target,
            category: Keyboard,
            choice: None,
            extended: false,
            repeat: Repeat::Standard,
            interval: 100,
            count: 5,
            show_turbo: false,
            listening: true,
            error: None,
        };
        if let Target::Key {
            current: Some(binding),
            ..
        } = &editor.target
        {
            let output = match binding {
                Assignment::Turbo(t) => {
                    editor.interval = t.interval_ms;
                    editor.repeat = if let Some(count) = t.count {
                        editor.count = count;
                        Repeat::Fixed
                    } else {
                        Repeat::Held
                    };
                    editor.show_turbo = matches!(t.output, Pulse::Key(_));
                    Some(t.output)
                }
                other => Pulse::from_binding(other),
            };
            if let Some(pulse) = output {
                if matches!(pulse, Pulse::Mouse(_)) {
                    editor.category = Mouse;
                }
                editor.listening = false;
                editor.choice = Some(Value::Key(Some(pulse.binding())));
            }
        }
        editor
    }
    fn proposed(&self, binding: &Assignment) -> Assignment {
        if self.repeat != Repeat::Standard
            && matches!(self.category, Mouse | Keyboard)
            && let Some(output) = Pulse::from_binding(binding)
        {
            Assignment::Turbo(Turbo {
                output,
                interval_ms: self.interval,
                count: (self.repeat == Repeat::Fixed).then_some(self.count),
            })
        } else {
            binding.clone()
        }
    }
    fn mouse(&self) -> bool {
        matches!(self.target, Target::Mouse(_))
    }
    fn modal_label(binding: &Assignment) -> String {
        if let Assignment::Turbo(t) = binding {
            let target = binding_summary(&t.output.binding());
            let mode = t
                .count
                .map_or_else(|| "Held".to_owned(), |n| format!("{n}×"));
            format!("{target} · {mode} · {} ms", t.interval_ms)
        } else {
            binding_summary(binding)
        }
    }
    fn current(&self) -> String {
        match &self.target {
            Target::Mouse(edit) => edit.action.label(),
            Target::Key {
                current: Some(k), ..
            } => Self::modal_label(k),
            Target::Key { shifted: true, .. } => "Use Standard".into(),
            Target::Key { source, .. } => key_name(*source),
        }
    }
    fn change(&self, draft: &Draft) -> Option<Change> {
        match (&self.target, self.choice.as_ref()?) {
            (Target::Mouse(old), Value::Mouse(new)) => {
                let b = &draft.value().buttons;
                if b.get(old.slot, old.shift) != Some(old.action)
                    || b.edit(old.slot, old.shift, old.action) != Some(*old)
                {
                    return None;
                }
                let edit = b.edit(old.slot, old.shift, *new)?;
                (edit.action != old.action).then_some(Change::MouseButton(edit))
            }
            (
                Target::Key {
                    source,
                    shifted,
                    current,
                },
                Value::Key(output),
            ) => key_change(
                &draft.value().keyboard,
                *source,
                *shifted,
                current.as_ref(),
                output.as_ref().map(|v| self.proposed(v)),
            ),
            _ => None,
        }
    }
    fn select(&mut self, category: Category) {
        self.repeat = Repeat::Standard;
        self.show_turbo = false;
        self.category = category;
        self.choice = None;
        self.error = None;
        self.listening = category == Keyboard;
    }
    fn options(&self, app: &App, draft: &Draft) -> Vec<(String, Value)> {
        let cat = self.category;
        let mut items = Vec::new();
        if let Target::Mouse(edit) = self.target {
            if cat == Macro {
                for m in &app.prefs.macros {
                    if let Some((mods, key)) = m.mouse_shortcut() {
                        items.push((
                            format!("{}  ·  {}", m.name, m.trigger),
                            Value::Mouse(Action::Keyboard(mods, key)),
                        ));
                    }
                }
            } else {
                for mut a in mouse::actions(edit.slot, edit.shift) {
                    if Category::action(a) != cat {
                        continue;
                    }
                    let name = if matches!(a, Action::Clutch(_)) {
                        if let Action::Clutch(dpi) = edit.action {
                            a = Action::Clutch(dpi);
                        }
                        "Sensitivity clutch".into()
                    } else {
                        a.label()
                    };
                    items.push((name, Value::Mouse(a)));
                }
            }
        } else if let Target::Key {
            shifted, current, ..
        } = &self.target
        {
            match cat {
                Device => {
                    items.push((
                        if *shifted {
                            "Use Standard"
                        } else {
                            "Restore default"
                        }
                        .into(),
                        Value::Key(None),
                    ));
                    items.push(("Disabled".into(), Value::Key(Some(Assignment::Key(0)))));
                }
                Media => {
                    for k in (0xa6..=0xb7).chain([0x6c, 0xdf]) {
                        items.push((key_name(k), Value::Key(Some(Assignment::Key(k)))));
                    }
                }
                _ => {
                    let color = match current {
                        Some(Assignment::Effect(e, rgb)) if e.colored() => Some(*rgb),
                        _ => None,
                    };
                    for k in app.binding_choices(cat, draft, color) {
                        items.push((binding_summary(&k), Value::Key(Some(k))));
                    }
                }
            }
        }
        items
    }
}
impl App {
    pub(super) fn open_assignment(&mut self, ctx: &Context, target: Target) {
        self.open(
            Overlay::Assignment(Box::new(Editor::new(self.device.clone(), target))),
            ctx,
        );
    }

    pub(super) fn assignment_modal(&mut self, ctx: &Context, editor: &mut Editor, t: f32) {
        let Some(d) = self
            .devices
            .iter()
            .find(|d| d.key == editor.device && !d.waiting && self.device == d.key)
        else {
            self.closing = true;
            disarm();
            ctx.request_repaint();
            return;
        };
        let Some(draft) = self.drafts.get(&d.key) else {
            self.closing = true;
            disarm();
            ctx.request_repaint();
            return;
        };
        let screen = ctx.screen_rect();
        let scale = ((screen.width() - 28.) / 990.)
            .min((screen.height() - 28.) / 644.)
            .min(1.);
        let size = vec2(990., 644.) * scale;
        let id = Id::new("button assignment modal");
        let area = Area::new(id)
            .order(Order::Foreground)
            .fixed_pos(screen.center() - size * 0.5)
            .default_size(size)
            .movable(false)
            .fade_in(false);
        let mut close = false;
        let mut pending = None;
        let response = Modal::new(id)
            .area(area)
            .frame(Frame::NONE)
            .backdrop_color(C::from_black_alpha((168. * t) as u8))
            .show(ctx, |u| {
                let (_, r) = u.allocate_space(size);
                let mut inner = u.new_child(UiBuilder::new().max_rect(r));
                inner.set_opacity(t);
                if self.closing {
                    inner.disable()
                }
                let u = &mut inner;
                let p = u.painter();
                p.add(
                    epaint::RectShape::filled(
                        r.translate(vec2(0., 10.)),
                        26,
                        C::from_black_alpha(170),
                    )
                    .with_blur_width(46.),
                );
                self.pane(p, r, 26. * scale);
                p.rect_filled(
                    r.shrink(1.),
                    25. * scale,
                    C::from_rgba_unmultiplied(12, 21, 22, 218),
                );
                border(p, r, 26. * scale, WHITE.gamma_multiply(0.20));
                let wash = p.with_clip_rect(r.shrink(1.));
                glow(
                    &wash,
                    r.left_center(),
                    r.width() * 0.28,
                    r.height() * 0.43,
                    ACC.gamma_multiply(0.065),
                );
                glow(
                    &wash,
                    r.right_center(),
                    r.width() * 0.38,
                    r.height() * 0.41,
                    c(0x6696ff).gamma_multiply(0.10),
                );
                close = editor.header(u, r, scale, name(d));
                editor.navigation(u, r, scale);
                let body = at(
                    r.left() + 240. * scale,
                    r.top() + 128. * scale,
                    721. * scale,
                    404. * scale,
                );
                if editor.category == Keyboard {
                    editor.board(u, body, scale)
                } else {
                    editor.options_view(u, body, scale, self, draft)
                }
                let change = editor.change(draft);
                let (cancel, assign) =
                    editor.footer(u, r, scale, change.is_some() && !self.writing);
                close |= cancel;
                if assign {
                    pending = change;
                }
            });
        self.closing |= response.should_close() || close;
        if !self.closing
            && let Some(change) = pending
            && let Some(draft) = self.drafts.get_mut(&editor.device)
        {
            draft.edit(change);
            self.closing = true;
        }
        editor.arm(!self.closing && self.native_shell && ctx.input(|i| i.focused));
        if self.closing {
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
fn test_editor() -> Editor {
    let buttons = mouse::captured_buttons();
    Editor::new(
        "mouse".into(),
        Target::Mouse(buttons.edit(3, false, Action::Mouse(3)).unwrap()),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn click_keys_then_assign_on_compact_and_regular_boards() {
        for s in [0.88, 1.] {
            let ctx = Context::default();
            setup(&ctx);
            let mut editor = test_editor();
            let mut draft = Draft::default();
            draft.live.buttons = mouse::captured_buttons();
            let mut assigned = false;
            for point in [
                pos2(267., 517.),
                pos2(288., 482.),
                pos2(789., 408.),
                pos2(895., 602.),
            ] {
                let pos = point * s;
                for pressed in [None, Some(true), Some(false)] {
                    let mut input = RawInput {
                        screen_rect: Some(at(0., 0., 1000., 660.)),
                        ..Default::default()
                    };
                    input.events.push(Event::PointerMoved(pos));
                    if let Some(pressed) = pressed {
                        input.events.push(Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        });
                    }
                    let _ = ctx.run(input, |ctx| {
                        CentralPanel::default().frame(Frame::NONE).show(ctx, |u| {
                            editor.board(u, at(240. * s, 128. * s, 721. * s, 404. * s), s);
                            assigned |= editor
                                .footer(
                                    u,
                                    at(0., 0., 990. * s, 644. * s),
                                    s,
                                    editor.change(&draft).is_some(),
                                )
                                .1;
                        });
                    });
                }
            }
            assert!(assigned);
            assert_eq!(editor.choice, Some(Value::Mouse(Action::Keyboard(3, 19))));
        }
    }
    #[test]
    fn changes_only_the_original_slot_and_profile() {
        let mut draft = Draft::default();
        draft.live.buttons = mouse::captured_buttons();
        let mut editor = test_editor();
        assert!(editor.change(&draft).is_none());
        editor.choice = Some(Value::Mouse(Action::Default));
        assert!(editor.change(&draft).is_none());
        editor.choice = Some(Value::Mouse(Action::Keyboard(3, 19)));
        let change = editor.change(&draft).unwrap();
        assert!(draft.staged.is_empty());
        draft.live.buttons.profile = Some(2);
        assert!(editor.change(&draft).is_none());
        draft.live.buttons.profile = Some(1);
        draft.edit(change);
        let value = draft.value();
        assert_eq!(value.buttons.get(3, false), Some(Action::Keyboard(3, 19)));
        assert_eq!(value.buttons.get(3, true), draft.live.buttons.get(3, true));
        assert!(editor.change(&draft).is_none());
    }
    #[test]
    fn reopen_turbo_binding_and_return_to_standard_without_losing_the_click() {
        let click = crate::keyboard::MouseAction::Left;
        let mut draft = Draft::default();
        let mut editor = Editor::new(
            "kb".into(),
            Target::Key {
                source: 86,
                shifted: false,
                current: None,
            },
        );
        editor.select(Mouse);
        editor.choice = Some(Value::Key(Some(Assignment::Mouse(click))));
        editor.repeat = Repeat::Fixed;
        editor.interval = 80;
        editor.count = 8;
        draft.edit(editor.change(&draft).unwrap());
        let current = draft.value().keyboard.standard[&86].clone();
        assert_eq!(
            current,
            Assignment::Turbo(Turbo {
                output: Pulse::Mouse(click),
                count: Some(8),
                interval_ms: 80
            })
        );
        let mut edit = Editor::new(
            "kb".into(),
            Target::Key {
                source: 86,
                shifted: false,
                current: Some(current),
            },
        );
        assert_eq!(edit.category, Mouse);
        assert_eq!((edit.count, edit.interval), (8, 80));
        assert!(edit.change(&draft).is_none());
        edit.repeat = Repeat::Standard;
        draft.edit(edit.change(&draft).unwrap());
        assert_eq!(
            draft.value().keyboard.standard[&86],
            Assignment::Mouse(click)
        );
    }

    #[test]
    fn keyboard_edit_preserves_other_rules_and_rejects_stale_selection() {
        let mut draft = Draft::default();
        draft.live.keyboard.snap_enabled = true;
        let mut editor = Editor::new(
            "kb".into(),
            Target::Key {
                source: 65,
                shifted: false,
                current: None,
            },
        );
        editor.pick(5);
        let change = editor.change(&draft).unwrap();
        draft.edit(change);
        let cfg = draft.value().keyboard;
        assert!(cfg.snap_enabled && cfg.remaps_enabled && cfg.enabled);
        assert_eq!(cfg.standard.get(&65), Some(&Assignment::Key(66)));
        assert!(editor.change(&draft).is_none());
    }
}
