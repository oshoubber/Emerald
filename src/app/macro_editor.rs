//! Native macro editor. Recordings stay in the draft until Save macro.
use super::*;
use macros::{
    Button as InputButton, Motion, Step,
    recorder::{COUNTDOWN, Purpose, Recorder, ResultData, Timing},
};

#[derive(Clone, Copy, Default, PartialEq)]
enum MouseInput {
    #[default]
    Movement,
    Buttons,
    KeyboardOnly,
}

#[derive(Default)]
pub(in crate::app) struct MacroEditor {
    item: MacroDefinition,
    mouse: MouseInput,
    motion: Motion,
    timing: Timing,
    fixed_ms: u32,
    capture: Option<Recorder>,
    #[cfg(feature = "visual-fixtures")]
    preview_recording: bool,
    count: usize,
    selected: Option<usize>,
    undo: Option<Vec<Step>>,
    reveal: bool,
}
#[test]
fn movement_is_default_and_mouse_choices_are_independent_of_timing() {
    let mut editor = MacroEditor::default();
    assert_eq!(
        editor.record_purpose(),
        Purpose::Record(Some(Motion::Relative), Timing::Recorded)
    );
    editor.timing = Timing::Fixed(75);
    editor.motion = Motion::Raw;
    for (mouse, expected) in [
        (MouseInput::KeyboardOnly, None),
        (MouseInput::Buttons, Some(Motion::Off)),
        (MouseInput::Movement, Some(Motion::Raw)),
    ] {
        editor.mouse = mouse;
        assert_eq!(
            editor.record_purpose(),
            Purpose::Record(expected, Timing::Fixed(75))
        );
    }
}

fn stop_rect(ctx: &Context) -> Rect {
    Rect::from_center_size(ctx.screen_rect().center() + vec2(0., 88.), vec2(154., 42.))
}
fn stop_pixels(ctx: &Context) -> [i32; 4] {
    let r = stop_rect(ctx);
    [r.left(), r.top(), r.right(), r.bottom()].map(|p| (p * ctx.pixels_per_point()).round() as i32)
}
fn select<T: Copy + PartialEq>(
    u: &mut Ui,
    r: Rect,
    id: &str,
    current: &mut T,
    values: &[(T, &str)],
) {
    let text = values
        .iter()
        .find(|(k, _)| k == current)
        .map_or("", |v| v.1);
    let field = choice(u, r, id, text, 14., ICE);
    menu(u, &field, |u| {
        u.set_width((r.width() - 16.).max(125.));
        for &(value, name) in values {
            let (_, row) = u.allocate_space(vec2(u.available_width(), 30.));
            let (a, h, d) = hit(u, row, (id, name), name);
            let on = *current == value;
            let p = u.painter();
            p.rect_filled(
                row.shrink(d),
                8,
                WHITE.gamma_multiply(0.08 * h + if on { 0.10 } else { 0. }),
            );
            title(
                p,
                row.left() + 9.,
                row.center().y,
                name,
                14.,
                if on { ICE } else { WHITE },
            );
            if on {
                glyph(p, row.right_center() - vec2(13., 0.), 0xe73e, 13., MINT);
            }
            if a.clicked() {
                *current = value;
                u.memory_mut(|m| m.close_popup());
            }
        }
    });
}

fn number(
    u: &mut Ui,
    r: Rect,
    key: impl std::hash::Hash,
    value: &mut u32,
    max: u32,
    suffix: &str,
) -> bool {
    let mut changed = false;
    u.push_id(key, |u| {
        let p = u.painter();
        let min = if suffix == "×" { 1 } else { 0 };
        let hover = anim(u, u.id().with("hover"), u.rect_contains_pointer(r));
        glass(p, r, 9., 0., hover, c(0x152930));
        let step = if suffix == "×" { 1 } else { 10 };
        for (up, symbol) in [(false, "−"), (true, "+")] {
            let x = if up { r.right() - 15. } else { r.left() + 15. };
            let (a, h, d) = hit(
                u,
                Rect::from_center_size(pos2(x, r.center().y), vec2(28., r.height())),
                symbol,
                if up { "Increase" } else { "Decrease" },
            );
            p.text(
                pos2(x, r.center().y),
                Align2::CENTER_CENTER,
                symbol,
                bold(16. - d),
                mix(MUTED, WHITE, h),
            );
            if a.clicked() {
                *value = if up {
                    value.saturating_add(step).min(max)
                } else {
                    value.saturating_sub(step).max(min)
                };
                changed = true;
            }
        }
        let mut child = u.new_child(
            UiBuilder::new()
                .max_rect(r.shrink2(vec2(28., 0.)))
                .layout(Layout::centered_and_justified(Direction::LeftToRight)),
        );
        child.visuals_mut().override_text_color = Some(ICE);
        let a = child.add(
            DragValue::new(value)
                .range(min..=max)
                .speed(if suffix == "×" { 0.1 } else { 1. })
                .suffix(suffix)
                .update_while_editing(false),
        );
        changed |= a.changed();
    });
    changed
}

