use super::*;
use crate::model::Scene;
use crate::storage::SceneSet;
use std::{collections::BTreeSet, sync::Arc};
mod controls;
mod diagram;
mod layers;
mod preview;
mod scenes;
mod zones;

const SEA: [[u8; 3]; 3] = [[92, 255, 200], [101, 205, 250], [176, 144, 255]];
const BASIC: u16 = 0x0c02;
const SLOTS: [(u16, Kind, &str); 7] = [
    (0x228, Kind::Keyboard, "BlackWidow Elite"),
    (0xab, Kind::Mouse, "Basilisk V3 Pro"),
    (0xa4, Kind::Dock, "Mouse Dock Pro"),
    (0xc04, Kind::Mat, "Firefly V2"),
    (BASIC, Kind::Mat, "Goliathus"),
    (0xf08, Kind::Dock, "Base Station"),
    (0x56f, Kind::Audio, "Seiren V3"),
];
fn slot_label(d: &Device) -> &str {
    if d.kind == Kind::Keyboard {
        return name(d);
    }
    match d.pid {
        0x007e => "Mouse Dock",
        0x00f1 => "Mouse Dock V2 Pro",
        _ => SLOTS[slot(d)].2,
    }
}
fn slot(d: &Device) -> usize {
    if d.kind == Kind::Keyboard {
        return 0;
    }
    if matches!(d.pid, 0x007e | 0x00f1) {
        return 2;
    }
    SLOTS
        .iter()
        .position(|&(pid, _, _)| pid == d.pid || (pid == 0xab && d.basilisk()))
        .unwrap()
}
fn basic_board(d: &Device) -> bool {
    d.kind == Kind::Keyboard && !crate::hardware::keyboard_matrix(d.pid) && !d.effects.is_empty()
}
fn whole_device(d: &Device) -> bool {
    basic_board(d) || crate::hardware::wave::single_zone(d)
}
pub(super) fn supported(d: &Device) -> bool {
    !d.waiting && (d.led_count() > 0 || (whole_device(d) && !d.effects.is_empty()))
}

fn indices(d: &Device) -> impl Iterator<Item = usize> + '_ {
    (0..d.led_count().max(1)).filter(move |&led| crate::hardware::has_matrix_slot(d.pid, led))
}

fn zone_name(d: &Device, leds: &[usize]) -> String {
    if leds.is_empty() {
        return "Select zones".into();
    }
    if basic_board(d) {
        return "Whole keyboard".into();
    }
    if d.pid == 0x007e {
        return "Whole dock".into();
    }
    if d.pid == BASIC {
        return "Whole mat".into();
    }
    if leds.len() == indices(d).count() {
        return match slot(d) {
            0 if d.matrix_keyboard() => "All keys",
            0 if d.led_count() == 1 => "Whole keyboard",
            2 | 3 | 5 => "Light ring",
            _ => "All zones",
        }
        .into();
    }
    if d.basilisk() && leds.len() == 11 && leds.iter().all(|l| *l >= 2) {
        return "Underglow".into();
    }
    if leds.len() > 1 {
        return format!(
            "{} {}",
            leds.len(),
            if d.matrix_keyboard() { "keys" } else { "zones" }
        );
    }
    let i = leds[0];
    if let Some(board) = crate::hardware::keymap::board(d.pid) {
        if board.macro_column() && i.is_multiple_of(22) {
            if d.pid == 0x028d && i == 0 {
                return "Dial".into();
            }
            return format!("M{}", 6 - i / 22);
        }
        if board.keypad() {
            return match i {
                19 => "Scroll wheel".into(),
                20 => "Key 20".into(),
                _ => format!("Key {:02}", i + 1),
            };
        }
        if !board.named_keys() {
            return if board.rows == 1 {
                format!("Zone {}", i + 1)
            } else {
                format!("Row {} · LED {}", i / board.cols + 1, i % board.cols + 1)
            };
        }
    }
    if d.matrix_keyboard()
        && let Some(t) = art::tiles().iter().find(|t| t.index == i)
    {
        return art::key_name(i, t.label);
    }
    if d.basilisk() {
        return match i {
            0 => "Scroll wheel".into(),
            1 => "Logo".into(),
            _ => format!("Underglow {}", i - 1),
        };
    }
    format!("LED {}", i + 1)
}

