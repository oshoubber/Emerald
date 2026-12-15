//! Offscreen contact sheets for the GitHub gallery. Uses the shipping meshes,
//! shaders and camera, with no hardware discovery or user preferences.
use super::*;
use crate::graphics::{
    hologram::{Scene, View},
    products::Product,
};
use crate::hardware::preview_device;

const SHEETS: [(&str, [(u16, &str); 8]); 6] = [
    (
        "Keyboards",
        [
            (0x028d, "BlackWidow V4 Pro"),
            (0x0287, "BlackWidow V4"),
            (0x0228, "BlackWidow Elite"),
            (0x021e, "Ornata Chroma"),
            (0x0243, "Huntsman Tournament Edition"),
            (0x02a5, "BlackWidow V4 75%"),
            (0x0258, "BlackWidow V3 Mini"),
            (0x0257, "Huntsman Mini"),
        ],
    ),
    (
        "Mice & keypads",
        [
            (0x00ab, "Basilisk V3 Pro"),
            (0x00a7, "Naga V2 Pro"),
            (0x00c0, "Viper V3 Pro"),
            (0x00b6, "DeathAdder V3 Pro"),
            (0x00c7, "Pro Click V2 Vertical"),
            (0x0094, "Orochi V2"),
            (0x0020, "Abyssus 1800"),
            (0x0244, "Tartarus Pro"),
        ],
    ),
    (
        "Audio",
        [
            (0x0504, "Kraken 7.1 Chroma"),
            (0x0560, "Kraken Kitty V2"),
            (0, "BlackShark V2"),
            (0, "Barracuda X"),
            (0x056f, "Seiren V3 Chroma"),
            (0, "Seiren V3 Mini"),
            (0, "Seiren X"),
            (0, "Hammerhead"),
        ],
    ),
    (
        "Desk accessories",
        [
            (0x00a4, "Mouse Dock Pro"),
            (0x007e, "Mouse Dock"),
            (0x0f08, "Base Station Chroma"),
            (0x0f20, "Base Station V2"),
            (0x0c04, "Firefly V2"),
            (0x0c02, "Goliathus Extended"),
            (0x0f1d, "Mouse Bungee V3"),
            (0x0f26, "Charging Pad"),
        ],
    ),
    (
        "Displays, speakers & more",
        [
            (0x026a, "Book 13"),
            (0x0f12, "Raptor 27"),
            (0x0517, "Nommo Chroma"),
            (0, "Leviathan V2"),
            (0x0f17, "Tomahawk ATX"),
            (0x0f0d, "Laptop Stand"),
            (0x0f21, "Thunderbolt 4 Dock"),
            (0x00b3, "Accessory module"),
        ],
    ),
    (
        "Wolverine controllers",
        [
            (0x0a4c, "V3 Pro"),
            (0x0a45, "V3 Tournament Edition"),
            (0x0a2e, "V2 Chroma"),
            (0x0a29, "V2"),
            (0x0a14, "Ultimate"),
            (0x0a15, "Tournament Edition"),
            (0x0a57, "V3 Pro 8K PC · Rear"),
            (0x0a2e, "V2 Chroma · Rear"),
        ],
    ),
];

fn model(pid: u16, label: &str) -> Product {
    let d = match pid {
        0 => Device {
            name: label.into(),
            ..Device::default()
        },
        0x056f => Device {
            pid,
            kind: Kind::Audio,
            ..Device::default()
        },
        _ => preview_device(pid).expect("unknown fixture PID"),
    };
    Product::identify(&d)
}

impl App {
    pub(super) fn preview_sheet(&self, p: &Painter, r: Rect, now: f64) -> bool {
        let Some(index) =
            std::env::args().find_map(|a| a.strip_prefix("--sheet=")?.parse::<usize>().ok())
        else {
            return false;
        };
        let (heading, items) = SHEETS[index];
        // Avoid repeatedly streaming eight meshes while the window settles.
        if now - self.intro < 1.0 {
            return true;
        }
        let renderer = self
            .hologram
            .as_ref()
            .expect("preview renderer unavailable");
        let scale = (r.width() / 1280.).min(r.height() / 800.);
        let at_point = |x, y| r.min + vec2(x, y) * scale;
        p.rect_filled(r, 0., C::from_black_alpha(120));
        p.image(
            self.logo.id(),
            Rect::from_min_size(at_point(36., 35.), vec2(33., 33.) * scale),
            at(0., 0., 1., 1.),
            C::WHITE,
        );
        title(p, 79. * scale, 50. * scale, "Emerald", 23. * scale, WHITE);
        title(p, 195. * scale, 50. * scale, heading, 23. * scale, ACC);
        right(
            p,
            1244. * scale,
            50. * scale,
            &format!("Device gallery    0{} / 0{}", index + 1, SHEETS.len()),
            16. * scale,
            MUTED,
        );
        for (i, (pid, label)) in items.into_iter().enumerate() {
            let center = at_point(181. + 306. * (i % 4) as f32, 259. + 340. * (i / 4) as f32);
            let cell = Rect::from_center_size(center, vec2(290., 324.) * scale);
            p.rect_filled(cell, 24., C::from_rgba_unmultiplied(10, 21, 24, 198));
            border(p, cell, 24., WHITE.gamma_multiply(0.15));
            let model = model(pid, label);
            let mut view = View::hero(model);
            if label.ends_with("· Rear") {
                view.rotation[2] += std::f32::consts::PI;
                view.rotation[1] = -0.28;
            }
            let pos = center - vec2(0., 20.) * scale;
            glow(p, pos, 141. * scale, 120. * scale, ICE.gamma_multiply(0.16));
            view.zoom *= scale * if model.wide() { 0.46 } else { 0.69 };
            renderer.draw(
                p,
                Rect::from_center_size(pos, vec2(284., 252.) * scale),
                Scene {
                    model,
                    view,
                    still: false,
                    phase: 1.2,
                    indicator: None,
                    emphasis: (0, 0.),
                },
            );
            p.text(
                center + vec2(0., 124.) * scale,
                Align2::CENTER_CENTER,
                label,
                bold(16. * scale),
                WHITE,
            );
        }
        true
    }
}

#[test]
fn gallery_contains_every_preview_once() {
    let models: Vec<_> = SHEETS
        .into_iter()
        .flat_map(|(_, items)| items)
        .filter(|(_, name)| !name.ends_with("· Rear"))
        .map(|(pid, name)| model(pid, name))
        .collect();
    let expected = Product::samples();
    assert_eq!(models.len(), expected.len());
    for preview in expected {
        assert!(models.contains(&preview), "{preview:?} missing");
    }
}