impl MacroEditor {
    fn record_purpose(&self) -> Purpose {
        let motion = match self.mouse {
            MouseInput::Movement => Some(self.motion),
            MouseInput::Buttons => Some(Motion::Off),
            MouseInput::KeyboardOnly => None,
        };
        Purpose::Record(motion, self.timing)
    }

    pub(super) fn open(item: &MacroDefinition) -> Result<Self, String> {
        let mut item = item.clone();
        item.events = item.steps()?;
        item.sequence.clear();
        let motion = item
            .events
            .iter()
            .rev()
            .find_map(|event| match event {
                Step::Move(mode, _) => Some(*mode),
                _ => None,
            })
            .unwrap_or_default();
        Ok(Self {
            item,
            motion,
            ..Default::default()
        })
    }

    pub(in crate::app) fn recording(&self) -> bool {
        self.capture.is_some()
    }

    fn insert(&mut self, steps: Vec<Step>, append: bool) {
        if steps.is_empty() {
            return;
        }
        let list = &mut self.item.events;
        let i = self
            .selected
            .filter(|_| !append)
            .map_or(list.len(), |i| (i + 1).min(list.len()));
        self.undo = Some(list.clone());
        self.selected = Some(i + steps.len() - 1);
        list.splice(i..i, steps);
        self.reveal = true;
    }

    fn undo(&mut self) {
        if let Some(steps) = self.undo.take() {
            self.item.events = steps;
            self.selected = None;
        }
    }

    pub(in crate::app) fn show_capture(&self, u: &mut Ui, r: Rect) -> bool {
        if let Some(session) = &self.capture {
            self.paint_capture(u, r, session.purpose, session.start.elapsed().as_secs_f32());
            return true;
        }
        #[cfg(feature = "visual-fixtures")]
        if self.preview_recording {
            self.paint_capture(u, r, self.record_purpose(), 5.4);
            return true;
        }
        false
    }

    fn paint_capture(&self, u: &mut Ui, r: Rect, purpose: Purpose, dt: f32) {
        let p = u.painter();
        let center = r.center();
        let (heading, sub) = match purpose {
            Purpose::Record(..) if dt < COUNTDOWN.as_secs_f32() => (
                format!(
                    "Starting in {}",
                    (COUNTDOWN.as_secs_f32() - dt).ceil() as i32
                ),
                "Alt+Tab to your game now. Switch back to finish.".into(),
            ),
            Purpose::Record(..) => (
                format!("Recording  ·  {:.1} s", dt - COUNTDOWN.as_secs_f32()),
                format!(
                    "{} events   ·   Switching windows ends this take",
                    self.count
                ),
            ),
            Purpose::Device => (
                "Press a device key or button".into(),
                "Use the keyboard, mouse or keypad you want to assign. Esc cancels.".into(),
            ),
            Purpose::Shortcut => (
                "Press a shortcut".into(),
                "Hold any modifiers, then press a key. Esc cancels.".into(),
            ),
            Purpose::Insert => (
                "Press a key or click a button".into(),
                "You can also use a key combination or turn the scroll wheel. Esc cancels.".into(),
            ),
        };
        let recording = matches!(purpose, Purpose::Record(..));
        let color = if recording { ERROR_RED } else { MINT };
        let at = center - vec2(0., 78.);
        let pulse = if u.style().animation_time < 0.01 {
            0.
        } else {
            0.5 + 0.5 * (dt * 4.).sin()
        };
        glow(p, at, 53., 45., color.gamma_multiply(0.18 + 0.12 * pulse));
        p.circle_stroke(
            at,
            23. + 4. * pulse,
            Stroke::new(1.4_f32, color.gamma_multiply(0.65)),
        );
        p.circle_filled(at, 11., color);
        p.text(
            center - vec2(0., 13.),
            Align2::CENTER_CENTER,
            heading,
            bold(23.),
            WHITE,
        );
        p.text(
            center + vec2(0., 22.),
            Align2::CENTER_CENTER,
            sub,
            FontId::proportional(15.),
            MUTED,
        );
        let button = stop_rect(u.ctx());
        let over = u.ctx().input(|i| {
            i.pointer
                .hover_pos()
                .is_some_and(|pos| button.contains(pos))
        });
        glass(p, button, 12., 0., f32::from(over), c(0x1b252d));
        p.text(
            button.center(),
            Align2::CENTER_CENTER,
            if recording {
                "Stop recording"
            } else {
                "Cancel"
            },
            bold(15.),
            WHITE,
        );
        u.ctx().request_repaint_after(Duration::from_millis(30));
    }

