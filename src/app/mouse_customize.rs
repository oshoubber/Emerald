use super::*;
use crate::hardware::mouse_bindings::{self as bindings, Action, Buttons};
#[path = "button_map.rs"]
mod button_map;

#[derive(Clone, Copy)]
struct Selection {
    shift: bool,
    slot: u8,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            shift: false,
            slot: 3,
        }
    }
}

// Physical inputs stay in the same order on both assignment layers.
fn list_bounds(layout: &Layout) -> Rect {
    let width = (layout.inspector.left() - layout.rail.right() - 96. * layout.scale)
        .min(556. * layout.scale);
    Rect::from_center_size(layout.center_at(435.), vec2(width, 436. * layout.height))
}

#[test]
fn mouse_list_fits_all_buttons_on_both_layers() {
    let buttons = bindings::captured_buttons();
    for shift in [false, true] {
        for slot in bindings::SLOTS {
            assert!(buttons.get(slot, shift).is_some());
        }
    }
    for w in [864., 1220., 1500.] {
        for h in [532., 694., 965.] {
            let layout = Layout::new(at(0., 0., w, h), 7);
            let r = list_bounds(&layout);
            assert!(r.left() > layout.rail.right() + 20.);
            assert!(r.right() < layout.inspector.left() - 20.);
            assert!(r.top() > layout.center_at(201.).y && r.bottom() < h);
            assert!((r.height() - 53. * layout.height) / bindings::SLOTS.len() as f32 >= 22.);
        }
    }
}

impl App {
    pub(super) fn mouse_stage(&mut self, u: &Ui, layout: &Layout, draft: &mut Draft) {
        let id = self.mouse_selection_id();
        let mut selection = mouse_selection(u, id);
        let p = u.painter();
        let s = layout.scale;
        let h = layout.height;
        let can_map = !self.prefs.flat_preview && self.hologram.is_some();
        let offset = if can_map { 81. * s } else { 0. };
        let layer_tab = Rect::from_center_size(
            layout.center_at(179.) - vec2(offset, 0.),
            vec2(246. * s, 43. * h),
        );
        let active = layer_buttons(
            self,
            u,
            layer_tab,
            "Button layer",
            ["Standard", "Hypershift"],
            selection.shift,
            s,
        );
        if let Some(shift) = active {
            selection.shift = shift;
        }

        let buttons = draft.value().buttons;
        if can_map {
            let views = Rect::from_center_size(
                layout.center_at(179.) + vec2(130. * s, 0.),
                vec2(148. * s, 43. * h),
            );
            if let Some(list) = layer_buttons(
                self,
                u,
                views,
                "Button view",
                ["3D", "List"],
                self.prefs.mouse_button_list,
                s,
            ) {
                self.prefs.mouse_button_list = list;
                if !self.read_only
                    && !self.snapshot_mode
                    && let Err(err) = storage::save(&self.prefs)
                {
                    self.alert = Some(("View preference wasn't saved".into(), err));
                }
            }
            if !self.prefs.mouse_button_list {
                #[cfg(feature = "visual-fixtures")]
                if self.snapshot_mode {
                    if std::env::args().any(|a| a == "--side-view") {
                        selection.slot = 5;
                    }
                    if std::env::args().any(|a| a == "--bottom-view") {
                        selection.slot = bindings::PROFILE;
                    }
                }
                button_map::show(self, u, layout, &buttons, &mut selection);
                u.ctx().data_mut(|data| data.insert_temp(id, selection));
                return;
            }
        }
        let bounds = list_bounds(layout);
        self.pane(p, bounds, 22. * s);
        let inner = bounds.shrink2(vec2(10. * s, 8. * h));
        let x = inner.left() + 15. * s;
        let value_x = inner.left() + inner.width() * 0.48;
        let header = inner.top() + 17. * h;
        let size = (14. * s).max(11.5);
        title(p, x, header, "Button", size, MUTED);
        title(p, value_x, header, "Assignment", size, MUTED);
        let top = inner.top() + 37. * h;
        p.hline(
            x..=(inner.right() - 15. * s),
            top - 3. * h,
            Stroke::new(1.0_f32, WHITE.gamma_multiply(0.16)),
        );
        let row_h = (inner.bottom() - top) / bindings::SLOTS.len() as f32;
        for (i, slot) in bindings::SLOTS.into_iter().enumerate() {
            let r = at(inner.left(), top + i as f32 * row_h, inner.width(), row_h);
            let name = bindings::name(slot);
            let mapped = buttons.get(slot, selection.shift);
            let value = mapped.map(Action::label);
            let detail = value
                .as_ref()
                .map_or_else(|| name.to_owned(), |value| format!("{name} · {value}"));
            let (response, hover, down) = hit(u, r, ("mouse input", slot), &detail);
            if response.clicked() {
                selection.slot = slot;
            }
            let current = anim(u, response.id.with("chosen"), selection.slot == slot);
            let t = current.max(hover * 0.53);
            let face = r.shrink2(vec2(down, 0.8 * h + down));
            if t > 0.001 {
                p.rect_filled(face, 8. * s, MINT.gamma_multiply(0.14 * t));
                border(p, face, 8. * s, MINT.gamma_multiply(0.32 * t));
            }
            if response.has_focus() {
                border(p, face, 8. * s, MINT);
            }
            let y = r.center().y;
            title(p, x, y, name, size, mix(WHITE, MINT, current));
            let ink = if mapped.is_none() {
                MUTED
            } else if mapped != bindings::default_action(slot) {
                ACC
            } else {
                ICE
            };
            let value = value.as_deref().unwrap_or("—");
            let display = shortened(p, value, r.right() - value_x - 33. * s, bold(size));
            title(p, value_x, y, &display, size, ink);
            if t > 0.001 {
                glyph(
                    p,
                    pos2(r.right() - 14. * s, y),
                    0xe76c,
                    10. * s,
                    MINT.gamma_multiply(t),
                );
            }
            if display != value || slot == bindings::PROFILE {
                response.on_hover_text(if slot == bindings::PROFILE {
                    format!("{detail} (underside)")
                } else {
                    detail
                });
            }
        }
        u.ctx().data_mut(|data| data.insert_temp(id, selection));
    }

