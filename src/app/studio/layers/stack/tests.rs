use super::*;

struct Studio {
    ctx: Context,
    ed: Editor,
    mouse: Device,
}

impl Studio {
    fn new() -> Self {
        let ctx = Context::default();
        setup(&ctx);
        let mut devices = demo_devices();
        let mut ed = Editor {
            work: example(&devices),
            ..Default::default()
        };
        let mouse = devices.remove(1);
        for effect in [
            Effect::Wave,
            Effect::Tidal,
            Effect::Breathing,
            Effect::Reactive,
            Effect::AudioMeter,
            Effect::Starlight,
            Effect::Ripple,
        ] {
            ed.select(&mouse, vec![0]);
            ed.add_layer(effect);
        }
        ed.undo.clear();
        ed.work.dirty = false;
        let mut studio = Self { ctx, ed, mouse };
        studio.frame(vec![]);
        studio
    }
    fn frame(&mut self, events: Vec<Event>) {
        let rect = at(16., 16., 400., 754.);
        let input = RawInput {
            events,
            screen_rect: Some(rect.expand(16.)),
            ..Default::default()
        };
        let _ = self.ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                if self.ed.focus.is_some() {
                    self.ed
                        .layer_controls(ui, &self.mouse, at(16., 16., 400., 44.), 1.);
                    return;
                }
                self.ed.inspector(
                    ui,
                    rect,
                    std::slice::from_ref(&self.mouse),
                    400. / 368.,
                    false,
                );
            });
        });
    }
    fn pointer(&mut self, x: f32, y: f32, pressed: Option<bool>) {
        let pos = pos2(x + 16., y + 16.);
        let mut events = vec![Event::PointerMoved(pos)];
        if let Some(pressed) = pressed {
            events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        self.frame(events);
    }
    fn click(&mut self, x: f32, y: f32) {
        self.pointer(x, y, Some(true));
        self.pointer(x, y, Some(false));
        self.frame(vec![]);
    }
    fn scene(&self) -> &Scene {
        &self.ed.work.set.devices[&self.mouse.key]
    }
    fn active(&self) -> Option<usize> {
        self.ed.active_index(&self.mouse.key)
    }
}

#[test]
fn focus_adds_to_the_selected_zone_from_the_toolbar_and_the_layer_list() {
    let mut app = Studio::new();
    app.ed.focus_device(&app.mouse);
    app.frame(vec![]);
    for from_list in [false, true] {
        let before = app.scene().clone();
        if from_list {
            app.click(60., 22.);
            assert!(app.ctx.memory(|m| m.any_popup_open()));
            app.click(100., 76.);
        } else {
            app.click(282., 22.);
        }
        assert!(
            app.ctx.memory(|m| m.any_popup_open()),
            "from_list={from_list}"
        );
        app.click(245., 72.);
        assert!(!app.ctx.memory(|m| m.any_popup_open()));
        let i = before.layers.len();
        assert_eq!(app.active(), Some(i));
        assert_eq!(app.scene().layers[i].brush.effect, Effect::Static);
        assert!(mask_matches(&app.scene().layers[i], &[0]));
        assert_eq!(&app.scene().layers[..i], &before.layers);
        assert_eq!(app.scene().leds, before.leds);
    }
}

#[test]
fn add_and_remove_via_the_real_menus_preserves_the_other_seven_layers() {
    let mut app = Studio::new();
    let original = app.scene().clone();
    app.click(310., 126.);
    assert!(app.ctx.memory(|m| m.any_popup_open()));
    app.click(260., 171.);
    assert_eq!(app.active(), Some(7));
    assert_eq!(app.scene().layers[7].brush.effect, Effect::Static);
    assert!(!app.ctx.memory(|m| m.any_popup_open()));
    app.click(347., 185.);
    assert!(app.ctx.memory(|m| m.any_popup_open()));
    app.click(290., 276.);
    assert!(!app.ctx.memory(|m| m.any_popup_open()));
    assert_eq!(app.scene(), &original);
}

#[test]
fn edge_drag_reaches_the_bottom_with_the_handle_scrolled_out_of_view() {
    let mut app = Studio::new();
    app.pointer(40., 185., Some(true));
    app.pointer(40., 345., None);
    for _ in 0..60 {
        app.frame(vec![]);
    }
    app.pointer(40., 345., Some(false));
    assert_eq!(app.scene().layers[0].brush.effect, Effect::Ripple);
    assert_eq!(app.ed.undo.len(), 1);
}

#[test]
fn drag_across_seven_layers_is_one_undoable_insertion() {
    let mut app = Studio::new();
    app.click(195., 126.);
    assert!(app.ed.stack.expanded);
    let original = app.scene().clone();
    app.pointer(40., 622., Some(true));
    app.pointer(40., 480., None);
    assert!(app.ed.stack.dragging.is_some());
    app.pointer(40., 188., None);
    app.pointer(40., 188., Some(false));
    let mut expected = original.clone();
    expected.layers.rotate_left(1);
    assert_eq!(app.scene(), &expected);
    assert_eq!(app.active(), Some(6));
    assert_eq!(app.ed.undo.len(), 1);
    assert!(app.ed.stack.expanded);
    app.ed.undo(false);
    assert_eq!(app.scene(), &original);
    app.ed.undo(true);
    assert_eq!(app.scene(), &expected);
    let saved = app.ed.work.export("Seven");
    let copy: SceneSet = serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
    assert_eq!(copy.devices[&app.mouse.key].layers, expected.layers);
}

#[test]
fn scrolling_keeps_the_active_layer_until_a_row_is_chosen() {
    let mut app = Studio::new();
    app.pointer(153., 230., None);
    app.frame(vec![Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0., -300.),
        modifiers: Modifiers::NONE,
    }]);
    for _ in 0..20 {
        app.frame(vec![]);
    }
    assert_eq!(app.active(), Some(6));
    assert!(!app.ed.work.dirty);
    app.click(152., 335.);
    assert_eq!(app.active(), Some(0));
    assert!(!app.ed.work.dirty);
    app.click(315., 30.);
    assert_eq!(app.active(), None);
    assert_eq!(app.scene().layers.len(), 7);
}

#[test]
fn editing_visibility_and_blending_does_not_replace_the_base() {
    let mut app = Studio::new();
    let base = app.scene().leds.clone();
    app.click(314., 184.);
    assert!(app.scene().layers[6].hidden);
    app.click(314., 184.);
    assert!(!app.scene().layers[6].hidden);
    app.click(170., 646.);
    assert!(app.ed.stack.blending);
    app.click(241., 476.);
    assert_eq!(app.scene().layers[6].blend, Blend::Add);
    app.click(198., 572.);
    assert_eq!(app.scene().layers[6].opacity, 100);
    app.pointer(361., 572., Some(true));
    app.pointer(200., 572., None);
    app.pointer(200., 572., Some(false));
    assert!((47..=52).contains(&app.scene().layers[6].opacity));
    app.click(125., 412.);
    assert!(!app.ed.stack.blending);
    app.click(192., 126.);
    app.click(162., 620.);
    assert!(!app.ed.stack.expanded);
    assert_eq!(app.active(), Some(0));
    assert_eq!(app.scene().leds, base);
}