fn groups(d: &Device, scene: &Scene) -> Vec<(Brush, Vec<usize>)> {
    let mut groups: Vec<(Brush, Vec<usize>)> = vec![];
    for i in indices(d) {
        if i < scene.leds.len() {
            let b = *scene.top(i);
            match groups.iter_mut().find(|(s, _)| *s == b) {
                Some((_, list)) => list.push(i),
                None => groups.push((b, vec![i])),
            }
        }
    }
    groups.sort_by_key(|(_, list)| list.len());
    groups
}
pub(super) fn device_summary(p: &Painter, r: Rect, d: &Device, scene: &Scene, s: f32) {
    let groups = groups(d, scene);
    let font = (15. * s).max(12.);
    for (n, (b, leds)) in groups.iter().take(2).enumerate() {
        let y = r.top() + r.height() * (n as f32 + 0.5) / groups.len().min(2) as f32;
        if n == 1 && groups.len() > 2 {
            label(
                p,
                r.left(),
                y,
                &format!("{} more assignments", groups.len() - 1),
                font,
                MUTED,
            );
        } else {
            effect_glyph(p, pos2(r.left() + 9., y), b.effect, 16., ICE);
            title(
                p,
                r.left() + 26.,
                y,
                &shortened(p, &zone_name(d, leds), r.width() * 0.48 - 26., bold(font)),
                font,
                WHITE,
            );
            right(
                p,
                r.right(),
                y,
                &shortened(p, effect_name(b.effect), r.width() * 0.50, bold(font)),
                font,
                ACC,
            );
        }
    }
}

fn seed(d: &Device, draft: Option<&Draft>, example: bool) -> Scene {
    let n = d.led_count().max(1);
    let mut b = Brush::default();
    if example {
        b.gradient = Some(SEA);
        b.effect = if whole_device(d) {
            Effect::Static
        } else if matches!(d.pid, 0xa4 | 0xf1) {
            Effect::Tidal
        } else {
            Effect::Wave
        };
        b.width = 72;
        if matches!(d.pid, 0xa4 | 0xf1) {
            b.angle = 45
        }
        let mut leds = vec![b; n];
        if d.matrix_keyboard() {
            leds[68] = Brush {
                effect: Effect::AudioMeter,
                speed: 65,
                gradient: Some([[44, 125, 171], [44, 205, 199], SEA[0]]),
                ..b
            }
        }
        if d.basilisk() {
            leds[0] = Brush {
                effect: Effect::Ripple,
                width: 35,
                ..b
            }
        }
        return Scene {
            layers: vec![],
            name: "Night shift".into(),
            leds,
        };
    }
    if let Some(s) = draft {
        let v = s.value();
        if let Some(scene) = v.studio
            && scene.valid(d)
        {
            return (*scene).clone();
        }
        if let Some(Change::Keys(colors)) = s.latest("Lighting")
            && colors.len() == n
        {
            return Scene {
                layers: vec![],
                name: String::new(),
                leds: colors
                    .iter()
                    .map(|color| Brush { color: *color, ..b })
                    .collect(),
            };
        }
        if let Some((e, color)) = v.light {
            b.effect = e;
            if e.colored() {
                b.color = color
            }
            if let Some(speed) = v.effect_speed {
                b.speed = speed;
            }
            if e == Effect::Wave {
                b.speed = v
                    .timed_wave
                    .or_else(|| s.saved_pace())
                    .unwrap_or(WAVE_DEFAULT)
                    .clamp(20, 100);
            }
        }
    }
    let mut leds = vec![
        Brush {
            effect: Effect::Off,
            ..Default::default()
        };
        n
    ];
    for i in indices(d) {
        leds[i] = b;
    }
    Scene {
        layers: vec![],
        name: String::new(),
        leds,
    }
}

