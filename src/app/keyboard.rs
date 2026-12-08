use super::*;
use crate::keyboard::{
    Assignment, Config, GamingMode, MAX_PAIRS, MouseAction, NUM_ENTER, snap_supported,
    source_supported, supported_key,
};

const DEFAULT_KEY: u16 = u16::MAX;
use crate::keyboard::{KEY_COLUMNS, KEY_ROWS};
#[path = "keyboard_bindings.rs"]
mod bindings;
use bindings::{Category, binding_summary};

#[derive(Clone, Copy, Default)]
enum Layer {
    #[default]
    Standard,
    Hypershift,
}

impl Layer {
    fn assignments(self, config: &Config) -> &BTreeMap<u16, Assignment> {
        match self {
            Self::Standard => &config.standard,
            Self::Hypershift => &config.hypershift,
        }
    }

    fn assign(self, config: &mut Config, source: u16, output: Assignment) {
        let keys = match self {
            Self::Standard => &mut config.standard,
            Self::Hypershift => &mut config.hypershift,
        };
        if output == Assignment::Key(DEFAULT_KEY)
            || matches!(self, Self::Standard) && output == Assignment::Key(source)
        {
            keys.remove(&source);
        } else {
            keys.insert(source, output);
            config.remaps_enabled = true;
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Hypershift => "Hypershift",
        }
    }
}

#[derive(Clone, Copy)]
struct Editor {
    layer: Layer,
    selected: u16,
    choosing: Option<Category>,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            layer: Layer::Standard,
            selected: u16::from(b'A'),
            choosing: None,
        }
    }
}

fn assignment_width(layout: &Layout, width: f32) -> f32 {
    width - 52. * layout.scale
}

#[test]
fn assignment_card_leaves_room_beside_the_rail() {
    for w in [864., 1220., 1500.] {
        for h in [532., 694., 965.] {
            let layout = Layout::new(at(0., 0., w, h), 7);
            let s = layout.scale;
            let width = (layout.inspector.left() - layout.rail.right() - 42. * s).min(674. * s);
            let half = assignment_width(&layout, width) * 0.5;
            assert!(layout.center - half - layout.rail.right() >= 20.);
            assert!(layout.inspector.left() - layout.center - half >= 20.);
        }
    }
}