    fn timeline(&mut self, u: &mut Ui, r: Rect) -> bool {
        let p = u.painter().clone();
        p.rect_filled(r, 16, C::from_black_alpha(69));
        border(&p, r, 16., WHITE.gamma_multiply(0.12));
        if self.item.events.is_empty() {
            let center = r.center();
            glyph(&p, center - vec2(0., 36.), 0xe756, 27., ICE);
            p.text(
                center,
                Align2::CENTER_CENTER,
                "Ready to record",
                bold(18.),
                WHITE,
            );
            p.text(
                center + vec2(0., 27.),
                Align2::CENTER_CENTER,
                "Record a sequence or add one input at a time.",
                FontId::proportional(13.),
                MUTED,
            );
            return false;
        }
        let mut edit = None;
        let mut changed = false;
        let count = self.item.events.len();
        let need_scroll = std::mem::take(&mut self.reveal);
        let inner = r.shrink(8.);
        let mut child = u.new_child(UiBuilder::new().max_rect(inner).id_salt("macro timeline"));
        child.set_clip_rect(u.clip_rect().intersect(inner));
        child.spacing_mut().item_spacing.y = 4.;
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(inner.height())
            .show_rows(&mut child, 40., count, |u, range| {
                let start = u.max_rect().top() - range.start as f32 * 44.;
                for i in range {
                    u.push_id(i, |u| {
                        let (_, row) = u.allocate_space(vec2(u.available_width() - 7., 40.));
                        let amount = (row.intersect(inner).height() / row.height()).clamp(0., 1.);
                        u.multiply_opacity(amount * amount * (3. - 2. * amount));
                        let y = row.center().y;
                        let selected = self.selected == Some(i);
                        let step = &self.item.events[i];
                        let (name, detail) = step.describe();
                        let is_delay = matches!(step, Step::Delay(_));
                        let (symbol, color) = match step {
                            Step::Delay(_) => (0xe823, MUTED),
                            Step::Chord(_) | Step::Press(InputButton::Key(_), _) => (0xe765, ICE),
                            Step::Move(..) => (0xe7c1, MINT),
                            _ => (0xe962, MINT),
                        };
                        let (a, h, d) = hit(
                            u,
                            at(
                                row.left(),
                                row.top(),
                                row.width() - if is_delay { 225. } else { 96. },
                                40.,
                            ),
                            "event",
                            &name,
                        );
                        if a.clicked() {
                            self.selected = (!selected).then_some(i);
                        }
                        if let Step::Move(mode, path) = step {
                            a.clone().on_hover_ui(|u| path_preview(u, *mode, path));
                        }
                        let on = anim(u, a.id.with("on"), selected);
                        let p = u.painter();
                        p.rect_filled(
                            row.shrink(d),
                            9,
                            WHITE.gamma_multiply(0.026 + 0.05 * h + 0.085 * on),
                        );
                        right(p, row.left() + 33., y, &(i + 1).to_string(), 12., MUTED);
                        glyph(p, pos2(row.left() + 54., y), symbol, 16., color);
                        let end = row.right() - 96.;
                        let w = end
                            - row.left()
                            - 72.
                            - if is_delay {
                                131.
                            } else {
                                p.layout_no_wrap(detail.clone(), bold(13.), MUTED).size().x + 10.
                            };
                        title(
                            p,
                            row.left() + 74.,
                            y,
                            &shortened(p, &name, w, bold(14.)),
                            14.,
                            if is_delay { MUTED } else { WHITE },
                        );
                        if let Step::Delay(delay) = step {
                            let mut ms = delay.as_millis().min(u32::MAX as u128) as u32;
                            if number(
                                u,
                                at(end - 126., y - 15., 126., 30.),
                                "time",
                                &mut ms,
                                600000,
                                " ms",
                            ) {
                                edit = Some((i, Edit::Time(ms)));
                            }
                        } else {
                            right(p, end, y, &detail, 13., color);
                        }
                        for (n, (label, code, op)) in [
                            ("Move up", 0xe70e, Edit::Up),
                            ("Move down", 0xe70d, Edit::Down),
                            (
                                if matches!(step, Step::Press(..)) {
                                    "Remove press and release"
                                } else {
                                    "Remove event"
                                },
                                0xe74d,
                                Edit::Delete,
                            ),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if (n == 0 && i == 0) || (n == 1 && i + 1 == count) {
                                continue;
                            }
                            if icon(
                                u,
                                at(row.right() - 85. + n as f32 * 28., y - 15., 27., 30.),
                                label,
                                code,
                            ) {
                                edit = Some((i, op));
                            }
                        }
                    });
                }
                if need_scroll && let Some(i) = self.selected {
                    let y = start + i as f32 * 44.;
                    u.scroll_to_rect(at(u.max_rect().left(), y, 1., 40.), None);
                }
            });
        if let Some((i, op)) = edit {
            let list = &mut self.item.events;
            self.undo = Some(list.clone());
            let pos = match op {
                Edit::Time(ms) => {
                    list[i] = Step::Delay(Duration::from_millis(ms.into()));
                    i
                }
                Edit::Delete => remove_action(list, i),
                Edit::Up => {
                    list.swap(i, i - 1);
                    i - 1
                }
                Edit::Down => {
                    list.swap(i, i + 1);
                    i + 1
                }
            };
            self.selected = (!list.is_empty()).then_some(pos);
            changed = true;
        }
        changed
    }
}