    pub(super) fn mouse_controls(
        &mut self,
        u: &mut Ui,
        layout: &Layout,
        _d: &Device,
        draft: &mut Draft,
    ) {
        let selection = mouse_selection(u, self.mouse_selection_id());
        let value = draft.value();
        let p = u.painter().clone();
        let s = layout.scale;
        let h = layout.height;
        let band = |y, height| {
            let r = layout.row(y);
            at(r.left(), r.top(), r.width(), height * h)
        };
        let caption = band(89., 32.);
        title(
            &p,
            caption.left(),
            caption.center().y,
            "Scroll wheel",
            (17. * s).max(14.),
            WHITE,
        );

        let r = band(129., 41.);
        title(
            &p,
            r.left(),
            r.center().y,
            "Scroll mode",
            (15. * s).max(12.),
            WHITE,
        );
        if let Some(mode) = value.scroll_mode {
            let bar = Rect::from_min_max(pos2(r.right() - r.width() * 0.59, r.top()), r.max);
            if let Some(free) = layer_buttons(
                self,
                u,
                bar,
                "Scroll mode",
                ["Tactile", "Free-spin"],
                mode == ScrollMode::FreeSpin,
                s,
            ) {
                draft.edit(Change::ScrollMode(if free {
                    ScrollMode::FreeSpin
                } else {
                    ScrollMode::Tactile
                }));
            }
        } else {
            unavailable(&p, r, s);
        }

        for (r, name, detail, on, change) in [
            (
                band(184., 48.),
                "Smart-Reel",
                "Switch to free-spin during a fast scroll",
                value.smart_reel,
                Change::SmartReel as fn(bool) -> Change,
            ),
            (
                band(244., 48.),
                "Scroll acceleration",
                "Scroll farther as the wheel turns faster",
                value.scroll_acceleration,
                Change::ScrollAcceleration,
            ),
        ] {
            if let Some(next) = wheel_switch(u, r, s, name, detail, on) {
                draft.edit(change(next));
            }
        }
        let divider = band(309., 0.);
        p.line_segment(
            [divider.left_top(), divider.right_top()],
            Stroke::new(1.0_f32, c(0x304843)),
        );
        let heading = band(325., 32.);
        title(
            &p,
            heading.left(),
            heading.center().y,
            "Button assignment",
            (17. * s).max(14.),
            WHITE,
        );
        if let Some(profile) = value.buttons.profile {
            right(
                &p,
                heading.right(),
                heading.center().y,
                &format!("Profile {profile}"),
                (13. * s).max(11.),
                MUTED,
            );
        }
        let r = band(368., 24.);
        title(
            &p,
            r.left(),
            r.center().y,
            bindings::name(selection.slot),
            (15. * s).max(12.),
            MINT,
        );
        right(
            &p,
            r.right(),
            r.center().y,
            if selection.shift {
                "Hypershift"
            } else {
                "Standard"
            },
            (12. * s).max(11.),
            MUTED,
        );

        if let Some(edit) = assignment(
            u,
            band(402., 48.),
            s,
            selection,
            &value.buttons,
            draft,
            &self.prefs.macros,
        ) {
            self.open_assignment(u.ctx(), assignment::Target::Mouse(edit));
        }
        if action(
            u,
            band(484., 45.),
            "HyperSpeed pairing",
            false,
            self.overlay.is_none(),
        ) {
            self.open_pairing(u.ctx());
        }
    }