impl App {
    pub(super) fn keyboard_stage(&mut self, u: &mut Ui, layout: &Layout, draft: &mut Draft) {
        let mut cfg = draft.value().keyboard;
        let previous = cfg.clone();
        let id = u.id().with("key assignment editor");
        let mut edit = u.data(|data| data.get_temp::<Editor>(id).unwrap_or_default());
        let s = layout.scale;
        let p = u.painter().clone();
        let width = (layout.inspector.left() - layout.rail.right() - 42. * s).min(674. * s);
        let tabs =
            Rect::from_center_size(layout.center_at(181.), vec2(236. * s, (39. * s).max(30.)));
        let options = [Layer::Standard.name(), Layer::Hypershift.name()];
        let current = usize::from(matches!(edit.layer, Layer::Hypershift));
        if let Some(index) = self.keyboard_segments(u, tabs, "assignment layer", &options, current)
        {
            edit.layer = [Layer::Standard, Layer::Hypershift][index];
            edit.choosing = None;
        }

        let board = Rect::from_center_size(layout.center_at(317.), vec2(width, 228. * s));
        let colors = &mut [[0; 3]; KEY_COLUMNS * KEY_ROWS.len()];
        let assignments = edit.layer.assignments(&cfg);
        for (index, &key) in KEY_ROWS.iter().flatten().enumerate() {
            if key != 0 {
                colors[index] = if key == edit.selected {
                    [100, 210, 245]
                } else if key == cfg.layer_key && !cfg.hypershift.is_empty() {
                    [255, 182, 111]
                } else if assignments.contains_key(&key) {
                    [70, 218, 156]
                } else {
                    [0; 3]
                };
            }
        }
        let sense = if self.overlay.is_none() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = u.interact(board, id.with("layout"), sense);
        let pointer = (self.overlay.is_none() && (response.hovered() || response.clicked()))
            .then(|| {
                response
                    .interact_pointer_pos()
                    .or_else(|| u.ctx().pointer_hover_pos())
            })
            .flatten();
        let (hovered, _) = art::paint_keys(&p, board, colors, pointer, &[], [0; 3]);
        if let Some((index, name)) = hovered {
            let key = key_for_led(index);
            if source_supported(key) {
                u.ctx().set_cursor_icon(CursorIcon::PointingHand);
                if response.clicked() {
                    edit.selected = key;
                    edit.choosing = None;
                }
                let name = key_name(key);
                let tooltip = assignments.get(&key).map_or_else(
                    || name.clone(),
                    |value| format!("{name} → {}", binding_summary(value)),
                );
                response.on_hover_text(tooltip);
            } else {
                response.on_hover_text(format!("{name} · Unavailable for software assignment"));
            }
        }

        // Inset only the editor. Keep the keyboard and key hit targets at full size.
        let card_width = assignment_width(layout, width);
        let controls = at(
            layout.center - card_width * 0.5,
            layout.center_at(441.).y,
            card_width,
            (157. * layout.height).max(140.),
        );
        self.pane(&p, controls, 16. * s);
        let inner = controls.shrink2(vec2(16. * s, 10. * s));
        let mut editor = u.new_child(
            UiBuilder::new()
                .id_salt("assignment fields")
                .max_rect(inner)
                .layout(egui::Layout::top_down(Align::Min)),
        );
        editor.style_mut().spacing.interact_size.y = (28. * s).max(23.);
        editor.spacing_mut().item_spacing = vec2(8., (5. * s).max(4.));
        let key_size = (14. * s).max(12.);
        let shifted = matches!(edit.layer, Layer::Hypershift);
        editor.horizontal(|u| {
            u.heading(RichText::new("Key assignment").font(bold((17. * s).max(14.))));
            if shifted {
                u.with_layout(egui::Layout::right_to_left(Align::Center), |u| {
                    if let Some(key) = key_picker(
                        u,
                        "layer trigger",
                        "Hold to use Hypershift",
                        (inner.width() * 0.31).min(150.),
                        cfg.layer_key,
                        &[],
                        |key| {
                            physical_key(key)
                                && !cfg.standard.contains_key(&key)
                                && !cfg.hypershift.contains_key(&key)
                        },
                    ) {
                        cfg.layer_key = key;
                    }
                    field_label(u, "Hold for Hypershift", key_size);
                });
            }
        });

        let width = inner.width() - 16.;
        let mut hint = None;
        editor.horizontal_top(|u| {
            u.vertical(|u| {
                field_label(u, "Key", key_size);
                if let Some(key) = key_picker(
                    u,
                    "source",
                    "Key",
                    width * 0.23,
                    edit.selected,
                    &[],
                    physical_key,
                ) {
                    edit.selected = key;
                    edit.choosing = None;
                }
            });
            let current = edit.layer.assignments(&cfg).get(&edit.selected).cloned();
            let saved = Category::of(current.as_ref());
            let mut category = edit.choosing.unwrap_or(saved);
            if edit.selected == cfg.layer_key && (shifted || !cfg.hypershift.is_empty()) {
                hint = Some("This key activates Hypershift.");
            } else if shifted && cfg.standard.contains_key(&cfg.layer_key) {
                hint = Some("Choose a trigger without a Standard assignment.");
            }
            if hint.is_some() {
                u.disable();
            }
            let mut new = None;
            u.vertical(|u| {
                field_label(u, "Assignment", key_size);
                u.set_width(width * 0.38);
                let picker = ComboBox::from_id_salt("action category")
                    .width(width * 0.38)
                    .truncate()
                    .selected_text(RichText::new(category.label(shifted)).color(ICE))
                    .show_ui(u, |u| {
                        for option in Category::ALL {
                            if u.selectable_value(&mut category, option, option.label(shifted))
                                .clicked()
                            {
                                edit.choosing = (option != saved).then_some(option);
                                match option {
                                    Category::Default => new = Some(Assignment::Key(DEFAULT_KEY)),
                                    Category::Disabled => new = Some(Assignment::Key(0)),
                                    _ => (),
                                }
                            }
                        }
                    })
                    .response;
                let label = category.label(shifted);
                picker.widget_info(|| {
                    WidgetInfo::labeled(
                        WidgetType::ComboBox,
                        u.is_enabled(),
                        format!("Assignment · {label}"),
                    )
                });
                picker.on_hover_text(label);
            });
            let current = current.as_ref().filter(|_| category == saved);
            if let Some(label) = category.target_label() {
                u.vertical(|u| {
                    let width = width * 0.39;
                    u.set_width(width);
                    field_label(u, label, key_size);
                    new = self.binding_picker(u, width, category, current, draft);
                });
                if hint.is_none() && new.is_none() {
                    hint = match category {
                        Category::Macro if self.prefs.macros.is_empty() => {
                            Some("Save a macro on the Macros page first.")
                        }
                        Category::Profile if self.prefs.profiles.is_empty() => {
                            Some("Save a profile on the Profiles page first.")
                        }
                        _ if current.is_none() => {
                            Some("Choose a target to change this assignment.")
                        }
                        _ => None,
                    };
                }
            }
            if let Some(binding) = new {
                edit.layer.assign(&mut cfg, edit.selected, binding);
                edit.choosing = None;
            }
        });
        if let Some(hint) = hint {
            editor.label(RichText::new(hint).size(key_size).color(ORANGE));
        } else {
            let current = edit.layer.assignments(&cfg).get(&edit.selected);
            let note = match current {
                Some(Assignment::Profile(_)) => {
                    "Release to apply saved settings to connected devices."
                }
                Some(Assignment::Macro(_)) => {
                    "Release to play once. Global shortcuts can stay off."
                }
                Some(Assignment::Mouse(_)) => "Hold for a button press. Scroll moves one notch.",
                Some(Assignment::Effect(Effect::Ambient, _)) => {
                    "Release to sample your primary display for keyboard lighting."
                }
                Some(Assignment::Effect(Effect::Ripple, _)) => {
                    "Release to use Windows input for the keyboard’s Ripple effect."
                }
                Some(Assignment::Effect(_, _)) => "Release to change BlackWidow lighting.",
                _ => "Select a key on the keyboard or from the list.",
            };
            field_label(&mut editor, note, key_size);
        }

        u.data_mut(|data| data.insert_temp(id, edit));
        if cfg != previous {
            draft.edit(Change::Keyboard(cfg));
        }
    }

