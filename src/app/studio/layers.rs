use super::*;
use crate::model::{Blend, EffectLayer};

mod stack;
pub(super) use stack::Stack;

const MODES: [(Blend, &str); 4] = [
    (Blend::Normal, "Normal"),
    (Blend::Screen, "Screen"),
    (Blend::Add, "Add"),
    (Blend::Multiply, "Multiply"),
];

enum Edit {
    Add(Effect),
    Select(Option<usize>),
    Move(usize, usize),
    Toggle(usize),
    Remove(usize),
    Opacity(usize, u8),
    Blend(usize, Blend),
}

pub(super) fn default_blend(effect: Effect) -> Blend {
    match effect {
        Effect::Reactive
        | Effect::Ripple
        | Effect::Radiate
        | Effect::Breathing
        | Effect::Starlight
        | Effect::AudioMeter => Blend::Screen,
        _ => Blend::Normal,
    }
}

pub(super) fn mask_matches(layer: &EffectLayer, selected: &[usize]) -> bool {
    selected.len() == layer.zones.iter().filter(|&&x| x).count()
        && selected.iter().all(|&i| layer.zones.get(i) == Some(&true))
}

impl Editor {
    #[cfg(feature = "visual-fixtures")]
    pub(super) fn layers_snapshot(&mut self, d: &Device, ctx: &Context) {
        self.select(d, indices(d).collect());
        self.layer_edit(d, Edit::Add(Effect::Wave), false);
        let key = art::tiles()
            .iter()
            .find(|t| t.label == "P")
            .map_or(68, |t| t.index);
        self.select(d, vec![key]);
        self.layer_edit(d, Edit::Add(Effect::Static), false);
        self.select(d, indices(d).collect());
        self.layer_edit(d, Edit::Add(Effect::Ripple), false);
        self.layer_edit(d, Edit::Opacity(2, 75), false);
        ctx.data_mut(|data| data.insert_temp(Id::new("preview layers"), true));
    }
    pub(super) fn active_index(&self, key: &str) -> Option<usize> {
        let &i = self.active_layer.get(key)?;
        let layer = self.work.set.devices.get(key)?.layers.get(i)?;
        mask_matches(layer, self.selection.get(key)?).then_some(i)
    }

    fn add_layer(&mut self, effect: Effect) {
        self.checkpoint();
        self.stack = Default::default();
        self.active_layer.clear();
        for (key, selected) in &self.selection {
            let Some(scene) = self.work.set.devices.get_mut(key) else {
                continue;
            };
            let mut zones = vec![false; scene.leds.len()];
            for &i in selected {
                if let Some(z) = zones.get_mut(i) {
                    *z = true;
                }
            }
            if !zones.contains(&true) {
                continue;
            }
            let layers = &mut Arc::make_mut(scene).layers;
            self.active_layer.insert(key.clone(), layers.len());
            layers.push(EffectLayer {
                brush: Brush {
                    effect,
                    speed: effect.default_speed(),
                    ..Default::default()
                },
                zones,
                blend: default_blend(effect),
                opacity: 100,
                hidden: false,
            });
            self.work.included.insert(key.clone());
            self.work.dirty = true;
        }
    }

    fn activate(&mut self, d: &Device, index: Option<usize>) {
        self.active_layer.clear();
        if let Some(i) = index {
            self.active_layer.insert(d.key.clone(), i);
            let layer = &self.work.set.devices[&d.key].layers[i];
            let leds = indices(d)
                .filter(|&n| layer.zones.get(n) == Some(&true))
                .collect();
            self.selection = Selection::from([(d.key.clone(), leds)]);
        }
    }