fn remove_action(list: &mut Vec<Step>, i: usize) -> usize {
    let mut first = i;
    if let Step::Press(key, down) = list.remove(i) {
        let other = Step::Press(key, !down);
        let pair = if down {
            list[i..].iter().position(|s| s == &other).map(|n| i + n)
        } else {
            list[..i].iter().rposition(|s| s == &other)
        };
        if let Some(n) = pair {
            list.remove(n);
            first = i.min(n);
        }
    }
    first.saturating_sub(1)
}

fn path_preview(u: &mut Ui, mode: Motion, path: &[macros::Point]) {
    let (_, area) = u.allocate_space(vec2(215., 115.));
    let mut cursor = Pos2::ZERO;
    let mut points = vec![];
    let relative = matches!(mode, Motion::Relative | Motion::Raw);
    if relative {
        points.push(cursor);
    }
    for point in path {
        let xy = vec2(point.x as f32, point.y as f32);
        cursor = if relative { cursor + xy } else { xy.to_pos2() };
        points.push(cursor);
    }
    if points.is_empty() {
        return;
    }
    let bounds = Rect::from_points(&points);
    let scale = (area.shrink(9.).size() / bounds.size().max(Vec2::splat(1.))).min_elem();
    let stride = points.len().div_ceil(400);
    let map = |pos: Pos2| area.center() + (pos - bounds.center()) * scale;
    let mut line = points
        .iter()
        .step_by(stride)
        .map(|p| map(*p))
        .collect::<Vec<_>>();
    line.push(map(cursor));
    let p = u.painter();
    p.rect_filled(area, 9, C::from_black_alpha(80));
    p.circle_filled(line[0], 3., ICE);
    p.add(Shape::line(line, Stroke::new(1.5_f32, ICE)));
    p.circle_filled(map(cursor), 4., MINT);
}

enum Edit {
    Time(u32),
    Up,
    Down,
    Delete,
}