    pub(super) fn keyboard_controls(&mut self, u: &mut Ui, layout: &Layout, draft: &mut Draft) {
        let mut cfg = draft.value().keyboard;
        let previous = cfg.clone();
        let row = layout.row(91.);
        let body = Rect::from_min_max(
            row.min,
            pos2(row.right(), layout.inspector.bottom() - 14. * layout.scale),
        );
        let mut form = u.new_child(
            UiBuilder::new()
                .id_salt("keyboard controls")
                .max_rect(body)
                .layout(egui::Layout::top_down(Align::Min)),
        );
        form.set_clip_rect(body.intersect(form.clip_rect()));
        let s = layout.scale;
        let font = (13. * s).max(11.);
        form.spacing_mut().item_spacing.y = 3. * s;
        form.style_mut().spacing.interact_size.y = (27. * s).max(24.);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(body.height())
            .show(&mut form, |u| {
                switch_row(u, "Enable software controls", &mut cfg.enabled, s);
                field_label(
                    u,
                    "Applies to all keyboards while the Elite is connected. Starts off each time Emerald opens.",
                    font,
                );
                let active = self.keyboard_runtime.active();
                let status = self.keyboard_runtime.status();
                if !cfg.snap_enabled
                    && !cfg.enabled
                    && !active
                    && (cfg.remaps_enabled || cfg.gaming != GamingMode::Off)
                {
                    u.label(
                        RichText::new("Turn on software controls to use these rules.")
                            .size(font)
                            .color(ORANGE),
                    );
                } else if active || !cfg.snap_enabled && cfg.enabled {
                    u.label(
                        RichText::new(status)
                            .size(font)
                            .color(if active { ACC } else { MUTED }),
                    );
                }
                field_label(u, "Ctrl + Shift + Esc stops software controls.", font);
                switch_row(u, "Use key assignments", &mut cfg.remaps_enabled, s);

                u.spacing_mut().item_spacing.y = (8. * s).max(6.);
                section(u, "Snap Tap", s);
                let row = switch_row(u, "Prioritize the latest key", &mut cfg.snap_enabled, s);
                u.interact(row, u.id().with("Snap Tap help"), Sense::hover())
                    .on_hover_text("Takes effect when both keys in a pair are held.");
                let snap_message = match snap_status(&cfg, &self.prefs.keyboard, active) {
                    SnapStatus::SoftwareOff => {
                        u.label(
                            RichText::new("Snap Tap is inactive while software controls are off.")
                                .size(font)
                                .color(ORANGE),
                        );
                        let width = u.available_width().min((172. * s).max(155.));
                        let (_, button) = u.allocate_space(vec2(width, (34. * s).max(29.)));
                        if action(u, button, "Enable for this session", false, true) {
                            cfg.enabled = true;
                        }
                        field_label(
                            u,
                            "Enables all configured keyboard rules for this session.",
                            font,
                        );
                        None
                    }
                    SnapStatus::Pending => {
                        Some(("Select Apply changes to update Snap Tap.", ORANGE))
                    }
                    SnapStatus::Empty => Some(("Add a key pair to use Snap Tap.", ORANGE)),
                    SnapStatus::Starting => Some((status, MUTED)),
                    SnapStatus::Active => Some(("Snap Tap is active.", ACC)),
                    SnapStatus::Hidden => None,
                };
                if let Some((message, color)) = snap_message {
                    u.label(RichText::new(message).size(font).color(color));
                }
                u.scope(|u| snap_pairs(u, &mut cfg, s));

                section(u, "Gaming Mode", s);
                let mode = match cfg.gaming {
                    GamingMode::Off => 0,
                    GamingMode::Always => 1,
                    GamingMode::GameOnly => 2,
                };
                let (_, area) = u.allocate_space(vec2(u.available_width(), (32. * s).max(27.)));
                if let Some(index) = self.keyboard_segments(
                    u,
                    area,
                    "gaming mode",
                    &["Off", "Always on", "In games"],
                    mode,
                ) {
                    cfg.gaming = [GamingMode::Off, GamingMode::Always, GamingMode::GameOnly][index];
                }
                if cfg.gaming == GamingMode::GameOnly {
                    game_list(u, &mut cfg, font, &mut self.alert);
                }
                field_label(u, "Blocks Windows and Menu keys while active.", font);
                u.horizontal_wrapped(|u| {
                    u.spacing_mut().item_spacing.x = (18. * s).max(12.);
                    u.checkbox(&mut cfg.block_alt_tab, RichText::new("Block Alt + Tab").size(font));
                    u.checkbox(&mut cfg.block_alt_f4, RichText::new("Block Alt + F4").size(font));
                });

                u.add_space(5. * s);
            });
        if cfg != previous {
            draft.edit(Change::Keyboard(cfg));
        }
    }