#[derive(Default, Clone)]
struct Work {
    set: SceneSet,
    included: BTreeSet<String>,
    dirty: bool,
}
impl Work {
    fn loaded(set: SceneSet) -> Self {
        Self {
            included: set.devices.keys().cloned().collect(),
            set,
            dirty: false,
        }
    }
    fn export(&self, name: &str) -> SceneSet {
        let mut set = self.set.clone();
        set.name = name.trim().to_owned();
        set.devices.retain(|key, _| self.included.contains(key));
        for scene in set.devices.values_mut() {
            Arc::make_mut(scene).name.clone_from(&set.name)
        }
        set
    }
}

type Selection = BTreeMap<String, Vec<usize>>;
impl Editor {
    pub(super) fn unsaved(&self) -> bool {
        self.work.dirty
    }
}

#[derive(Default)]
pub(super) struct Editor {
    work: Work,
    undo: Vec<Work>,
    redo: Vec<Work>,
    selection: Selection,
    initialized: bool,
    focus: Option<String>,
    assignments_open: bool,
    drag: Option<Selection>,
    pointer_edit: bool,
    active_layer: BTreeMap<String, usize>,
    stack: layers::Stack,
    playback: preview::Playback,
    clipboard: Option<Brush>,
    delete: Option<usize>,
    demo: bool,
}
impl Editor {
    fn checkpoint(&mut self) {
        if self.undo.len() >= 48 {
            self.undo.remove(0);
        }
        self.undo.push(self.work.clone());
        self.redo.clear();
    }
    fn replace(&mut self, work: Work) {
        self.checkpoint();
        self.stack = Default::default();
        self.assignments_open = false;
        self.work = work;
        self.active_layer.clear();
    }
    fn undo(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(w) = from.pop() {
            self.stack = Default::default();
            self.active_layer.clear();
            to.push(std::mem::replace(&mut self.work, w));
        }
    }
    fn select(&mut self, d: &Device, leds: Vec<usize>) {
        self.stack = Default::default();
        self.initialized = true;
        self.assignments_open = false;
        self.active_layer.clear();
        if let Some(index) = self.work.set.devices.get(&d.key).and_then(|scene| {
            scene
                .layers
                .iter()
                .rposition(|layer| !layer.hidden && layers::mask_matches(layer, &leds))
        }) {
            self.active_layer.insert(d.key.clone(), index);
            self.stack.reveal = true;
        }
        self.selection = Selection::from([(d.key.clone(), leds)]);
        if self.focus.is_some() {
            self.focus = Some(d.key.clone())
        }
    }
    fn select_all(&mut self, devs: &[Device]) {
        if let Some(key) = &self.focus {
            if let Some(d) = devs.iter().find(|d| &d.key == key) {
                self.select(d, indices(d).collect());
            }
        } else {
            self.stack = Default::default();
            self.active_layer.clear();
            self.selection = devs
                .iter()
                .map(|d| (d.key.clone(), indices(d).collect()))
                .collect();
        }
    }
    fn select_all_shortcut(&mut self, u: &Ui, devs: &[Device]) {
        if u.is_enabled()
            && !self.assignments_open
            && !u.memory(|m| m.any_popup_open())
            && u.input_mut(|i| {
                i.focused
                    && !i.pointer.primary_down()
                    && !i.modifiers.alt
                    && !i.modifiers.shift
                    && i.consume_key(Modifiers::CTRL, Key::A)
            })
        {
            self.select_all(devs);
        }
    }
    fn focus_device(&mut self, d: &Device) {
        self.drag = None;
        self.assignments_open = false;
        self.stack = Default::default();
        if self.selection.get(&d.key).is_none_or(Vec::is_empty) {
            self.select(d, indices(d).collect());
        } else {
            self.selection.retain(|key, _| key == &d.key);
            self.active_layer.retain(|key, _| key == &d.key);
        }
        self.focus = Some(d.key.clone());
        self.initialized = true;
    }
    fn sync_view(&mut self, devs: &[Device], preferred: &str) {
        self.selection
            .retain(|key, _| devs.iter().any(|d| d.key == *key));
        if self.initialized
            && self
                .focus
                .as_ref()
                .is_none_or(|key| devs.iter().any(|d| d.key == *key))
        {
            return;
        }
        // Keep an explicit Desk view until the user leaves Studio. If a focused
        // device goes to sleep, keep Focus usable on the remaining devices.
        if let Some(d) = devs
            .iter()
            .find(|d| d.key == preferred)
            .or_else(|| devs.iter().find(|d| self.selection.contains_key(&d.key)))
            .or_else(|| devs.first())
        {
            self.focus_device(d);
        } else {
            self.focus = None;
            self.initialized = false;
        }
    }
    fn brush(&self) -> Option<(Brush, bool)> {
        let mut all = self.selection.iter().flat_map(|(key, leds)| {
            let scene = self.work.set.devices.get(key);
            let layer = self.active_index(key);
            leds.iter().filter_map(move |i| {
                let s = scene?;
                Some(if let Some(index) = layer {
                    s.layers[index].brush
                } else {
                    *s.leds.get(*i)?
                })
            })
        });
        let first = all.next()?;
        Some((first, all.any(|b| b != first)))
    }
    fn paint(&mut self, b: Brush, held: bool) {
        self.edit_brushes(held, |brush| *brush = b);
    }
    fn edit_brushes(&mut self, held: bool, edit: impl Fn(&mut Brush)) {
        if !self.pointer_edit {
            self.checkpoint();
        }
        self.pointer_edit = held;
        for (key, list) in &self.selection {
            if let Some(scene) = self.work.set.devices.get_mut(key) {
                let scene = Arc::make_mut(scene);
                if let Some(&i) = self.active_layer.get(key)
                    && let Some(layer) = scene
                        .layers
                        .get_mut(i)
                        .filter(|l| layers::mask_matches(l, list))
                {
                    let previous = layer.brush.effect;
                    edit(&mut layer.brush);
                    if previous != layer.brush.effect
                        && layer.blend == layers::default_blend(previous)
                    {
                        layer.blend = layers::default_blend(layer.brush.effect);
                    }
                } else {
                    for &i in list {
                        if let Some(brush) = scene.leds.get_mut(i) {
                            edit(brush);
                        }
                    }
                }
                self.work.included.insert(key.clone());
            }
        }
        self.work.dirty = true;
    }
}