    fn mouse_selection_id(&self) -> Id {
        Id::new(("mouse customization", &self.device))
    }
}

fn mouse_selection(u: &Ui, id: Id) -> Selection {
    u.ctx()
        .data_mut(|data| data.get_temp::<Selection>(id))
        .unwrap_or_default()
}

pub(in crate::app) fn layer_buttons(
    app: &App,
    u: &Ui,
    r: Rect,
    key: &str,
    names: [&str; 2],
    selected: bool,
    s: f32,
) -> Option<bool> {
    let p = u.painter();
    let k = r.height() * 0.5;
    p.rect_filled(r, k, C::from_black_alpha(95));
    border(p, r, k, c(0x344d48));
    let inner = r.shrink(3. * s);
    let w = inner.width() * 0.5;
    let cell = |offset| at(inner.left() + w * offset, inner.top(), w, inner.height());
    app.lens(p, cell(anim(u, u.id().with((key, "selection")), selected)));
    let mut change = None;
    for (i, name) in names.into_iter().enumerate() {
        let value = i != 0;
        let face = cell(i as f32);
        let (a, hover, down) = hit(u, face, (key, i), name);
        let active = selected == value;
        let radius = face.height() * 0.5;
        p.rect_filled(
            face.shrink(down),
            radius,
            ACC.gamma_multiply((0.12 * hover - 0.04 * down).max(0.)),
        );
        if a.has_focus() {
            border(p, face, radius, MINT);
        }
        centered(
            p,
            face.center(),
            name,
            (14. * s).max(12.),
            mix(MUTED, WHITE, if active { 1. } else { hover }),
        );
        if a.clicked() && !active {
            change = Some(value);
        }
    }
    change
}

fn unavailable(p: &Painter, r: Rect, s: f32) {
    right(
        p,
        r.right(),
        r.center().y,
        "Unavailable",
        (13. * s).max(11.),
        MUTED,
    );
}