    fn keyboard_segments(
        &self,
        u: &Ui,
        bounds: Rect,
        id: &str,
        options: &[&str],
        current: usize,
    ) -> Option<usize> {
        let p = u.painter();
        p.rect_filled(bounds, bounds.height() * 0.5, C::from_black_alpha(104));
        border(p, bounds, bounds.height() * 0.5, LINE);
        let inner = bounds.shrink(3.);
        let width = inner.width() / options.len() as f32;
        let at_index = |index: f32| {
            at(
                inner.left() + index * width,
                inner.top(),
                width,
                inner.height(),
            )
        };
        let offset = u.ctx().animate_value_with_time(
            u.id().with((id, "lens")),
            current as f32,
            u.style().animation_time,
        );
        self.lens(p, at_index(offset));
        let mut changed = None;
        for (index, name) in options.iter().enumerate() {
            let cell = at_index(index as f32);
            let (response, hover, down) = hit(u, cell, (id, index), name);
            let selected = index == current;
            if hover > 0.001 {
                p.rect_filled(
                    cell.shrink(down),
                    cell.height() * 0.5,
                    C::from_white_alpha((23. * hover) as u8),
                );
            }
            centered(
                p,
                cell.center(),
                name,
                (bounds.height() * 0.38).clamp(10., 14.),
                mix(MUTED, WHITE, f32::from(selected).max(hover)),
            );
            if response.clicked() && !selected {
                changed = Some(index);
            }
        }
        changed
    }
}