fn assign(u: &mut Ui, rect: Rect, id: &str, value: Option<&str>, hint: &str) -> (bool, bool) {
    let button = at(
        rect.left(),
        rect.top(),
        rect.width() - if value.is_some() { 36. } else { 0. },
        rect.height(),
    );
    let (a, h, d) = hit(u, button, id, id);
    let p = u.painter();
    glass(p, button.shrink(d), 10., 0., h, c(0x152930));
    let text = value.unwrap_or(hint);
    let clipped = shortened(p, text, button.width() - 19., bold(14.));
    p.text(
        button.center(),
        Align2::CENTER_CENTER,
        &clipped,
        bold(14.),
        if value.is_some() { MINT } else { ICE },
    );
    let a = if text != clipped {
        a.on_hover_text(text)
    } else {
        a
    };
    (
        a.clicked(),
        value.is_some()
            && icon(
                u,
                at(rect.right() - 32., rect.top(), 32., rect.height()),
                &format!("Clear {id}"),
                0xe8bb,
            ),
    )
}

#[test]
fn remove_hold_leaves_other_buttons_and_delays_intact() {
    let press = |n, down| Step::Press(InputButton::Mouse(n), down);
    let mut events = vec![
        press(1, true),
        press(2, true),
        Step::Delay(Duration::from_millis(90)),
        press(1, false),
        press(2, false),
    ];
    remove_action(&mut events, 3);
    assert_eq!(
        events,
        [
            press(2, true),
            Step::Delay(Duration::from_millis(90)),
            press(2, false)
        ]
    );
    remove_action(&mut events, 0);
    assert_eq!(events.len(), 1);
}