fn command(d: &Device, scene: &Arc<Scene>) -> Option<Change> {
    if !supported(d) {
        return None;
    }
    let op = if basic_board(d) {
        if scene.leds.len() != 1 || !scene.layers.is_empty() {
            return None;
        }
        let b = scene.leds[0];
        if b.effect == Effect::Wave {
            Change::RainbowWave(b.speed)
        } else {
            Change::Light(b.effect, b.color)
        }
    } else if crate::hardware::wave::single_zone(d)
        && scene.leds.len() == 1
        && scene.layers.is_empty()
    {
        let b = scene.leds[0];
        if b.speed != 50 && crate::hardware::wave::adjustable(d, b.effect) {
            Change::PacedEffect(b.effect, b.color, b.speed)
        } else {
            Change::Light(b.effect, b.color)
        }
    } else {
        Change::Studio(scene.clone())
    };
    service::valid(d, &op).then_some(op)
}

pub(super) fn demo_devices() -> Vec<Device> {
    SLOTS
        .iter()
        .map(|&(pid, kind, label)| {
            #[cfg(feature = "visual-fixtures")]
            if pid == 0x228
                && let Some(keyboard) = std::env::args()
                    .find_map(|a| {
                        u16::from_str_radix(a.strip_prefix("--studio-keyboard=")?, 16).ok()
                    })
                    .and_then(crate::hardware::preview_device)
                    .filter(|d| d.kind == Kind::Keyboard && supported(d))
            {
                return keyboard;
            }
            #[cfg(feature = "visual-fixtures")]
            if pid == 0xa4
                && let Some(dock) = std::env::args()
                    .find_map(|a| u16::from_str_radix(a.strip_prefix("--studio-dock=")?, 16).ok())
                    .filter(|p| matches!(p, 0x007e | 0x00f1))
                    .and_then(crate::hardware::preview_device)
            {
                return dock;
            }
            Device {
                key: format!("preview-{pid}"),
                name: label.into(),
                kind,
                pid,
                effects: if pid == BASIC {
                    vec![
                        Effect::Spectrum,
                        Effect::Static,
                        Effect::Breathing,
                        Effect::Off,
                    ]
                } else {
                    vec![
                        Effect::Wave,
                        Effect::Spectrum,
                        Effect::Static,
                        Effect::Breathing,
                        Effect::Off,
                    ]
                },
                ..Default::default()
            }
        })
        .collect()
}
fn example(devs: &[Device]) -> Work {
    Work::loaded(SceneSet {
        name: "Night shift".into(),
        devices: devs
            .iter()
            .map(|d| (d.key.clone(), seed(d, None, true).into()))
            .collect(),
    })
}

