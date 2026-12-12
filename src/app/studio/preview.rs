use super::*;

/// Local canvas time only. Stopping freezes the frame, not the device lights.
#[derive(Clone, Copy, Default)]
pub(super) enum Playback {
    #[default]
    Auto,
    Playing(f64),
    Stopped(f64),
}

impl Playback {
    fn running(self, reduced: bool) -> bool {
        match self {
            Self::Auto => !reduced,
            Self::Playing(_) => true,
            Self::Stopped(_) => false,
        }
    }

    fn time(self, now: f64, reduced: bool) -> f64 {
        match self {
            Self::Auto if reduced => 0.37,
            Self::Auto => now,
            Self::Playing(start) => now - start,
            Self::Stopped(frame) => frame,
        }
    }

    pub(super) fn button(&mut self, u: &Ui, r: Rect, reduced: bool) {
        let running = self.running(reduced);
        let action = if running { Tool::Stop } else { Tool::Play };
        if tool_button(u, r, action, true) {
            let now = u.input(|i| i.time);
            let frame = self.time(now, reduced);
            *self = if running {
                Self::Stopped(frame)
            } else {
                Self::Playing(now - frame)
            };
            u.ctx().request_repaint();
        }
    }
}

fn animated(scene: &Scene) -> bool {
    (0..scene.leds.len()).any(|i| {
        scene.stack(i).any(|(brush, _, _)| {
            brush.intensity > 0 && !matches!(brush.effect, Effect::Static | Effect::Off)
        })
    })
}

impl Editor {
    pub(super) fn preview_time(&self, u: &Ui, devs: &[Device], now: f64, reduced: bool) -> f64 {
        if self.playback.running(reduced)
            && !self.assignments_open
            && !u.input(|i| i.viewport().minimized.unwrap_or(false))
            && devs.iter().any(|d| {
                self.focus.as_ref().is_none_or(|key| key == &d.key)
                    && self
                        .work
                        .set
                        .devices
                        .get(&d.key)
                        .is_some_and(|scene| animated(scene))
            })
        {
            // The Aurora renderer can already supply faster frames. A visible
            // moving scene also needs a clock when that background is off.
            u.ctx().request_repaint_after(Duration::from_millis(48));
        }
        self.playback.time(now, reduced)
    }
}

#[derive(Clone, Copy)]
enum Tool {
    Save,
    Play,
    Stop,
}

pub(super) fn save_button(u: &Ui, r: Rect, enabled: bool) -> bool {
    tool_button(u, r, Tool::Save, enabled)
}

fn tool_button(u: &Ui, r: Rect, tool: Tool, enabled: bool) -> bool {
    let (key, text) = match tool {
        Tool::Save => ("studio save", "Save"),
        Tool::Play => ("studio playback", "Preview"),
        Tool::Stop => ("studio playback", "Stop preview"),
    };
    let (clicked, h, press) = if enabled {
        let (res, h, press) = hit(u, r, key, text);
        let clicked = res.clicked();
        match tool {
            Tool::Play => {
                res.on_hover_text("Simulate lighting, input and audio on the canvas.");
            }
            Tool::Stop => {
                res.on_hover_text("Freeze the preview without changing device lighting.");
            }
            Tool::Save => {}
        }
        (clicked, h, press)
    } else {
        (false, 0., 0.)
    };
    let p = u.painter();
    let face = r.shrink(press * 1.7);
    let active = anim(u, u.id().with((key, "playing")), matches!(tool, Tool::Stop));
    glass(p, face, 12., 0.55 * active, h, c(0x1b252d));
    let size = if matches!(tool, Tool::Save) {
        14.
    } else {
        (r.height() * 0.42).clamp(11.5, 14.)
    };
    let color = if enabled {
        mix(WHITE, MINT, active * 0.65)
    } else {
        c(0x758691)
    };
    let caption = p.layout_no_wrap(text.into(), bold(size), color);
    let gap = size * 0.55;
    let mid = face.center();
    let icon = mid - vec2((caption.size().x + gap) * 0.5, 0.);
    let ink = if enabled {
        mix(
            if matches!(tool, Tool::Save) { ICE } else { ACC },
            WHITE,
            h * 0.6,
        )
    } else {
        color
    };
    let radius = size * (0.38 + h * 0.04);
    match tool {
        Tool::Stop => {
            p.rect_filled(
                Rect::from_center_size(icon, Vec2::splat(radius * 2.)),
                2.,
                ink,
            );
        }
        Tool::Play => {
            p.add(Shape::convex_polygon(
                vec![
                    icon + vec2(-0.74, -1.1) * radius,
                    icon + vec2(1.15, 0.) * radius,
                    icon + vec2(-0.74, 1.1) * radius,
                ],
                ink,
                Stroke::NONE,
            ));
        }
        Tool::Save => glyph(p, icon, 0xe74e, size + h, ink),
    }
    let origin = mid + vec2((size + gap) * 0.5, 0.) - caption.size() * 0.5;
    p.galley(origin, caption, color);
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_and_resume_keep_the_same_frame_without_changing_the_scene() {
        let ctx = Context::default();
        setup(&ctx);
        let devs = demo_devices();
        let mut ed = Editor {
            work: example(&devs),
            ..Default::default()
        };
        ed.focus_device(&devs[0]);
        let before = ed.work.set.clone();
        let rect = at(12., 12., 164., 44.);
        let frame = |ed: &mut Editor, time: f64, click: bool| {
            let mut input = RawInput {
                time: Some(time),
                ..Default::default()
            };
            if click {
                let pos = rect.center();
                input.events.push(Event::PointerMoved(pos));
                for pressed in [true, false] {
                    input.events.push(Event::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Modifiers::NONE,
                    });
                }
            }
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |u| ed.playback.button(u, rect, false));
            });
            ed.playback.time(time, false)
        };
        assert!(ed.playback.running(false));
        assert!(!ed.playback.running(true));
        assert_eq!(frame(&mut ed, 1., false), 1.);
        assert_eq!(frame(&mut ed, 3., true), 3.);
        assert!(!ed.playback.running(false));
        ed.focus = None;
        assert_eq!(frame(&mut ed, 15., false), 3.);
        assert_eq!(frame(&mut ed, 16., true), 3.);
        assert_eq!(frame(&mut ed, 18., false), 5.);
        assert!(ed.work.set == before);
        assert!(!ed.work.dirty);
        assert!(ed.undo.is_empty());
    }

    #[test]
    fn only_visible_animated_layers_need_preview_frames() {
        let mut scene = Scene {
            leds: vec![Brush::default()],
            ..Default::default()
        };
        assert!(!animated(&scene));
        scene.leds[0].effect = Effect::Wave;
        assert!(animated(&scene));
        scene.layers.push(crate::model::EffectLayer {
            brush: Brush::default(),
            zones: vec![true],
            blend: crate::model::Blend::Normal,
            opacity: 100,
            hidden: false,
        });
        assert!(!animated(&scene));
        scene.layers[0].hidden = true;
        assert!(animated(&scene));
        scene.leds[0].intensity = 0;
        assert!(!animated(&scene));
    }
}