impl App {
    #[cfg(feature = "visual-fixtures")]
    pub(in crate::app) fn macro_fixture(&mut self, ctx: &Context) {
        self.busy = false;
        self.page = Page::Macros;
        let mut entry = MacroDefinition {
            name: "Select and copy".into(),
            trigger: "Ctrl+Alt+G".into(),
            sequence: "Ctrl+A, 100ms, Ctrl+C".into(),
            ..Default::default()
        };
        entry.events = entry.steps().unwrap();
        entry.events.extend([
            Step::Delay(Duration::from_millis(225)),
            Step::Press(InputButton::Mouse(1), true),
            Step::Move(
                Motion::Relative,
                vec![macros::Point { x: 2, y: 3, ms: 6 }; 35],
            ),
            Step::Press(InputButton::Mouse(1), false),
            Step::Scroll(120, false),
        ]);
        entry.sequence.clear();
        entry.binding = Some(macros::Binding {
            vid: 0x1532,
            pid: 0x022b,
            button: InputButton::Key(65),
        });
        self.prefs.macros.push(entry.clone());
        if std::env::args().any(|a| a == "--editor") {
            self.editor = MacroEditor::open(&entry).unwrap();
            self.editor.preview_recording = std::env::args().any(|a| a == "--recording-preview");
            self.editor.count = entry.events.len();
            self.editor.timing = Timing::Fixed(75);
            self.editor.fixed_ms = 75;
            self.open(Overlay::Macro(Some(0)), ctx);
        } else if std::env::args().any(|a| a == "--new-macro") {
            self.open(Overlay::Macro(None), ctx);
        }
    }
    pub(super) fn edit_macro_modal(&mut self, u: &mut Ui, r: Rect, index: Option<usize>) {
        let mut listen = None;
        let p = u.painter().clone();
        let ed = &mut self.editor;
        let x = r.left();
        let y = r.top();
        let sx = r.right() - 259.;
        let w = sx - x - 35.;
        let bottom = r.bottom() - 42.;
        let name = field(
            u,
            at(x, y, w, 40.),
            "macro name",
            &mut ed.item.name,
            "Macro name",
            80,
        );
        focus_new_field(&name);
        if name.changed() {
            self.modal_error.clear();
        }
        let toolbar = y + 55.;
        let record = at(x, toolbar, 111., 36.);
        let (a, h, d) = hit(u, record, "record", "Record");
        let red = c(0xff777d);
        p.rect_filled(record.shrink(d), 11, red.gamma_multiply(0.11 + 0.09 * h));
        border(&p, record, 11., red.gamma_multiply(0.49 + 0.45 * h));
        p.circle_filled(pos2(x + 20., record.center().y), 5. + h, red);
        title(
            &p,
            x + 34.,
            record.center().y,
            "Record",
            15.,
            mix(red, WHITE, h * 0.6),
        );
        if a.clicked() {
            listen = Some(ed.record_purpose());
        }
        if action(u, at(x + 120., toolbar, 92., 36.), "+ Input", false, true) {
            listen = Some(Purpose::Insert);
        }
        if action(u, at(x + 221., toolbar, 92., 36.), "+ Delay", false, true) {
            ed.insert(vec![Step::Delay(Duration::from_millis(100))], false);
            self.modal_error.clear();
        }
        if ed.undo.is_some() && icon(u, at(x + w - 85., toolbar, 34., 36.), "Undo", 0xe7a7) {
            ed.undo();
        }
        if !ed.item.events.is_empty()
            && icon(
                u,
                at(x + w - 40., toolbar, 34., 36.),
                "Clear events",
                0xe74d,
            )
        {
            ed.undo = Some(std::mem::take(&mut ed.item.events));
            ed.selected = None;
        }
        if ed.timeline(u, at(x, y + 105., w, bottom - y - 126.)) {
            self.modal_error.clear();
        }
        p.vline(sx - 18., y..=bottom - 21., Stroke::new(1.0f32, LINE));
        let sw = r.right() - sx;
        title(&p, sx, y + 9., "Mouse input", 15., WHITE);
        select(
            u,
            at(sx, y + 26., sw, 35.),
            "mouse input",
            &mut ed.mouse,
            &[
                (MouseInput::Movement, "Movement, clicks & scrolling"),
                (MouseInput::Buttons, "Clicks & scrolling"),
                (MouseInput::KeyboardOnly, "Keyboard only"),
            ],
        );
        if ed.mouse == MouseInput::Movement {
            select(
                u,
                at(sx, y + 70., sw, 35.),
                "movement coordinates",
                &mut ed.motion,
                &[
                    (Motion::Relative, "From pointer position"),
                    (Motion::Raw, "Raw movement (games)"),
                    (Motion::Screen, "Fixed screen positions"),
                    (Motion::Window, "Positions in window"),
                ],
            );
        } else {
            paragraph(
                &p,
                sx,
                y + 72.,
                sw,
                if ed.mouse == MouseInput::Buttons {
                    "Clicks replay wherever the pointer is."
                } else {
                    "Mouse actions are ignored."
                },
                MUTED,
            );
        }
        title(&p, sx, y + 130., "Recording delays", 15., WHITE);
        let mut mode = match ed.timing {
            Timing::Recorded => 0,
            Timing::Fixed(_) => 1,
            Timing::Instant => 2,
        };
        select(
            u,
            at(sx, y + 147., if mode == 1 { sw - 128. } else { sw }, 36.),
            "timing",
            &mut mode,
            &[(0, "As recorded"), (1, "Fixed"), (2, "No delays")],
        );
        if mode == 1 {
            if ed.fixed_ms == 0 && !matches!(ed.timing, Timing::Fixed(_)) {
                ed.fixed_ms = 100;
            }
            number(
                u,
                at(r.right() - 120., y + 147., 120., 36.),
                "fixed delay",
                &mut ed.fixed_ms,
                60000,
                " ms",
            );
        }
        ed.timing = match mode {
            1 => Timing::Fixed(ed.fixed_ms),
            2 => Timing::Instant,
            _ => Timing::Recorded,
        };
        title(&p, sx, y + 215., "Repeat", 15., WHITE);
        let mut times = u32::from(ed.item.repeat);
        if number(
            u,
            at(r.right() - 120., y + 198., 120., 35.),
            "repeat",
            &mut times,
            100,
            "×",
        ) {
            ed.item.repeat = times as u8;
        }
        p.hline(sx..=r.right(), y + 249., Stroke::new(1.0f32, LINE));
        title(&p, sx, y + 272., "Assignments", 16., WHITE);
        let trigger = (!ed.item.trigger.is_empty()).then_some(ed.item.trigger.as_str());
        let (start, clear) = assign(
            u,
            at(sx, y + 292., sw, 36.),
            "shortcut",
            trigger,
            "Set keyboard shortcut",
        );
        if start {
            listen = Some(Purpose::Shortcut);
        }
        if clear {
            ed.item.trigger.clear();
            self.modal_error.clear();
        }
        let (start, clear) = assign(
            u,
            at(sx, y + 337., sw, 36.),
            "device button",
            ed.item.binding.map(|b| b.label()).as_deref(),
            "Set device key or button",
        );
        if start {
            listen = Some(Purpose::Device);
        }
        if clear {
            ed.item.binding = None;
            self.modal_error.clear();
        }
        paragraph(
            &p,
            sx,
            y + 381.,
            sw,
            if self.resume_shortcuts {
                "Device inputs keep their normal action. Shortcuts resume after editing."
            } else {
                "Device inputs keep their normal action. Enable shortcuts after saving."
            },
            MUTED,
        );
        if let Some(purpose) = listen {
            self.modal_error.clear();
            if !self.snapshot_mode {
                u.memory_mut(|m| {
                    m.close_popup();
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
                match Recorder::start(purpose, stop_pixels(u.ctx())) {
                    Ok(rec) => {
                        ed.count = 0;
                        ed.capture = Some(rec);
                        u.ctx().request_repaint();
                    }
                    Err(error) => self.modal_error = error,
                }
            }
        }
        let hint = if ed.item.events.is_empty() {
            "Alt+Tab to your game during the 3-second countdown.".into()
        } else {
            let ms = ed.item.events.iter().map(Step::millis).sum::<u128>();
            let insertion = ed
                .selected
                .map_or(String::new(), |i| format!("  ·  Insert after {}", i + 1));
            format!(
                "{} events  ·  {:.2} s per run{insertion}",
                ed.item.events.len(),
                ms as f64 / 1000.
            )
        };
        label(&p, x, bottom + 21., &hint, 14., MUTED);
        if action(
            u,
            at(r.right() - 231., bottom, 94., 42.),
            "Cancel",
            false,
            true,
        ) {
            self.closing = true;
        }
        let editable = self.runtime.is_none() && self.assigned_macro.is_none() && !self.read_only;
        if action(
            u,
            at(r.right() - 125., bottom, 125., 42.),
            "Save macro",
            true,
            editable && !ed.item.events.is_empty(),
        ) {
            let mut prefs = self.prefs.clone();
            let mut entry = ed.item.clone();
            entry.name = entry.name.trim().to_owned();
            if entry.name.is_empty() {
                self.modal_error = "Give your macro a name.".into();
                return;
            }
            if prefs
                .macros
                .iter()
                .enumerate()
                .any(|(i, m)| Some(i) != index && m.name == entry.name)
            {
                self.modal_error = "Choose a unique macro name.".into();
                return;
            }
            if let Some(index) = index {
                let Some(existing) = prefs.macros.get_mut(index) else {
                    self.modal_error = "This macro is no longer available.".into();
                    return;
                };
                *existing = entry;
            } else {
                prefs.macros.push(entry);
            }
            if let Err(error) = macros::validate_definitions(&prefs.macros) {
                self.modal_error = error;
            } else if self.save(prefs) {
                self.closing = true;
            }
        }
    }

    pub(in crate::app) fn poll_macro_capture(&mut self, ctx: &Context) {
        if self.overlay.is_none()
            && std::mem::take(&mut self.resume_shortcuts)
            && self
                .prefs
                .macros
                .iter()
                .any(|m| m.binding.is_some() || !m.trigger.is_empty())
        {
            self.editor.capture = None;
            match macros::Shortcuts::start(&self.prefs.macros, ctx) {
                Ok(runtime) => self.runtime = Some(runtime),
                Err(e) => self.alert = Some(("Shortcuts paused".into(), e)),
            }
        }
        if !matches!(self.overlay, Some(Overlay::Macro(_))) {
            if self.editor.recording()
                || !self.editor.item.events.is_empty()
                || self.editor.undo.is_some()
            {
                self.editor = Default::default();
            }
            return;
        }
        let ed = &mut self.editor;
        let Some(session) = &ed.capture else {
            return;
        };
        let (count, result) = session.poll(stop_pixels(ctx), self.closing);
        ed.count = count;
        let Some(result) = result else {
            return;
        };
        let append = matches!(session.purpose, Purpose::Record(..));
        ed.capture = None;
        match result {
            ResultData::Events(events) => ed.insert(events, append),
            ResultData::Shortcut(s) => ed.item.trigger = s,
            ResultData::Device(binding) => ed.item.binding = Some(binding),
            ResultData::Error(error) => self.modal_error = error,
            ResultData::Cancel => {}
        }
        ctx.request_repaint();
    }
}