    fn layer_edit(&mut self, d: &Device, edit: Edit, held: bool) {
        if let Edit::Select(i) = edit {
            self.stack = Default::default();
            self.activate(d, i);
            return;
        }
        if let Edit::Add(effect) = edit {
            self.add_layer(effect);
            return;
        }
        let mut active = self.active_index(&d.key);
        if !self.pointer_edit {
            self.checkpoint()
        }
        self.pointer_edit = held;
        let layers = &mut Arc::make_mut(self.work.set.devices.get_mut(&d.key).unwrap()).layers;
        match edit {
            Edit::Move(from, to) => {
                // Inserting preserves the relative order of every intervening layer.
                let layer = layers.remove(from);
                layers.insert(to, layer);
                active = Some(to);
                self.stack.reveal = true;
                self.stack.blending = false;
            }
            Edit::Toggle(i) => layers[i].hidden = !layers[i].hidden,
            Edit::Remove(i) => {
                layers.remove(i);
                self.stack.blending = false;
                if layers.is_empty() {
                    self.stack = Default::default();
                }
                active = active.and_then(|prev| (i != prev).then(|| prev - usize::from(i < prev)));
            }
            Edit::Blend(i, mode) => layers[i].blend = mode,
            Edit::Opacity(i, value) => layers[i].opacity = value,
            Edit::Select(_) | Edit::Add(_) => unreachable!(),
        }
        self.work.dirty = true;
        self.work.included.insert(d.key.clone());
        self.activate(d, active);
    }