fn game_list(u: &mut Ui, cfg: &mut Config, size: f32, alert: &mut Option<(String, String)>) {
    use crate::windows::games;
    let summary = if cfg.games.is_empty() {
        "Uses full-screen detection. Add games to match only those apps, including in windowed mode."
    } else {
        "Only while one of these games is in the foreground."
    };
    field_label(u, summary, size);
    let mut remove = None;
    for (n, game) in cfg.games.iter().enumerate() {
        let name = game.file_name().unwrap_or_default().to_string_lossy();
        let (_, row) = u.allocate_space(vec2(u.available_width(), 25.));
        let short = shortened(u.painter(), &name, row.width() - 34., bold(size));
        title(u.painter(), row.left(), row.center().y, &short, size, ICE);
        u.interact(row, u.id().with(n), Sense::hover())
            .on_hover_text(game.display().to_string());
        if icon(
            u,
            at(row.right() - 28., row.top(), 28., 25.),
            &format!("Remove game {}", n + 1),
            0xe74d,
        ) {
            remove = Some(n);
        }
    }
    if let Some(n) = remove {
        cfg.games.remove(n);
    }
    let (_, row) = u.allocate_space(vec2(110., 27.));
    if action(u, row, "Add game…", false, cfg.games.len() < 64) {
        match games::choose_game() {
            Ok(Some(path)) if !cfg.games.iter().any(|g| games::same_game(g, &path)) => {
                cfg.games.push(path)
            }
            Err(e) => *alert = Some(("Choose a game".into(), e)),
            _ => (),
        }
    }
}

fn section(u: &mut Ui, name: &str, scale: f32) {
    u.add_space((6. * scale).max(4.));
    let (_, row) = u.allocate_space(vec2(u.available_width(), (34. * scale).max(29.)));
    divider(u.painter(), row);
    title(
        u.painter(),
        row.left(),
        row.center().y + 4. * scale,
        name,
        (17. * scale).max(14.),
        MINT,
    );
}

fn switch_row(u: &mut Ui, name: &str, on: &mut bool, scale: f32) -> Rect {
    let (_, row) = u.allocate_space(vec2(u.available_width(), (30. * scale).max(26.)));
    let position = at(row.right() - 48., row.top(), 48., row.height());
    title(
        u.painter(),
        row.left(),
        row.center().y,
        name,
        (15. * scale).max(12.),
        WHITE,
    );
    if toggle(u, position, name, *on) {
        *on = !*on;
    }
    Rect::from_min_max(row.min, pos2(position.left(), row.bottom()))
}

fn field_label(u: &mut Ui, text: &str, size: f32) {
    u.label(RichText::new(text).size(size).color(MUTED));
}

#[derive(Debug, PartialEq, Eq)]
enum SnapStatus {
    Hidden,
    SoftwareOff,
    Pending,
    Empty,
    Starting,
    Active,
}

fn snap_status(draft: &Config, applied: &Config, active: bool) -> SnapStatus {
    if draft.snap_enabled && !draft.enabled && !applied.enabled {
        SnapStatus::SoftwareOff
    } else if (draft.snap_enabled || applied.snap_enabled)
        && (draft.snap_enabled != applied.snap_enabled
            || draft.enabled != applied.enabled
            || draft.snap_pairs != applied.snap_pairs)
    {
        SnapStatus::Pending
    } else if !draft.snap_enabled {
        SnapStatus::Hidden
    } else if draft.snap_pairs.is_empty() {
        SnapStatus::Empty
    } else if active {
        SnapStatus::Active
    } else {
        SnapStatus::Starting
    }
}

#[test]
fn saved_snap_tap_requires_session_enable_and_apply() {
    let mut saved = Config {
        snap_enabled: true,
        ..Config::default()
    };
    let mut draft = saved.clone();
    assert_eq!(snap_status(&draft, &saved, false), SnapStatus::SoftwareOff);
    draft.enabled = true;
    assert_eq!(snap_status(&draft, &saved, false), SnapStatus::Pending);
    saved.clone_from(&draft);
    assert_eq!(snap_status(&draft, &saved, false), SnapStatus::Starting);
    assert_eq!(snap_status(&draft, &saved, true), SnapStatus::Active);
    draft.enabled = false;
    assert_eq!(snap_status(&draft, &saved, true), SnapStatus::Pending);
    draft.snap_enabled = false;
    assert_eq!(snap_status(&draft, &saved, true), SnapStatus::Pending);
}