fn wheel_switch(
    u: &Ui,
    r: Rect,
    s: f32,
    name: &str,
    detail: &str,
    on: Option<bool>,
) -> Option<bool> {
    let p = u.painter();
    let button = Rect::from_min_max(pos2(r.right() - 47., r.top()), r.max);
    if let Some(on) = on {
        title(
            p,
            r.left(),
            r.center().y - (9.5 * s).max(7.5),
            name,
            (15. * s).max(12.),
            WHITE,
        );
        let font = (12. * s).max(10.);
        let short = shortened(
            p,
            detail,
            button.left() - r.left() - 8.,
            FontId::proportional(font),
        );
        label(
            p,
            r.left(),
            r.center().y + (11. * s).max(8.5),
            &short,
            font,
            MUTED,
        );
        if short != detail {
            u.interact(
                Rect::from_min_max(r.min, pos2(button.left(), r.bottom())),
                u.id().with((name, "help")),
                Sense::hover(),
            )
            .on_hover_text(detail);
        }
        toggle(u, button, name, on).then_some(!on)
    } else {
        title(p, r.left(), r.center().y, name, (15. * s).max(12.), WHITE);
        unavailable(p, r, s);
        None
    }
}

fn assignment(
    u: &mut Ui,
    r: Rect,
    s: f32,
    selection: Selection,
    buttons: &Buttons,
    draft: &mut Draft,
    macros: &[MacroDefinition],
) -> Option<bindings::Edit> {
    let p = u.painter().clone();
    let current = buttons.get(selection.slot, selection.shift);
    let can_edit = buttons.editable(selection.slot, selection.shift);
    let unread = draft.buttons_read_at.is_none();
    let target = (buttons.profile, selection.slot, selection.shift);
    let (response, hover, down) = if can_edit {
        let (a, hover, down) = hit(u, r, ("assign button", target), "Change button assignment");
        (Some(a), hover, down)
    } else {
        (None, 0., 0.)
    };
    let face = r.shrink(down);
    glass(&p, face, 12. * s, 0., hover, c(0x162521));
    let focus = response.as_ref().is_some_and(Response::has_focus);
    if focus {
        border(&p, face, 12. * s, MINT);
    }
    let text = current.map_or_else(
        || {
            if unread {
                "—".into()
            } else {
                "Assignment unavailable".into()
            }
        },
        |action| {
            if let Action::Keyboard(m, k) = action
                && let Some(entry) = macros
                    .iter()
                    .find(|entry| entry.mouse_shortcut() == Some((m, k)))
            {
                format!("{}  ·  {}", entry.name, entry.trigger)
            } else {
                action.label()
            }
        },
    );
    let text_size = (15. * s).max(12.);
    let short = shortened(&p, &text, r.width() - 52. * s, bold(text_size));
    title(
        &p,
        face.left() + 14. * s,
        face.center().y,
        &short,
        text_size,
        if can_edit { WHITE } else { MUTED },
    );

    let Some(response) = response else {
        let reason = if unread {
            None
        } else if buttons.profile.is_none() && !buttons.note.is_empty() {
            Some(buttons.note.as_str())
        } else {
            buttons.reason(selection.slot, selection.shift)
        };
        if let Some(reason) = reason {
            let font = (12. * s).max(11.);
            let summary = shortened(&p, reason, r.width(), FontId::proportional(font));
            label(&p, r.left(), r.bottom() + 12. * s, &summary, font, MUTED);
            u.interact(
                r.expand2(vec2(0., 16. * s)),
                u.id().with(("button reason", target)),
                Sense::hover(),
            )
            .on_hover_text(reason);
        }
        return None;
    };
    glyph(
        &p,
        face.right_center() - vec2(17. * s, 0.),
        0xe70f,
        (12. * s).max(10.),
        mix(MUTED, ACC, hover),
    );
    let clicked = response.clicked();
    if short != text {
        response.on_hover_text(&text);
    }
    if clicked {
        buttons.edit(selection.slot, selection.shift, current?)
    } else {
        None
    }
}
