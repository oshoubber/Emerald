//! A single active lead, anchored to the same camera as the device geometry.
use super::*;
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy)]
struct Pin {
    slot: u8,
    point: [f32; 3],
}
const fn pin(slot: u8, x: f32, y: f32, z: f32) -> Pin {
    Pin {
        slot,
        point: [x, y, z],
    }
}

const TOP: [Pin; 9] = [
    pin(1, -21., -41., 22.),
    pin(2, 21., -45., 22.),
    pin(52, -11., -33., 30.),
    pin(53, 11., -33., 30.),
    pin(9, 0., -43., 37.),
    pin(3, 0., -33., 41.7),
    pin(10, 0., -23., 37.),
    pin(bindings::SCROLL_MODE, 0., -12., 40.),
    pin(96, 0., -2., 42.),
];
const SIDE: [Pin; 3] = [
    pin(15, -33., -25., 11.),
    pin(5, -29., -10., 18.),
    pin(4, -32., 8., 19.),
];
const UNDER: [Pin; 1] = [pin(bindings::PROFILE, -17., -22., -2.3)];
const FACES: [&[Pin]; 3] = [&TOP, &SIDE, &UNDER];

fn face_for(slot: u8) -> usize {
    FACES
        .iter()
        .position(|face| face.iter().any(|p| p.slot == slot))
        .unwrap_or(0)
}

fn camera(position: f32, scale: f32) -> Camera {
    let side = (1. - (position - 1.).abs()).max(0.);
    let under = (position - 1.).max(0.);
    let top = (1. - position).max(0.);
    Camera {
        rotation: [
            -0.35 * top - FRAC_PI_2 * side - 0.18 * under,
            0.27 * top + 0.09 * side - 0.22 * under,
            0.19 * top + (FRAC_PI_2 - 0.26) * side + (PI - 0.19) * under,
        ],
        zoom: scale * (2.61 + 0.45 * side),
        ..Camera::hero(Product::BASILISK)
    }
}

fn views(app: &App, u: &Ui, layout: &Layout, selection: &mut Selection) -> f32 {
    let s = layout.scale;
    let p = u.painter();
    let r = Rect::from_center_size(layout.center_at(633.), vec2(326., 42.) * s);
    p.rect_filled(r, 21. * s, C::from_black_alpha(110));
    border(p, r, 21. * s, c(0x344d48));
    let inside = r.shrink(3. * s);
    let w = inside.width() / 3.;
    let cell = |step: f32| at(inside.left() + w * step, inside.top(), w, inside.height());
    let id = u.id().with("mouse camera");
    let active = face_for(selection.slot);
    let duration = if app.reduced { 0. } else { 0.39 };
    let position = if app.reduced {
        active as f32
    } else {
        u.ctx()
            .animate_value_with_time(id, active as f32, duration)
            .clamp(0., 2.)
    };
    app.lens(p, cell(position));
    for (i, text) in ["Top", "Side", "Underside"].into_iter().enumerate() {
        let r = cell(i as f32);
        let (a, over, down) = hit(u, r, (id, i), text);
        p.rect_filled(
            r.shrink(down),
            r.height() * 0.5,
            ACC.gamma_multiply(over * 0.115),
        );
        if a.has_focus() {
            border(p, r, r.height() * 0.5, MINT);
        }
        centered(
            p,
            r.center(),
            text,
            (14. * s).max(11.),
            mix(MUTED, WHITE, if active == i { 1. } else { over }),
        );
        if a.clicked() && active != i {
            selection.slot = [3, 5, bindings::PROFILE][i];
            u.ctx().request_repaint();
        }
    }
    position
}

fn target(c: Pos2, cam: Camera, pin: Pin, s: f32) -> Rect {
    let size = match pin.slot {
        1 | 2 => 34.,
        15 | 4 | 5 | bindings::PROFILE => 30.,
        _ => 19.,
    };
    Rect::from_center_size(c + cam.project(pin.point), Vec2::splat(size * s))
}

struct Focus {
    slot: u8,
    hover: f32,
    press: f32,
}

// Hit testing is separate from painting so the part and its label change on the same frame.
fn interact(
    u: &Ui,
    s: f32,
    center: Pos2,
    cam: Camera,
    selection: &mut Selection,
    buttons: &Buttons,
) -> Focus {
    let mut focus = Focus {
        slot: selection.slot,
        hover: 0.,
        press: 0.,
    };
    for &pin in FACES[face_for(selection.slot)] {
        let rect = target(center, cam, pin, s);
        let action = buttons
            .get(pin.slot, selection.shift)
            .map(Action::label)
            .unwrap_or_default();
        let text = format!("{} · {action}", bindings::name(pin.slot));
        let (response, h, d) = hit(u, rect, ("3D mouse", pin.slot), &text);
        if response.clicked() {
            selection.slot = pin.slot;
        }
        if response.hovered()
            || response.clicked()
            || (response.has_focus() && focus.slot == selection.slot)
        {
            focus = Focus {
                slot: pin.slot,
                hover: h,
                press: d,
            };
        }
    }
    focus
}