fn snap_pairs(u: &mut Ui, cfg: &mut Config, scale: f32) {
    let gap = (11. * scale).max(8.);
    u.spacing_mut().item_spacing = vec2(gap, gap);
    u.spacing_mut().interact_size.y = (31. * scale).max(27.);
    let mut removed = None;
    for index in 0..cfg.snap_pairs.len() {
        let mut pair = cfg.snap_pairs[index];
        u.push_id(("snap pair", index), |u| {
            u.horizontal(|u| {
                let width = (u.available_width() - 16. - 24. - 3. * gap) * 0.5;
                for side in 0..2 {
                    let current = pair[side];
                    if let Some(key) = key_picker(
                        u,
                        side,
                        if side == 0 {
                            "First Snap Tap key"
                        } else {
                            "Second Snap Tap key"
                        },
                        width,
                        current,
                        &[],
                        |key| {
                            snap_supported(key)
                                && (key == current
                                    || !pair.contains(&key)
                                        && !cfg.snap_pairs.iter().any(|other| other.contains(&key)))
                        },
                    ) {
                        pair[side] = key;
                    }
                    if side == 0 {
                        let (_, arrow) = u.allocate_space(vec2(16., u.spacing().interact_size.y));
                        glyph(u.painter(), arrow.center(), 0xE8AB, 12., MUTED);
                    }
                }
                let (_, remove) = u.allocate_space(vec2(24., u.spacing().interact_size.y));
                if icon(u, remove, "Remove Snap Tap pair", 0xE74D) {
                    removed = Some(index);
                }
            });
        });
        cfg.snap_pairs[index] = pair;
    }
    if let Some(index) = removed {
        cfg.snap_pairs.remove(index);
    }
    let available =
        |key| snap_supported(key) && !cfg.snap_pairs.iter().any(|pair| pair.contains(&key));
    let suggested = [[0x41, 0x44], [0x25, 0x27], [0x57, 0x53], [0x26, 0x28]]
        .into_iter()
        .find(|pair| pair.iter().copied().all(available))
        .or_else(|| {
            let mut free = (1..=NUM_ENTER).filter(|key| available(*key));
            Some([free.next()?, free.next()?])
        });
    u.add_space((4. * scale).max(3.));
    let (_, row) = u.allocate_space(vec2((116. * scale).max(100.), (34. * scale).max(29.)));
    if action(
        u,
        row,
        "Add pair",
        false,
        suggested.is_some() && cfg.snap_pairs.len() < MAX_PAIRS,
    ) && let Some(pair) = suggested
    {
        cfg.snap_pairs.push(pair);
    }
}

fn physical_key(key: u16) -> bool {
    source_supported(key) && KEY_ROWS.iter().any(|row| row.contains(&key))
}

fn key_for_led(index: usize) -> u16 {
    KEY_ROWS
        .get(index / KEY_COLUMNS)
        .map_or(0, |row| row[index % KEY_COLUMNS])
}

fn key_picker(
    u: &mut Ui,
    salt: impl std::hash::Hash,
    label: &str,
    width: f32,
    current: u16,
    special: &[(u16, &str)],
    allow: impl Fn(u16) -> bool,
) -> Option<u16> {
    let id = Id::new(salt);
    let query_id = u.make_persistent_id(id.with("key search"));
    let selected = special
        .iter()
        .find(|(key, _)| *key == current)
        .map_or_else(|| key_name(current), |(_, label)| (*label).to_owned());
    let combo = ComboBox::from_id_salt(id)
        .selected_text(RichText::new(&selected).color(ICE))
        .width(width)
        .height(245.)
        .truncate()
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    let popup = u
        .allocate_ui_with_layout(
            vec2(width, u.spacing().interact_size.y),
            egui::Layout::top_down(Align::Min),
            |u| {
                u.set_width(width);
                combo.show_ui(u, |u| {
                    let previous = u.data_mut(|data| data.remove_temp::<String>(query_id));
                    let opened = previous.is_none();
                    let mut query = previous.unwrap_or_default();
                    let search = u.add(
                        TextEdit::singleline(&mut query)
                            .hint_text("Find a key")
                            .desired_width(u.available_width().max(96.)),
                    );
                    if opened {
                        search.request_focus();
                    }
                    let needle = query.trim().to_lowercase();
                    u.data_mut(|data| data.insert_temp(query_id, query));
                    let enter = search.lost_focus()
                        && !needle.is_empty()
                        && u.input(|input| input.key_pressed(Key::Enter));
                    let mut clicked = None;
                    let mut first = None;
                    let mut exact = None;
                    let candidates = special
                        .iter()
                        .map(|(key, label)| (*key, (*label).to_owned()))
                        .chain(
                            (1..=NUM_ENTER)
                                .filter(|key| supported_key(*key) && allow(*key))
                                .map(|key| (key, key_name(key))),
                        );
                    for (key, name) in candidates {
                        let lower = name.to_lowercase();
                        if !lower.contains(&needle) {
                            continue;
                        }
                        first.get_or_insert(key);
                        if lower == needle {
                            exact = Some(key);
                        }
                        if u.selectable_label(current == key, name).clicked() {
                            clicked = Some(key);
                        }
                    }
                    if first.is_none() {
                        u.label(RichText::new("No matching keys").color(MUTED));
                    }
                    clicked.or_else(|| if enter { exact.or(first) } else { None })
                })
            },
        )
        .inner;
    popup.response.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::ComboBox,
            u.is_enabled(),
            format!("{label}: {selected}"),
        )
    });
    let choice = popup.inner.flatten();
    if popup.inner.is_none() || choice.is_some() {
        u.data_mut(|data| {
            data.remove::<String>(query_id);
        });
    }
    if choice.is_some() {
        u.memory_mut(|memory| memory.close_popup());
        popup.response.request_focus();
    }
    popup.response.on_hover_text(selected);
    choice
}