    pub(super) fn layer_controls(&mut self, u: &Ui, d: &Device, r: Rect, s: f32) {
        let Some(scene) = self.work.set.devices.get(&d.key) else {
            return;
        };
        let active = self.active_index(&d.key);
        let caption = format!("Layers · {}", scene.layers.len());
        let width = (262. * s).min(r.width() - (150. * s).max(100.));
        let font = (17. * s).max(12.);
        let add_rect = at(r.right() - width, r.top(), width, r.height());
        let selected = self.selection.get(&d.key).filter(|leds| !leds.is_empty());
        let mut add = selected.map(|leds| {
            let mut zone = zone_name(d, leds);
            if (!d.blackwidow() || leds.len() > 1) && !zone.starts_with("LED ") {
                zone.make_ascii_lowercase();
            }
            let label = format!("+ Add layer to {zone}");
            let fits = u
                .painter()
                .layout_no_wrap(label.clone(), bold(font), ACC)
                .size()
                .x
                <= width - 20. * s;
            stack::button(
                u,
                add_rect,
                if fits { &label } else { "+ Add layer" },
                ACC,
                font,
                true,
            )
        });
        if add.is_none() {
            action(u, add_rect, "+ Add layer", false, false);
        }
        let mut change = None;
        let mut from_list = false;
        {
            let mut stack = choice(
                u,
                Rect::from_min_max(r.min, r.max - vec2(width + 9. * s, 0.)),
                "studio layers",
                &caption,
                font,
                ICE,
            );
            // Align the wide menu to the trailing edge of Layers, keeping
            // the centered preview visible while editing the stack.
            let left = (stack.rect.right() - 342.).max(u.ctx().screen_rect().left() + 12.);
            stack.rect = stack.rect.translate(vec2(left - stack.rect.left(), 5.));
            #[cfg(feature = "visual-fixtures")]
            if self.demo
                && u.ctx()
                    .data_mut(|data| data.remove_temp::<bool>(Id::new("preview layers")))
                    .is_some()
            {
                u.memory_mut(|m| m.open_popup(stack.id.with("menu")));
            }
            menu(u, &stack, |u| {
                u.set_width(326.);
                let scene = &self.work.set.devices[&d.key];
                let (_, new) = u.allocate_space(vec2(u.available_width(), 36.));
                from_list = action(u, new, "+ Add layer", false, selected.is_some());
                u.add_space(4.);
                let room = u.ctx().screen_rect().bottom() - stack.rect.bottom();
                let height = menu_height(
                    u,
                    (room - if active.is_some() { 175. } else { 79. }).clamp(70., 365.),
                    48.,
                );
                ScrollArea::vertical()
                    .id_salt(("layers", &d.key))
                    .max_height(height)
                    .show(u, |u| {
                        for i in (0..scene.layers.len()).rev() {
                            let l = &scene.layers[i];
                            let zones: Vec<_> = indices(d)
                                .filter(|&j| l.zones.get(j) == Some(&true))
                                .collect();
                            u.push_id(("layer", i), |u| {
                                let (_, row) = u.allocate_space(vec2(u.available_width(), 48.));
                                let y = row.center().y;
                                let button = |x: f32| at(row.right() - x, y - 16., 28., 32.);
                                let (resp, h, _) = hit(
                                    u,
                                    at(
                                        row.left() + 32.,
                                        row.top(),
                                        row.width() - 124.,
                                        row.height(),
                                    ),
                                    "edit layer",
                                    effect_name(l.brush.effect),
                                );
                                let p = u.painter();
                                let on = active == Some(i);
                                p.rect_filled(
                                    row,
                                    9.,
                                    WHITE.gamma_multiply(if on { 0.125 } else { h * 0.07 }),
                                );
                                if icon(
                                    u,
                                    at(row.left() + 1., y - 16., 30., 32.),
                                    if l.hidden { "Show layer" } else { "Hide layer" },
                                    if l.hidden { 0xed1a } else { 0xe7b3 },
                                ) {
                                    change = Some(Edit::Toggle(i));
                                }
                                let x = row.left() + 37.;
                                let col = if l.hidden {
                                    MUTED
                                } else if on {
                                    ACC
                                } else {
                                    WHITE
                                };
                                title(
                                    p,
                                    x,
                                    y - 9.,
                                    &format!("{}   {}", i + 1, effect_name(l.brush.effect)),
                                    14.,
                                    col,
                                );
                                let note = format!("{}  ·  {}%", zone_name(d, &zones), l.opacity);
                                label(
                                    p,
                                    x,
                                    y + 10.,
                                    &shortened(
                                        p,
                                        &note,
                                        row.width() - 137.,
                                        FontId::proportional(12.),
                                    ),
                                    12.,
                                    MUTED,
                                );
                                if resp.clicked() {
                                    change = Some(Edit::Select(Some(i)));
                                }
                                if i + 1 < scene.layers.len()
                                    && icon(u, button(90.), "Move up", 0xe70e)
                                {
                                    change = Some(Edit::Move(i, i + 1));
                                }
                                if i > 0 && icon(u, button(60.), "Move down", 0xe70d) {
                                    change = Some(Edit::Move(i, i - 1));
                                }
                                if icon(u, button(30.), "Remove layer", 0xe74d) {
                                    change = Some(Edit::Remove(i));
                                }
                            });
                        }
                        let (_, row) = u.allocate_space(vec2(u.available_width(), 48.));
                        let (resp, h, _) = hit(u, row, "base", "Edit base effects");
                        u.painter().rect_filled(
                            row,
                            9.,
                            WHITE.gamma_multiply(if active.is_none() { 0.12 } else { 0.07 * h }),
                        );
                        title(
                            u.painter(),
                            row.left() + 12.,
                            row.center().y,
                            "Base effects",
                            14.,
                            if active.is_none() { ACC } else { WHITE },
                        );
                        if resp.clicked() {
                            change = Some(Edit::Select(None));
                        }
                    });
                if let Some(i) = active {
                    let layer = &scene.layers[i];
                    u.add_space(5.);
                    let (_, modes) = u.allocate_space(vec2(u.available_width(), 34.));
                    for (j, (mode, text)) in MODES.into_iter().enumerate() {
                        let w = modes.width() / 4.;
                        let cell = at(modes.left() + j as f32 * w, modes.top(), w, 34.).shrink(1.);
                        let (resp, h, _) = hit(u, cell, ("blend", j), text);
                        let chosen = layer.blend == mode;
                        u.painter().rect_filled(
                            cell,
                            9.,
                            WHITE.gamma_multiply(if chosen { 0.15 } else { 0.025 + 0.06 * h }),
                        );
                        center_text(
                            u.painter(),
                            cell.center(),
                            text,
                            13.,
                            if chosen { ACC } else { WHITE },
                        );
                        if resp.clicked() {
                            change = Some(Edit::Blend(i, mode));
                        }
                    }
                    let (_, row) = u.allocate_space(vec2(u.available_width(), 57.));
                    let mut value = u16::from(layer.opacity);
                    title(
                        u.painter(),
                        row.left() + 8.,
                        row.top() + 13.,
                        "Opacity",
                        14.,
                        WHITE,
                    );
                    right(
                        u.painter(),
                        row.right() - 8.,
                        row.top() + 13.,
                        &format!("{value}%"),
                        14.,
                        ACC,
                    );
                    let track = at(row.left() + 2., row.top() + 25., row.width() - 4., 30.);
                    if scaled_slider(u, track, "Layer opacity", &mut value, 0..=100, 1, None) {
                        change = Some(Edit::Opacity(i, value as u8));
                    }
                }
            });
        }
        if let Some(add) = &mut add {
            add.rect = add.rect.translate(vec2(0., 5.));
            #[cfg(feature = "visual-fixtures")]
            if self.demo && std::env::args().any(|a| a == "--layer-new") {
                u.memory_mut(|m| m.open_popup(add.id.with("menu")));
            }
            if let Some(effect) = effect_menu(u, add, None, None) {
                change = Some(Edit::Add(effect));
            }
            if from_list {
                // Let the Layers popup consume the click before showing the picker.
                u.memory_mut(|m| m.open_popup(add.id.with("menu")));
                u.ctx().request_repaint();
            }
        }
        if let Some(edit) = change {
            let held = matches!(edit, Edit::Opacity(..)) && u.input(|i| i.pointer.primary_down());
            if matches!(edit, Edit::Add(_) | Edit::Select(_)) {
                u.memory_mut(|m| m.close_popup());
            }
            self.layer_edit(d, edit, held);
            u.ctx().request_repaint();
        }
    }
}