pub(super) fn show(
    app: &App,
    u: &Ui,
    layout: &Layout,
    buttons: &Buttons,
    selection: &mut Selection,
) {
    let s = layout.scale;
    let p = u.painter();
    let center = layout.center_at(402.);
    let position = views(app, u, layout, selection);
    let cam = camera(position, s);
    let face = face_for(selection.slot);
    let settled = (position - face as f32).abs() < 0.005;
    let reveal = anim(u, u.id().with("button reveal"), settled);
    let focus = if settled {
        interact(u, s, center, cam, selection, buttons)
    } else {
        Focus {
            slot: selection.slot,
            hover: 0.,
            press: 0.,
        }
    };
    let part = match focus.slot {
        9 | 10 | 52 | 53 => 3,
        n => n,
    };
    glow(p, center, 289. * s, 222. * s, C::from_black_alpha(216));
    glow(p, center, 205. * s, 189. * s, ICE.gamma_multiply(0.085));
    glow(
        p,
        center + vec2(0., 180. * s),
        156. * s,
        14. * s,
        TEAL.gamma_multiply(0.15),
    );
    if let Some(gpu) = &app.hologram {
        gpu.draw(
            p,
            Rect::from_center_size(center, vec2(454., 406.) * s),
            Preview {
                model: Product::BASILISK,
                still: false,
                view: cam,
                phase: 0.,
                indicator: None,
                emphasis: (
                    part,
                    if settled {
                        (0.50 + focus.hover * 0.5) * reveal
                    } else {
                        0.
                    },
                ),
            },
        );
    }
    if !settled {
        return;
    }
    let mut controls = p.clone();
    controls.multiply_opacity(reveal);
    let p = &controls;
    let pins = FACES[face];
    for &item in pins {
        if item.slot == focus.slot {
            continue;
        }
        let pt = center + cam.project(item.point);
        p.circle_filled(pt, 5.5 * s, C::from_black_alpha(175));
        p.circle_stroke(pt, 4.9 * s, Stroke::new(s, MINT.gamma_multiply(0.72)));
        let axis = match item.slot {
            9 => vec2(0., -1.),
            10 => Vec2::Y,
            52 => vec2(-1., 0.),
            53 => Vec2::X,
            _ => Vec2::ZERO,
        };
        if axis == Vec2::ZERO {
            p.circle_filled(pt, 2.1 * s, WHITE);
        } else {
            // Give wheel directions a small chevron, aligned with the rotated wheel.
            let dir = egui::emath::Rot2::from_angle(cam.rotation[0]) * axis;
            let side = dir.rot90() * 2.1 * s;
            let base = pt - dir * 1.1 * s;
            p.add(Shape::line(
                vec![base - side, pt + dir * 1.35 * s, base + side],
                Stroke::new(1.35 * s, WHITE),
            ));
        }
    }
    let Some(item) = pins.iter().find(|p| p.slot == focus.slot) else {
        return;
    };
    let pt = center + cam.project(item.point);
    let left = matches!(item.slot, 1 | 52 | 15 | 5 | 96);
    let dir = if left { -1. } else { 1. };
    let anchor = if face == 1 {
        center + vec2(dir * 165., if item.slot == 15 { 80. } else { -83. }) * s
    } else {
        let dy = match item.slot {
            3 => 62.,
            9 => -31.,
            10 => 62.,
            _ => -29.,
        };
        pos2(
            center.x + dir * 163. * s,
            (pt.y + dy * s).clamp(center.y - 144. * s, center.y + 144. * s),
        )
    } + vec2(dir * focus.hover * 6. * s, 0.);
    let elbow = anchor - vec2(35. * dir * s, 0.);
    let caption = bindings::name(item.slot);
    let action = buttons
        .get(item.slot, selection.shift)
        .map(Action::label)
        .unwrap_or_else(|| "—".into());
    let size = (16. * s).max(12.);
    let align = if left {
        Align2::RIGHT_CENTER
    } else {
        Align2::LEFT_CENTER
    };
    let text = anchor + vec2(12. * dir * s, 0.);
    glow(
        p,
        anchor + vec2(61. * s * dir, 0.),
        127. * s,
        67. * s,
        C::from_black_alpha(196),
    );
    let display = shortened(p, &action, 135. * s, bold(size));
    let name = match item.slot {
        bindings::SCROLL_MODE => "Scroll mode",
        4 => "Rear side",
        5 => "Front side",
        _ => caption,
    };
    p.text(
        text - vec2(0., 10. * s),
        align,
        name,
        FontId::proportional((14. * s).max(11.)),
        MINT,
    );
    p.text(text + vec2(0., 11. * s), align, display, bold(size), WHITE);
    draw_lead(p, [pt, elbow, anchor], s, 1., focus.hover, focus.press);
}