fn key_name(key: u16) -> String {
    let label = match key {
        DEFAULT_KEY => "Choose key…",
        0 => "Disabled",
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Enter",
        0x13 => "Pause",
        0x14 => "Caps Lock",
        0x1B => "Escape",
        0x20 => "Space",
        0x21 => "Page Up",
        0x22 => "Page Down",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Left Arrow",
        0x26 => "Up Arrow",
        0x27 => "Right Arrow",
        0x28 => "Down Arrow",
        0x2C => "Print Screen",
        0x2D => "Insert",
        0x2E => "Delete",
        0x30..=0x39 | 0x41..=0x5A => return (key as u8 as char).to_string(),
        0x5B => "Left Windows",
        0x5C => "Right Windows",
        0x5D => "Menu",
        0x60..=0x69 => return format!("Numpad {}", key - 0x60),
        0x6A => "Numpad *",
        0x6B => "Numpad +",
        0x6C => "Numpad separator",
        0x6D => "Numpad -",
        0x6E => "Numpad .",
        0x6F => "Numpad /",
        0x70..=0x87 => return format!("F{}", key - 0x70 + 1),
        0x90 => "Num Lock",
        0x91 => "Scroll Lock",
        0xA0 => "Left Shift",
        0xA1 => "Right Shift",
        0xA2 => "Left Ctrl",
        0xA3 => "Right Ctrl",
        0xA4 => "Left Alt",
        0xA5 => "Right Alt",
        0xA6 => "Browser Back",
        0xA7 => "Browser Forward",
        0xA8 => "Browser Refresh",
        0xA9 => "Browser Stop",
        0xAA => "Browser Search",
        0xAB => "Browser Favorites",
        0xAC => "Browser Home",
        0xAD => "Mute",
        0xAE => "Volume Down",
        0xAF => "Volume Up",
        0xB0 => "Next Track",
        0xB1 => "Previous Track",
        0xB2 => "Stop",
        0xB3 => "Play / Pause",
        0xB4 => "Launch Mail",
        0xB5 => "Launch Media Player",
        0xB6 => "Launch App 1",
        0xB7 => "Launch App 2",
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        0xDF => "OEM punctuation",
        0xE2 => "ISO extra key",
        NUM_ENTER => "Numpad Enter",
        _ => return format!("Key {key:#04X}"),
    };
    label.into()
}

#[test]
fn keyboard_art_selects_the_corresponding_windows_keys() {
    let rect = at(0., 0., 620., 218.);
    let ctx = Context::default();
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        },
        |ctx| {
            let art = ctx.layer_painter(LayerId::background());
            let mut colors = [[0; 3]; KEY_COLUMNS * KEY_ROWS.len()];
            for (point, key) in [
                (pos2(35., 37.), 0x1B),
                (pos2(80., 117.), u16::from(b'A')),
                (pos2(130., 117.), u16::from(b'D')),
                (pos2(372., 119.), 0x0D),
                (pos2(586., 157.), NUM_ENTER),
                (pos2(325., 169.), 0), // Fn is internal to the keyboard.
            ] {
                let (hover, _) = art::paint_keys(&art, rect, &mut colors, Some(point), &[], [0; 3]);
                assert_eq!(key_for_led(hover.unwrap().0), key);
            }
        },
    );
}