impl App {
    pub(super) fn enter_studio(&mut self) {
        let devs = self.studio_devices();
        self.studio.initialized = false;
        self.studio.sync_view(
            &devs,
            if self.page == Page::Devices {
                &self.device
            } else {
                ""
            },
        );
    }
    pub(super) fn studio_snapshot(&mut self, ctx: &Context) {
        if self.capture.is_none() || self.studio.demo {
            return;
        }
        let focus = std::env::args().any(|a| a == "--studio-focus");
        if !focus && !std::env::args().any(|a| a == "--studio") {
            return;
        }
        self.page = Page::Studio;
        let devices = demo_devices();
        self.studio.demo = true;
        self.studio.work = example(&devices);
        #[cfg(feature = "visual-fixtures")]
        if std::env::args().any(|a| a == "--studio-stopped") {
            self.studio.playback = preview::Playback::Stopped(0.37);
        }
        #[cfg(feature = "visual-fixtures")]
        if std::env::args().any(|a| a == "--studio-default") {
            return;
        }
        if std::env::args().any(|a| a == "--studio-rainbow") {
            for d in devices.iter().filter(|d| d.pid != BASIC) {
                let scene = self.studio.work.set.devices.get_mut(&d.key).unwrap();
                Arc::make_mut(scene).leds.fill(Brush {
                    effect: Effect::Wave,
                    speed: WAVE_DEFAULT,
                    ..Default::default()
                });
            }
        }
        #[cfg(feature = "visual-fixtures")]
        if std::env::args().any(|a| a == "--studio-seven") {
            self.studio.seven_snapshot(&devices[1]);
            if focus {
                self.studio.focus_device(&devices[1]);
                ctx.data_mut(|data| data.insert_temp(Id::new("preview layers"), true));
            }
            return;
        }
        #[cfg(feature = "visual-fixtures")]
        if std::env::args().any(|a| a == "--studio-layers") {
            self.studio.layers_snapshot(&devices[0], ctx);
            if focus {
                self.studio.focus = Some(devices[0].key.clone());
            }
            return;
        }
        if focus {
            let d = std::env::args()
                .find_map(|a| a.strip_prefix("--studio-device=")?.parse::<usize>().ok())
                .and_then(|index| devices.get(index))
                .unwrap_or(&devices[0]);
            self.studio.focus = Some(d.key.clone());
            self.studio
                .select(d, vec![if d.matrix_keyboard() { 68 } else { 0 }]);
        } else {
            self.studio.select(&devices[1], vec![0]);
            #[cfg(feature = "visual-fixtures")]
            {
                self.studio.assignments_open =
                    std::env::args().any(|a| a == "--studio-assignments");
            }
            if std::env::args().any(|a| a == "--studio-picker") {
                self.studio.paint(
                    Brush {
                        effect: Effect::Static,
                        color: [140, 36, 245],
                        ..Brush::default()
                    },
                    false,
                );
                ctx.data_mut(|d| d.insert_temp(Id::new("preview picker"), true));
            }
        }
    }
    pub(super) fn edit_in_studio(&mut self, d: &Device, draft: &Draft, ctx: &Context) {
        let scene = seed(d, Some(draft), false);
        let ed = &mut self.studio;
        if !scene.name.is_empty() && ed.work.set.name != scene.name {
            let mut work = self
                .prefs
                .scenes
                .iter()
                .find(|s| s.name == scene.name)
                .cloned()
                .map(Work::loaded)
                .unwrap_or_default();
            work.set.name = scene.name.clone();
            work.set.devices.insert(d.key.clone(), scene.into());
            work.included.insert(d.key.clone());
            ed.replace(work);
        } else if !ed.work.included.contains(&d.key) || !ed.work.dirty {
            ed.checkpoint();
            ed.work.included.insert(d.key.clone());
            ed.work.set.devices.insert(d.key.clone(), scene.into());
        }
        ed.focus = Some(d.key.clone());
        ed.select(d, indices(d).collect());
        self.page = Page::Studio;
        self.intro = ctx.input(|i| i.time);
    }
    fn studio_devices(&self) -> Vec<Device> {
        let mut devs = if self.studio.demo {
            demo_devices()
        } else {
            self.devices
                .iter()
                .filter(|d| supported(d))
                .cloned()
                .collect()
        };
        devs.sort_by_key(slot);
        devs
    }
    pub(super) fn studio_panel(&mut self, u: &mut Ui, body: Rect, now: f64) {
        let devs = self.studio_devices();
        let s = (body.width() / 1372.)
            .min(body.height() / 800.)
            .clamp(0.64, 1.15);
        let ed = &mut self.studio;
        if ed.work.set.name.is_empty() {
            ed.work.set.name = "My scene".into()
        }
        ed.sync_view(&devs, &self.device);
        let header = at(body.left(), body.top() + 4. * s, body.width(), 62. * s);
        self.studio_toolbar(u, header, s, !devs.is_empty());
        let r = Rect::from_min_max(
            pos2(body.left(), header.bottom() + 20. * s),
            body.max - vec2(0., 18. * s),
        );
        if devs.is_empty() {
            self.pane(u.painter(), r, 22.);
            center_text(
                u.painter(),
                r.center(),
                "Connect or wake a supported lighting device",
                18.,
                MUTED,
            );
            return;
        }
        let ed = &mut self.studio;
        for d in &devs {
            if ed
                .work
                .set
                .devices
                .get(&d.key)
                .is_none_or(|v| v.leds.len() != d.led_count().max(1))
            {
                let scene = seed(d, self.drafts.get(&d.key), false);
                ed.work.set.devices.insert(d.key.clone(), scene.into());
                ed.work.included.remove(&d.key);
            }
        }
        if self.overlay.is_none() {
            ed.select_all_shortcut(u, &devs);
        }
        let t = ed.preview_time(u, &devs, now, self.reduced);
        if ed.focus.is_some() {
            self.studio_focus(u, r, &devs, s, t);
        } else {
            self.studio_desk(u, r, &devs, s, t);
        }
        if !u.input(|i| i.pointer.primary_down()) {
            self.studio.pointer_edit = false
        }
    }
    fn studio_toolbar(&mut self, u: &Ui, r: Rect, s: f32, ready: bool) {
        let p = u.painter();
        let y = r.center().y;
        title(p, r.left(), y, "Lighting Studio", 31. * s, WHITE);
        let mut x = r.right();
        let mut next = |w: f32| {
            x -= w * s;
            let a = at(x, y - 23. * s, w * s, 46. * s);
            x -= 12. * s;
            a
        };
        let ed = &mut self.studio;
        let slot = next(170.);
        let status = self
            .batch
            .as_ref()
            .filter(|b| matches!(b.target, receipt::Target::Scene) && b.visible(u.ctx()));
        let issue = status.and_then(|b| b.show(u, slot, self.reduced));
        let apply = status.is_none()
            && action(
                u,
                slot,
                "Apply scene",
                true,
                ready && !self.busy && !ed.work.included.is_empty(),
            );
        let save = preview::save_button(u, next(132.), ready && !self.read_only);
        let shortcuts = self.overlay.is_none() && !u.memory(|m| m.any_popup_open());
        for (redo, code, key, tag) in [
            (true, 0xe7a6, Key::Y, "Redo"),
            (false, 0xe7a7, Key::Z, "Undo"),
        ] {
            let a = next(38.);
            if (if redo { &ed.redo } else { &ed.undo }).is_empty() {
                glyph(p, a.center(), code, 16., MUTED.gamma_multiply(0.40));
            } else if icon(u, a, tag, code)
                || shortcuts && u.input_mut(|i| i.consume_key(Modifiers::CTRL, key))
            {
                ed.undo(redo);
            }
        }
        let l = r.left() + 246. * s;
        p.vline(l, y - 16. * s..=y + 16. * s, Stroke::new(1.0_f32, LINE));
        let name = if ed.work.dirty {
            format!("{}  •", ed.work.set.name)
        } else {
            ed.work.set.name.clone()
        };
        let w = p
            .layout_no_wrap(name.clone(), bold(18. * s), WHITE)
            .size()
            .x
            + 54.;
        let a = at(l + 6., y - 22. * s, w.min(x - l - 6.), 44. * s);
        let (res, h, _) = hit(u, a, "scenes", "Open scenes");
        p.rect_filled(a, 10., WHITE.gamma_multiply(0.08 * h));
        title(
            p,
            a.left() + 10.,
            y,
            &shortened(p, &name, a.width() - 38., bold(18. * s)),
            18. * s,
            MUTED,
        );
        glyph(p, pos2(a.right() - 14., y), 0xe70d, 11., MUTED);
        if res.clicked() || save {
            self.entry = ed.work.set.name.clone();
            ed.delete = None;
            self.open(Overlay::Scenes, u.ctx());
        } else if let Some(panel) = issue {
            self.batch = None;
            self.open(panel, u.ctx());
        } else if apply {
            self.apply_scene();
        }
    }
}
fn center_text(p: &Painter, q: Pos2, text: &str, size: f32, col: C) {
    p.text(q, Align2::CENTER_CENTER, text, bold(size), col);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wired_blackwidow_v3_appears_in_studio_without_elite_media_zones() {
        let mut d = crate::hardware::preview_device(0x024e).unwrap();
        assert!(supported(&d));
        assert_eq!(slot(&d), 0);
        assert_eq!(slot_label(&d), "BlackWidow V3");
        let leds: Vec<_> = indices(&d).collect();
        assert!(leds.contains(&68) && leds.contains(&55));
        assert!(!leds.iter().any(|led| (18..=21).contains(led)));
        assert_eq!(leds.len() + 4, indices(&demo_devices()[0]).count());
        let scene = Arc::new(seed(&d, None, true));
        assert!(matches!(command(&d, &scene), Some(Change::Studio(_))));
        d.effects.clear();
        assert!(!supported(&d));
        assert!(command(&d, &scene).is_none());
    }

    #[test]
    fn every_mouse_dock_has_the_correct_studio_targets() {
        for (pid, count) in [(0x7e, 1), (0xa4, 8), (0xf1, 8)] {
            let mut d = crate::hardware::preview_device(pid).unwrap();
            if pid == 0xa4 {
                d = demo_devices()[2].clone();
            }
            assert!(supported(&d));
            assert_eq!(slot(&d), 2);
            assert_eq!(indices(&d).count(), count);
            let scene = Arc::new(seed(&d, None, true));
            assert!(scene.valid(&d));
            assert!(command(&d, &scene).is_some());
        }
    }

    #[test]
    fn studio_imports_saved_per_key_colors_without_a_separate_keyboard_tab() {
        let keys = &demo_devices()[0];
        let colors: Vec<_> = (0..keys.led_count()).map(|i| [i as u8, 128, 211]).collect();
        let mut draft = Draft::default();
        draft.edit(Change::Keys(colors.clone()));
        let scene = seed(keys, Some(&draft), false);
        assert_eq!(scene.leds.len(), 132);
        assert!(
            scene
                .leds
                .iter()
                .zip(colors)
                .all(|(led, rgb)| led.effect == Effect::Static && led.color == rgb)
        );
    }

    #[test]
    fn focus_opens_on_the_requested_device_and_respects_desk_until_reentry() {
        let devices = demo_devices();
        let mut ed = Editor::default();
        let mouse = &devices[1];
        ed.sync_view(&[], &mouse.key);
        ed.sync_view(&devices, &mouse.key);
        assert_eq!(ed.focus.as_ref(), Some(&mouse.key));
        assert_eq!(ed.selection[&mouse.key], indices(mouse).collect::<Vec<_>>());
        ed.select(mouse, vec![0]);
        ed.focus = None;
        ed.sync_view(&devices, &mouse.key);
        assert!(ed.focus.is_none());
        ed.focus_device(mouse);
        assert_eq!(ed.selection[&mouse.key], [0]);
        ed.sync_view(&devices[2..], &mouse.key);
        assert_eq!(ed.focus.as_ref(), Some(&devices[2].key));
        assert!(!ed.selection.contains_key(&mouse.key));
        ed.sync_view(&[], &mouse.key);
        ed.sync_view(&devices, &mouse.key);
        assert_eq!(ed.focus.as_ref(), Some(&mouse.key));
    }

    #[test]
    fn night_shift_targets_the_key_wheel_and_ring_with_a_whole_mat_fallback() {
        let devices = demo_devices();
        let set = example(&devices).set;
        let scene = |i: usize| &set.devices[&devices[i].key];
        assert_eq!(scene(0).leds[68].effect, Effect::AudioMeter);
        assert_eq!(scene(1).leds[0].effect, Effect::Ripple);
        assert_eq!(scene(2).leds[7].effect, Effect::Tidal);
        assert!(matches!(
            command(&devices[4], scene(4)),
            Some(Change::Light(Effect::Static, _))
        ));
        for (i, d) in devices.iter().enumerate() {
            assert!(command(d, scene(i)).is_some());
            assert!(command(d, &Arc::default()).is_none());
        }
        let mut waiting = devices[1].clone();
        waiting.waiting = true;
        assert!(command(&waiting, scene(1)).is_none());
    }
    #[test]
    fn slider_edits_group_once_and_export_only_included_devices() {
        let devices = demo_devices();
        let mut ed = Editor {
            work: example(&devices),
            ..Default::default()
        };
        ed.work.included.clear();
        let keyboard = &devices[0];
        ed.select(keyboard, vec![68, 69]);
        let original = ed.work.set.clone();
        for speed in 45..=60 {
            ed.paint(
                Brush {
                    effect: Effect::Ripple,
                    speed,
                    ..Default::default()
                },
                true,
            );
        }
        assert_eq!(ed.undo.len(), 1);
        ed.undo(false);
        assert!(ed.work.set == original);
        ed.undo(true);
        let saved = ed.work.export("  Glow ");
        let reloaded: SceneSet =
            serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert!(saved == reloaded);
        assert_eq!(reloaded.devices.len(), 1);
        let scene = &reloaded.devices[&keyboard.key];
        assert_eq!(scene.name, "Glow");
        assert_eq!(scene.leds[69].speed, 60);
        assert_eq!(scene.leds[70], original.devices[&keyboard.key].leds[70]);
    }
    #[test]
    fn quick_lighting_only_replaces_one_devices_preview_until_apply() {
        let devs = demo_devices();
        let set = example(&devs).set;
        let mut s = Draft::default();
        s.live.studio = Some(set.devices[&devs[1].key].clone());
        s.edit(Change::Light(Effect::Static, [1, 2, 3]));
        assert!(s.value().studio.is_none());
        s.staged.clear();
        assert_eq!(
            s.value().studio.as_ref().unwrap(),
            &set.devices[&devs[1].key]
        );
        assert_eq!(
            set.devices[&devs[0].key].leds[68].effect,
            Effect::AudioMeter
        );
    }
}
