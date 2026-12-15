//! Model picking and camera. Controller I/O is handled by the profile editor.
use super::*;
use crate::graphics::{controller::Control, products::Wolverine};
use std::f32::consts::PI;

#[derive(Clone, Copy, Default)]
struct Selection {
    rear: bool,
    pinned: Option<Control>,
    customize: bool,
}

fn pick(model: Wolverine, rear: bool, view: Camera, pointer: Vec2) -> Option<Control> {
    model
        .controls(rear)
        .iter()
        .copied()
        .filter_map(|key| {
            let delta = pointer - view.project(key.anchor(model));
            let distance = delta.length() / view.zoom;
            (distance <= key.radius()).then_some((distance, key))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, key)| key)
}

impl App {
    pub(super) fn controller_map(
        &self,
        u: &Ui,
        layout: &Layout,
        model: Wolverine,
        view: &mut Camera,
        response: &Response,
        mut editor: Option<&mut gamepad::Editor>,
    ) -> Option<(Control, f32)> {
        let id = u.id().with(("wolverine", model));
        let saved = u.data(|data| data.get_temp::<Selection>(id));
        let mut state = saved.unwrap_or_default();
        #[cfg(feature = "visual-fixtures")]
        if self.snapshot_mode && saved.is_none() {
            state.rear = std::env::args().any(|a| a == "--controller-back");
            let slot = std::env::args()
                .find_map(|a| a.strip_prefix("--controller-slot=")?.parse::<u8>().ok());
            state.pinned = model
                .controls(state.rear)
                .iter()
                .find(|k| Some(**k as u8) == slot)
                .copied();
        }
        let s = layout.scale;
        let h = layout.height;
        let p = u.painter();
        let flat = self.prefs.flat_preview;
        let r = layout.inspector;
        let row = layout.row(0.);
        let header = r.top() + 48. * h;
        let nav = if let Some(panel) = editor.as_ref() {
            let customize = self.tab == Tab::Customize || panel.triggers && self.tab == Tab::Mouse;
            if state.customize != customize {
                state.customize = customize;
                state.rear = customize;
                state.pinned = None;
            }
            if panel.show_back {
                state.rear = true;
            }
            let k = s.max(0.85);
            Rect::from_center_size(
                layout.preview_selector().center() - vec2(70. * k, 0.),
                vec2(172., 36.) * k,
            )
        } else {
            self.pane(p, r, 32. * s);
            title(p, row.left(), header, "Button map", 22. * s, WHITE);
            Rect::from_center_size(pos2(row.right() - 86. * s, header), vec2(172., 38.) * s)
        };
        if let Some(rear) = mouse_customize::layer_buttons(
            self,
            u,
            nav,
            "Controller side",
            ["Front", "Rear"],
            state.rear,
            s,
        ) {
            state.rear = rear;
            state.pinned = None;
        }
        let blend = if flat || self.reduced {
            f32::from(state.rear)
        } else {
            let t = u
                .ctx()
                .animate_value_with_time(id.with("turn"), f32::from(state.rear), 0.42)
                .clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        view.rotation[2] += PI * blend;
        if !flat {
            view.rotation[1] -= 0.72 * blend;
            view.fit_wide(Product::Controller(model));
            view.zoom *= s;
        }
        let center = layout.symbol_bounds().center();
        let mut projection = *view;
        if flat {
            projection.zoom *= s;
        }
        let ready = (blend - f32::from(state.rear)).abs() < 0.01 && view.orbit == Orbit::default();
        let hovered = if ready && response.hovered() && !response.dragged() {
            response
                .hover_pos()
                .and_then(|point| pick(model, state.rear, projection, point - center))
        } else {
            None
        };
        let mut selected = hovered;
        let mut clicked = None;
        if hovered.is_some() {
            u.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if response.clicked() {
                clicked = hovered;
            }
        }
        if let Some(panel) = editor.as_mut() {
            panel.show_back = false;
            panel.hover = hovered;
            if let Some(key) = clicked {
                panel.pick(key, self.tab);
            }
            if state.rear && self.tab == Tab::Customize {
                selected = hovered.or(panel.row_hover.take()).or(panel.selected);
            } else if state.rear && panel.triggers {
                selected = hovered.or(panel.row_hover.take());
            }
            state.pinned = None;
        } else {
            let controls = model.controls(state.rear);
            let groups = if state.rear && model.paddles() == 0 {
                [
                    ("Bumpers", &controls[..2]),
                    ("Triggers", &controls[2..4]),
                    ("Extra bumpers", &controls[4..6]),
                ]
            } else if state.rear {
                [
                    ("Shoulders", &controls[..4]),
                    ("Extra bumpers", &controls[4..6]),
                    ("Rear paddles", &controls[6..]),
                ]
            } else {
                [
                    ("Face buttons", &controls[..4]),
                    ("Sticks & navigation", &controls[4..8]),
                    ("Shortcuts", &controls[8..]),
                ]
            };
            for (i, (heading, keys)) in groups.into_iter().enumerate() {
                let y = r.top() + (97. + 119. * i as f32) * h;
                p.hline(
                    row.x_range(),
                    y - 13. * h,
                    Stroke::new(1.0_f32, WHITE.gamma_multiply(0.14)),
                );
                title(p, row.left(), y + 16. * h, heading, 15. * s, WHITE);
                let gap = 8. * s;
                let width = (row.width() + gap) / keys.len() as f32;
                for (j, &key) in keys.iter().enumerate() {
                    let rect = at(
                        row.left() + width * j as f32,
                        y + 38. * h,
                        width - gap,
                        44. * h,
                    );
                    let (a, hover, down) = hit(u, rect, ("map", key as u8), key.label());
                    if a.hovered() || a.has_focus() && u.input(|i| !i.pointer.has_pointer()) {
                        selected = Some(key);
                    }
                    if a.clicked() {
                        clicked = Some(key);
                    }
                    let on = anim(
                        u,
                        a.id.with("lit"),
                        hovered == Some(key) || state.pinned == Some(key),
                    )
                    .max(hover);
                    let cell = rect.shrink(down);
                    p.rect_filled(cell, 11. * s, C::from_black_alpha(86));
                    p.rect_filled(cell, 11. * s, ACC.gamma_multiply(0.16 * on));
                    border(p, cell, 11. * s, mix(WHITE.gamma_multiply(0.13), ACC, on));
                    centered(
                        p,
                        cell.center(),
                        key.legend(),
                        (14. * s).max(11.),
                        mix(ICE, MINT, on),
                    );
                }
            }
            let footer = r.bottom() - 43. * h;
            p.hline(
                row.x_range(),
                footer - 28. * h,
                Stroke::new(1.0_f32, WHITE.gamma_multiply(0.14)),
            );
            label(
                p,
                row.left(),
                footer,
                if self
                    .devices
                    .iter()
                    .any(|d| d.key == self.device && d.pid == 0x0a3f)
                {
                    "Use USB in PC mode to edit"
                } else {
                    "Preview only"
                },
                14. * s,
                MUTED,
            );
            if let Some(key) = clicked {
                state.pinned = (state.pinned != Some(key)).then_some(key);
                u.ctx().request_repaint();
            }
            right(
                p,
                row.right(),
                footer,
                selected
                    .or(state.pinned)
                    .map_or("Select a control", Control::label),
                14. * s,
                if selected.or(state.pinned).is_some() {
                    MINT
                } else {
                    MUTED
                },
            );
        }
        u.data_mut(|data| data.insert_temp(id, state));
        let active = selected.or(state.pinned);
        let amount = anim(u, id.with("highlight"), active.is_some() && ready);
        if let Some(key) = active {
            u.data_mut(|data| data.insert_temp(id.with("last"), key));
        }
        let last = u.data(|data| data.get_temp::<Control>(id.with("last")));
        let key = last.filter(|_| amount > 0.001 && ready)?;
        Some((key, amount))
    }
}

#[test]
fn map_projects_each_button_to_its_own_target() {
    for style in [
        Wolverine::V3,
        Wolverine::V2,
        Wolverine::Ultimate,
        Wolverine::Tournament,
        Wolverine::Chroma,
        Wolverine::V3Tournament,
    ] {
        for rear in [false, true] {
            let mut view = Camera::hero(Product::Controller(style));
            if rear {
                view.rotation[2] += PI;
                view.rotation[1] -= 0.72;
            }
            for &key in style.controls(rear) {
                assert_eq!(
                    pick(style, rear, view, view.project(key.anchor(style))),
                    Some(key)
                );
            }
        }
    }
}