fn draw_lead(p: &Painter, [pin, elbow, end]: [Pos2; 3], s: f32, light: f32, hover: f32, down: f32) {
    // Ease the elbow into the horizontal leg with a short quadratic fillet.
    let a = elbow + (pin - elbow).normalized() * 9. * s;
    let b = elbow + (end - elbow).normalized() * 9. * s;
    let curve = |t: f32| a.lerp(elbow, t).lerp(elbow.lerp(b, t), t);
    let path = vec![pin, a, curve(0.25), curve(0.5), curve(0.75), b, end];
    let ink = mix(MUTED.gamma_multiply(0.82), ACC, light);
    p.add(Shape::line(
        path.clone(),
        Stroke::new(3. * s, C::from_black_alpha(98)),
    ));
    // Travel once along the lead on entry and retrace on exit. With reduced
    // motion the hover state snaps directly to either endpoint.
    if hover > 0. && hover < 1. {
        let mut distance = path.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() * hover;
        for pair in path.windows(2) {
            let len = pair[0].distance(pair[1]);
            if distance <= len {
                let point = pair[0].lerp(pair[1], distance / len);
                let alpha = (4. * hover * (1. - hover)).sqrt();
                glow(p, point, 12. * s, 12. * s, ACC.gamma_multiply(alpha * 0.65));
                p.circle_filled(point, 2.4 * s, MINT.gamma_multiply(alpha));
                break;
            }
            distance -= len;
        }
    }
    p.add(Shape::line(path, Stroke::new((1. + 0.55 * light) * s, ink)));
    p.circle_filled(end, (1.9 + light) * s, ink);
    if light > 0. {
        glow(p, pin, 18. * s, 18. * s, ACC.gamma_multiply(0.78 * light));
        p.circle_stroke(
            pin,
            (7. + 2. * light) * s,
            Stroke::new(s, ACC.gamma_multiply(0.64 * light)),
        );
    }
    let radius = (5. + light - down) * s;
    p.circle_filled(pin, radius + s, C::from_black_alpha(205));
    p.circle_stroke(pin, radius, Stroke::new(1.2 * s, mix(MUTED, ACC, light)));
    p.circle_filled(pin, radius * 0.53, mix(WHITE, ACC, light));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projected_controls_are_complete_and_do_not_overlap() {
        let mut actual = FACES
            .iter()
            .flat_map(|pins| pins.iter().map(|pin| pin.slot))
            .collect::<Vec<_>>();
        actual.sort();
        let mut expected = bindings::SLOTS;
        expected.sort();
        assert_eq!(actual, expected);
        for s in [0.68, 1., 1.3] {
            for (index, &face) in FACES.iter().enumerate() {
                let cam = camera(index as f32, s);
                let bounds = Rect::from_center_size(Pos2::ZERO, vec2(454., 406.) * s);
                for (i, &pin) in face.iter().enumerate() {
                    let rect = target(Pos2::ZERO, cam, pin, s);
                    assert!(bounds.contains_rect(rect));
                    for &other in &face[..i] {
                        assert!(
                            !rect.intersects(target(Pos2::ZERO, cam, other, s)),
                            "{} overlaps {}",
                            pin.slot,
                            other.slot
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn hover_previews_and_click_selects_without_changing_layers() {
        let ctx = Context::default();
        setup(&ctx);
        let buttons = bindings::captured_buttons();
        let center = pos2(350., 350.);
        for s in [0.71, 1.] {
            for (index, &face) in FACES.iter().enumerate() {
                let cam = camera(index as f32, s);
                for shift in [false, true] {
                    let mut selected = Selection {
                        shift,
                        slot: face[0].slot,
                    };
                    for &pin in face {
                        let pos = target(center, cam, pin, s).center();
                        let old = selected.slot;
                        for step in 0..4 {
                            let mut input = RawInput {
                                screen_rect: Some(at(0., 0., 864., 694.)),
                                ..Default::default()
                            };
                            if step > 0 {
                                input.events.push(Event::PointerMoved(pos));
                            }
                            if step > 1 {
                                input.events.push(Event::PointerButton {
                                    pos,
                                    pressed: step == 2,
                                    button: PointerButton::Primary,
                                    modifiers: Modifiers::NONE,
                                });
                            }
                            let _ = ctx.run(input, |ctx| {
                                CentralPanel::default().show(ctx, |u| {
                                    let focus =
                                        interact(u, s, center, cam, &mut selected, &buttons);
                                    if step > 0 {
                                        assert_eq!(focus.slot, pin.slot);
                                    }
                                });
                            });
                            assert_eq!(selected.slot, if step == 3 { pin.slot } else { old });
                            assert_eq!(selected.shift, shift);
                        }
                    }
                }
            }
        }
    }
}