// Open on whole rows and keep a narrow scroll indicator visible when more follow.
fn menu_height(u: &mut Ui, room: f32, row: f32) -> f32 {
    let scroll = &mut u.spacing_mut().scroll;
    scroll.bar_width = 4.;
    scroll.floating_width = 4.;
    scroll.floating_allocated_width = 8.;
    scroll.dormant_handle_opacity = 0.46;
    let gap = u.spacing().item_spacing.y;
    let pitch = row + gap;
    ((room + gap) / pitch).floor().max(1.) * pitch - gap
}

pub(super) fn effect_menu(
    u: &Ui,
    button: &Response,
    current: Option<Effect>,
    basic: Option<&Device>,
) -> Option<Effect> {
    let mut picked = None;
    menu(u, button, |u| {
        u.set_width((button.rect.width() - 16.).max(207.));
        let above = button.rect.center().y > u.ctx().screen_rect().center().y;
        let room = if above {
            button.rect.top()
        } else {
            u.ctx().screen_rect().bottom() - button.rect.bottom()
        };
        let height = menu_height(u, (room - 36.).clamp(90., 376.), 30.);
        ScrollArea::vertical()
            .id_salt(button.id)
            .max_height(height)
            .show(u, |u| {
                for e in [
                    Effect::Static,
                    Effect::Wave,
                    Effect::Spectrum,
                    Effect::Breathing,
                ]
                .into_iter()
                .chain(Effect::EXTRA)
                .chain([Effect::Off])
                {
                    if basic.is_some_and(|d| !d.effects.contains(&e)) {
                        continue;
                    }
                    let (_, row) = u.allocate_space(vec2(u.available_width(), 30.));
                    let (resp, h, press) = hit(u, row, effect_name(e), effect_name(e));
                    let active = current == Some(e);
                    u.painter().rect_filled(
                        row.shrink(press),
                        7.,
                        WHITE.gamma_multiply(if active { 0.11 } else { 0.10 * h }),
                    );
                    effect_glyph(u.painter(), row.left_center() + vec2(17., 0.), e, 15., ICE);
                    title(
                        u.painter(),
                        row.left() + 36.,
                        row.center().y,
                        effect_name(e),
                        14.,
                        if active { ACC } else { WHITE },
                    );
                    if resp.clicked() {
                        picked = Some(e);
                        u.memory_mut(|m| m.close_popup());
                    }
                }
            });
    });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_solid_key_and_transparent_ripple_preserve_the_underlying_wave() {
        let devs = demo_devices();
        let d = &devs[0];
        let mut ed = Editor {
            work: example(&devs),
            ..Default::default()
        };
        let all = indices(d).collect::<Vec<_>>();
        let p = art::tiles().iter().find(|t| t.label == "P").unwrap().index;
        ed.select(d, all.clone());
        ed.layer_edit(d, Edit::Add(Effect::Wave), false);
        let image = |ed: &Editor, t| ed.work.set.devices[&d.key].preview(d, t);
        let wave = image(&ed, 0.75);
        ed.select(d, vec![p]);
        ed.layer_edit(d, Edit::Add(Effect::Static), false);
        let color = [156, 43, 8];
        ed.paint(
            Brush {
                color,
                ..Default::default()
            },
            false,
        );
        let mut expected = wave;
        expected[p] = color;
        assert_eq!(image(&ed, 0.75), expected);
        ed.select(d, all);
        ed.layer_edit(d, Edit::Add(Effect::Ripple), false);
        let scene = &ed.work.set.devices[&d.key];
        assert!(scene.valid(d));
        assert_eq!(scene.layers[2].blend, Blend::Screen);
        assert!(matches!(command(d, scene), Some(Change::Studio(_))));
        assert!((0..35).any(|k| image(&ed, k as f64 * 0.05)[p] != color));
        assert!((0..35).any(|k| image(&ed, k as f64 * 0.05)[p] == color));
        ed.layer_edit(d, Edit::Toggle(2), false);
        assert_eq!(image(&ed, 0.75), expected);
        ed.layer_edit(d, Edit::Move(0, 1), false);
        assert_ne!(image(&ed, 0.75)[p], color);
        ed.undo(false);
        assert_eq!(image(&ed, 0.75), expected);
        ed.layer_edit(d, Edit::Select(Some(1)), false);
        assert_eq!(ed.selection[&d.key], vec![p]);
        ed.layer_edit(d, Edit::Opacity(1, 55), true);
        ed.layer_edit(d, Edit::Opacity(1, 35), true);
        ed.pointer_edit = false;
        ed.undo(false);
        assert_eq!(image(&ed, 0.75), expected);
        ed.undo(true);
        let saved = ed.work.export("Layer test");
        let restored: SceneSet =
            serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert!(saved == restored);
        assert_eq!(restored.devices[&d.key].layers[1].opacity, 35);
        ed.layer_edit(d, Edit::Remove(1), false);
        assert_eq!(ed.work.set.devices[&d.key].layers.len(), 2);
    }

    #[test]
    fn adding_to_two_devices_preserves_both_base_effects_and_undo() {
        let devices = demo_devices();
        let mut ed = Editor {
            work: example(&devices),
            ..Default::default()
        };
        ed.work.included.clear();
        let old = ed.work.clone();
        for (d, led) in [(&devices[0], 68), (&devices[1], 0)] {
            ed.selection.insert(d.key.clone(), vec![led]);
        }
        ed.add_layer(Effect::Reactive);
        let brush = Brush {
            effect: Effect::Reactive,
            color: [30, 80, 220],
            ..Default::default()
        };
        ed.paint(brush, false);
        assert_eq!(ed.brush(), Some((brush, false)));
        let exported = ed.work.export("Together");
        assert_eq!(exported.devices.len(), 2);
        for (key, scene) in &exported.devices {
            assert_eq!(scene.leds, old.set.devices[key].leds);
            assert_eq!(scene.layers[0].brush, brush);
            assert!(mask_matches(&scene.layers[0], &ed.selection[key]));
        }
        ed.undo(false);
        ed.undo(false);
        assert!(ed.work.set == old.set);
        assert!(ed.work.included.is_empty());
    }

    #[test]
    fn all_seven_devices_accept_layers_and_reject_incorrect_masks() {
        let devs = demo_devices();
        let mut ed = Editor {
            work: example(&devs),
            ..Default::default()
        };
        for d in &devs {
            ed.select(d, indices(d).collect());
            ed.layer_edit(d, Edit::Add(Effect::Breathing), false);
            let s = &ed.work.set.devices[&d.key];
            assert!(matches!(command(d, s), Some(Change::Studio(_))));
            let mut invalid = s.clone();
            Arc::make_mut(&mut invalid).layers[0].zones.pop();
            assert!(command(d, &invalid).is_none());
        }
    }
}
