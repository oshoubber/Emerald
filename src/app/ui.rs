use egui::*;
pub type C = Color32;
pub use crate::graphics::palette::*;

pub fn effect_glyph(p: &Painter, center: Pos2, e: crate::model::Effect, size: f32, ink: C) {
    use crate::model::Effect::*;
    let stroke = Stroke::new(size / 11., ink);
    let at = |x: f32, y: f32| center + vec2(x, y) * (size / 16.);
    match e {
        Ripple | Radiate => {
            p.circle_filled(center, size * 0.07, ink);
            p.circle_stroke(center, size * 0.24, stroke);
            if e == Ripple {
                p.circle_stroke(center, size * 0.46, stroke);
            } else {
                for i in 0..8 {
                    let d = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4) * size;
                    p.line_segment([center + d * 0.34, center + d * 0.49], stroke);
                }
            }
        }
        AudioMeter => {
            for (i, h) in [2., 5., 7., 4., 2.].into_iter().enumerate() {
                let x = (i as f32 - 2.) * 3.;
                p.line_segment([at(x, -h), at(x, h)], stroke);
            }
        }
        Tidal => {
            for y in [-3., 2.] {
                let points = (0..=20)
                    .map(|i| {
                        let t = i as f32 / 20.;
                        at(
                            (t - 0.5) * 15.,
                            y + 1.75 * (t * std::f32::consts::TAU).sin(),
                        )
                    })
                    .collect();
                p.add(Shape::line(points, stroke));
            }
        }
        Fire => {
            let points = [
                (-1., -7.),
                (2., -4.),
                (2., -1.),
                (4., -3.),
                (5.5, 0.),
                (5.5, 3.),
                (4., 5.5),
                (2., 7.),
                (-2., 7.),
                (-4.5, 5.),
                (-5.5, 2.5),
                (-5., 0.),
                (-2., -3.),
            ]
            .map(|(x, y)| at(x, y));
            p.add(Shape::closed_line(points.to_vec(), stroke));
        }
        _ => glyph(
            p,
            center,
            match e {
                Wave => 0xe781,
                Spectrum => 0xe790,
                Breathing => 0xe9d9,
                Static => 0xe706,
                Off => 0xe7e8,
                Starlight => 0xe734,
                Reactive => 0xe945,
                Wheel => 0xe7ad,
                Ambient => 0xe7f4,
                _ => unreachable!(),
            },
            size,
            ink,
        ),
    }
}
pub fn rgb(a: [u8; 3]) -> C {
    C::from_rgb(a[0], a[1], a[2])
}
pub fn mix(a: C, b: C, t: f32) -> C {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    C::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}
pub fn at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
// FontData::from_owned causes a second copy for the rasterizer, including
// on DPI changes. All contexts can borrow these immutable system fonts.
fn system_fonts() -> &'static [Option<Vec<u8>>; 3] {
    static DATA: std::sync::OnceLock<[Option<Vec<u8>>; 3]> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        ["segoeui.ttf", "seguisb.ttf", "segmdl2.ttf"]
            .map(|file| std::fs::read(format!("{dir}/Fonts/{file}")).ok())
    })
}

pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (key, data) in ["base", "bold", "icons"].into_iter().zip(system_fonts()) {
        let family = if key == "base" {
            FontFamily::Proportional
        } else {
            FontFamily::Name(key.into())
        };
        let f = fonts
            .families
            .get(&FontFamily::Proportional)
            .unwrap()
            .clone();
        fonts.families.entry(family.clone()).or_insert(f);
        if let Some(data) = data {
            fonts
                .font_data
                .insert(key.into(), FontData::from_static(data).into());
            fonts
                .families
                .get_mut(&family)
                .unwrap()
                .insert(0, key.into());
        }
    }
    ctx.set_fonts(fonts);
    ctx.options_mut(|o| o.preload_font_glyphs = false);
    let mut s = (*ctx.style()).clone();
    s.visuals = Visuals::dark();
    s.visuals.selection.bg_fill = PINE;
    s.visuals.selection.stroke = Stroke::new(1.0f32, ACC);
    s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0f32, MINT);
    s.visuals.window_fill = c(0x13201f);
    for (style, fill, edge) in [
        (&mut s.visuals.widgets.inactive, c(0x182926), c(0x3c5752)),
        (&mut s.visuals.widgets.hovered, c(0x23413b), MINT),
        (&mut s.visuals.widgets.active, c(0x285348), ACC),
        (&mut s.visuals.widgets.open, c(0x203c36), MINT),
    ] {
        style.bg_fill = fill;
        style.weak_bg_fill = fill;
        style.bg_stroke = Stroke::new(1.0f32, edge);
        style.corner_radius = 7.into();
    }
    s.spacing.button_padding.x = 9.;
    s.visuals.window_corner_radius = 12.into();
    s.visuals.window_stroke = Stroke::new(1.0f32, c(0x486459));
    s.spacing.tooltip_width = 310.;
    s.interaction.tooltip_delay = 0.44;
    s.visuals.override_text_color = Some(WHITE);
    ctx.set_style(s);
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn label(p: &Painter, x: f32, y: f32, text: &str, size: f32, color: C) {
    p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(size),
        color,
    );
}
pub fn title(p: &Painter, x: f32, y: f32, text: &str, size: f32, color: C) {
    p.text(pos2(x, y), Align2::LEFT_CENTER, text, bold(size), color);
}
pub fn right(p: &Painter, x: f32, y: f32, text: &str, size: f32, color: C) {
    p.text(pos2(x, y), Align2::RIGHT_CENTER, text, bold(size), color);
}
pub fn paragraph(p: &Painter, x: f32, y: f32, w: f32, s: &str, color: C) -> f32 {
    let galley = p.layout(s.into(), FontId::proportional(14.), color, w);
    let h = galley.size().y;
    p.galley(pos2(x, y), galley, color);
    h
}
pub fn glow(p: &Painter, pt: Pos2, w: f32, h: f32, color: C) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(pt, color);
    for i in 0..=40 {
        let a = i as f32 * std::f32::consts::TAU / 40.;
        mesh.colored_vertex(pt + vec2(a.cos() * w, a.sin() * h), C::TRANSPARENT);
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    p.add(Shape::mesh(mesh));
}
pub fn border(p: &Painter, r: Rect, k: f32, color: C) {
    p.rect_stroke(r, k, Stroke::new(1.0f32, color), StrokeKind::Inside);
}
/// Rim reflections and a transient spot that keeps its last position on exit.
pub fn glass(p: &Painter, r: Rect, k: f32, focus: f32, over: f32, shade: C) {
    let base = mix(mix(shade, c(0x141c19), 0.65), PINE, focus * 0.78);
    p.rect_filled(r, k, mix(base, c(0x38534f), over * 0.3));
    border(
        p,
        r,
        k,
        mix(LINE, ACC, (over * 0.45 + focus * 0.32).min(0.84)),
    );
    let f = (r.width() * 0.49 - k).max(2.);
    glow(
        p,
        r.center_top() + vec2(0., 0.6),
        f,
        1.,
        WHITE.gamma_multiply(0.18 + over * 0.4),
    );
    glow(
        p,
        r.center_bottom() - vec2(0., 0.6),
        f,
        1.,
        ACC.gamma_multiply(0.04 + focus * 0.55),
    );
}
pub fn anim(u: &Ui, id: Id, v: bool) -> f32 {
    let t = u
        .ctx()
        .animate_bool_with_time(id, v, u.style().animation_time);
    t * t * (3. - 2. * t)
}
pub fn hit(u: &Ui, r: Rect, key: impl std::hash::Hash, name: &str) -> (Response, f32, f32) {
    let a = u
        .interact(r, u.id().with(key), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    a.widget_info(|| WidgetInfo::labeled(WidgetType::Button, u.is_enabled(), name));
    let h = anim(u, a.id.with(1), a.hovered() || a.has_focus());
    let press = anim(u, a.id.with(2), a.is_pointer_button_down_on());
    (a, h, press)
}
pub fn glyph(p: &Painter, q: Pos2, code: u32, s: f32, col: C) {
    if let Some(g) = char::from_u32(code) {
        p.text(
            q,
            Align2::CENTER_CENTER,
            g,
            FontId::new(s, FontFamily::Name("icons".into())),
            col,
        );
    }
}
/// Device symbols sit directly on the shared glass rail.
pub fn rail_icon(
    p: &Painter,
    center: Pos2,
    size: f32,
    code: u32,
    selected: f32,
    hover: f32,
    pressed: f32,
) {
    let s = size / 38.;
    let pt = center + vec2(0., (-1.6 * hover + 1.8 * pressed) * s);
    let r = Rect::from_center_size(center, vec2(54., 55.) * s);
    let alpha = 0.20 * selected + (0.11 - 0.06 * selected) * hover;
    p.rect_filled(r, 18. * s, MINT.gamma_multiply(alpha));
    let ink = mix(WHITE, ACC, selected.max(hover * 0.45));
    let scale = s * (1. + hover * 0.05 - pressed * 0.08);
    device_glyph(p, pt, code, 20. * scale, ink);
}

// Outside Unicode so these custom symbols cannot collide with a font glyph.
pub const MAT_WIDE: u32 = 0x110000;
pub const MAT_STANDARD: u32 = 0x110001;
pub const DOCK: u32 = 0x110002;
pub const STAND: u32 = 0x110003;

// Use the same font, pixel rounding, outline and coverage as epaint. A
// 250px symbol in a 16K-wide text atlas forces an entire row to grow that
// tall. With its own texture the CPU bitmap goes away after the upload.
fn symbol_mask(ch: char, pixels: f32) -> Option<epaint::FontImage> {
    use ab_glyph::Font as _;
    let font = ab_glyph::FontRef::try_from_slice(system_fonts()[2].as_ref()?).ok()?;
    let id = font.glyph_id(ch);
    if id.0 == 0 {
        return None;
    }
    let scale = (pixels * (font.height_unscaled() / font.units_per_em()?)).round();
    let outline = font.outline_glyph(id.with_scale(scale))?;
    let bounds = outline.px_bounds();
    let mut image = epaint::FontImage::new([bounds.width() as usize, bounds.height() as usize]);
    outline.draw(|x, y, coverage| {
        image[(x as usize, y as usize)] = coverage.max(0.);
    });
    Some(image)
}

struct Symbol {
    pixels: f32,
    texture: TextureHandle,
    size: Vec2,
}

fn large_symbol(ctx: &Context, ch: char, pixels: f32) -> Option<std::sync::Arc<Symbol>> {
    // One current resolution per device type, shared by the shadow and
    // foreground. Window resizes replace old versions instead of adding rows.
    let key = Id::new(("device-symbol", ch));
    if let Some(cached) = ctx.data(|d| d.get_temp::<std::sync::Arc<Symbol>>(key))
        && cached.pixels == pixels
    {
        return Some(cached);
    }
    let image = symbol_mask(ch, pixels)?;
    let size = vec2(image.width() as f32, image.height() as f32);
    let texture = ctx.load_texture(
        "device symbol",
        epaint::ImageData::Font(image),
        TextureOptions::LINEAR,
    );
    let symbol = std::sync::Arc::new(Symbol {
        pixels,
        texture,
        size,
    });
    ctx.data_mut(|d| d.insert_temp(key, symbol.clone()));
    Some(symbol)
}

#[test]
fn compact_symbols_match_text_raster_without_growing_the_atlas() {
    let ctx = Context::default();
    setup(&ctx);
    ctx.begin_pass(RawInput {
        max_texture_side: Some(2048),
        ..Default::default()
    });
    let before = ctx.fonts(|f| f.font_image_size());
    for code in [0xe765, 0xe962, 0xe720, 0xe88e] {
        let ch = char::from_u32(code).unwrap();
        let icon = large_symbol(&ctx, ch, 270.).unwrap();
        assert!(std::sync::Arc::ptr_eq(
            &icon,
            &large_symbol(&ctx, ch, 270.).unwrap()
        ));
    }
    assert_eq!(ctx.fonts(|f| f.font_image_size()), before);
    for code in [0xe765, 0xe962, 0xe720, 0xe88e] {
        let ch = char::from_u32(code).unwrap();
        for pixels in [216., 270., 324., 432.] {
            let mask = symbol_mask(ch, pixels).unwrap();
            ctx.fonts(|f| {
                let font = FontId::new(pixels, FontFamily::Name("icons".into()));
                let galley = f.layout_no_wrap(ch.to_string(), font, C::WHITE);
                let uv = &galley.rows[0].glyphs[0].uv_rect;
                let [x, y] = uv.min.map(usize::from);
                assert_eq!(mask.size, [uv.max[0] as usize - x, uv.max[1] as usize - y]);
                let atlas = f.texture_atlas();
                let guard = atlas.lock();
                let original = guard.image();
                for (row, data) in mask.pixels.chunks_exact(mask.width()).enumerate() {
                    let offset = (row + y) * original.width() + x;
                    assert_eq!(data, &original.pixels[offset..offset + mask.width()]);
                }
            });
        }
    }
    let _ = ctx.end_pass();
}

/// Single device symbol for both rail and center, including the custom mats.
pub fn device_glyph(p: &Painter, pt: Pos2, code: u32, size: f32, ink: C) {
    if code == DOCK || code == STAND {
        crate::graphics::dock_icons::dock(p, pt, size, ink, code == STAND);
    } else if code == MAT_WIDE || code == MAT_STANDARD {
        let scale = size / 20.;
        let w = if code == MAT_WIDE { 23. } else { 17.5 };
        let r = Rect::from_center_size(pt, vec2(w, 15.) * scale);
        p.rect_stroke(
            r,
            4. * scale,
            Stroke::new(1.65 * scale, ink),
            StrokeKind::Inside,
        );
        p.circle_filled(r.right_top() + vec2(-5., 4.) * scale, 0.95 * scale, ink);
    } else if let Some(ch) = char::from_u32(code) {
        let ppp = p.pixels_per_point();
        if size >= 64.
            && let Some(symbol) = large_symbol(p.ctx(), ch, (size * ppp).min(1536.))
        {
            let origin = (pt * ppp - symbol.size * 0.5).round() / ppp;
            let rect = Rect::from_min_size(origin, symbol.size / ppp);
            p.image(
                symbol.texture.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                ink,
            );
            return;
        }
        let font = FontId::new(size, FontFamily::Name("icons".into()));
        let symbol = p.layout_no_wrap(ch.to_string(), font, ink);
        // Icon fonts have asymmetric side bearings, especially on the mouse.
        let origin = pt - symbol.mesh_bounds.center().to_vec2();
        p.galley(origin, symbol, ink);
    }
}
pub fn icon(u: &Ui, r: Rect, name: &str, code: u32) -> bool {
    let (a, h, d) = hit(u, r, name, name);
    let p = u.painter();
    p.rect_filled(r.shrink(d), 10, ACC.gamma_multiply(h * 0.13));
    glyph(p, r.center(), code, 16. - d * 1.5, mix(MUTED, ACC, h));
    a.on_hover_text(name).clicked()
}
pub fn action(u: &Ui, r: Rect, name: &str, primary: bool, enabled: bool) -> bool {
    let p = u.painter();
    let (click, h, d) = if enabled {
        let (a, h, d) = hit(u, r, name, name);
        (a.clicked(), h, d)
    } else {
        (false, 0., 0.)
    };
    let r = r.shrink(d * 1.7);
    let intensity = anim(u, u.id().with(("on", name)), enabled);
    let mut col = mix(c(0x758691), WHITE, intensity);
    if primary {
        // Light follows the entire rounded perimeter, even on wide buttons.
        // Paint behind the opaque face to keep label contrast constant.
        let light = intensity * (0.27 + 0.73 * h) * (1. - 0.45 * d);
        if light > 0.001 {
            for (blur, strength) in [(28., 0.32), (10., 0.36)] {
                p.add(
                    egui::epaint::RectShape::filled(r, 12, ACC.gamma_multiply(strength * light))
                        .with_blur_width(blur),
                );
            }
        }
        p.rect_filled(r, 12, mix(c(0x141d20), c(0x080f10), intensity));
        let rim = mix(ACC, MINT, h);
        p.rect_stroke(
            r,
            12,
            Stroke::new(1.35_f32, mix(LINE, rim, intensity)),
            StrokeKind::Inside,
        );
        col = mix(col, MINT, intensity);
    } else {
        glass(p, r, 12., 0., h, c(0x1b252d));
    }
    p.text(r.center(), Align2::CENTER_CENTER, name, bold(14.), col);
    click
}
pub fn nav(u: &Ui, r: Rect, name: &str, code: u32, selected: bool) -> bool {
    let (a, h, d) = hit(u, r, ("tab", name), name);
    let t = anim(u, a.id.with(0), selected);
    let p = u.painter();
    let r = r.shrink(d);
    let radius = if r.top() < 75. { 20 } else { 10 };
    p.rect_filled(r, radius, WHITE.gamma_multiply(0.07 * h));
    let accent = match name {
        "Profiles" => ICE,
        "Macros" => SKY,
        "Lighting" => MINT,
        _ => ACC,
    };
    let col = mix(WHITE, accent, t.max(h));
    let f = bold(15.);
    let len = p.layout_no_wrap(name.into(), f.clone(), col).size().x;
    let mid = r.center();
    glyph(p, mid - vec2(len / 2. + 4., 0.), code, 15. + h, col);
    p.text(
        mid + vec2(12., 0.),
        Align2::CENTER_CENTER,
        name,
        f,
        mix(MUTED, WHITE, t.max(h)),
    );
    a.clicked()
}
pub fn toggle(u: &Ui, r: Rect, name: &str, on: bool) -> bool {
    let (a, h, d) = hit(u, r, ("switch", name), name);
    let p = u.painter();
    let t = anim(u, a.id.with(0), on);
    let track = Rect::from_center_size(r.center(), vec2(42., 24.));
    p.rect_filled(track, 24, mix(c(0x34444d), ACC, t));
    border(p, track, 16., mix(c(0x4b5e67), ACC, t.max(h)));
    let pos = track.center() + vec2(-9. + 18. * t, 0.);
    glow(p, pos, 20., 20., ACC.gamma_multiply(h * 0.23));
    p.circle_filled(pos, 8. + h - d, mix(WHITE, c(0x09392a), t));
    a.clicked()
}
pub fn slider(
    u: &Ui,
    r: Rect,
    name: &str,
    v: &mut u16,
    range: std::ops::RangeInclusive<u16>,
    step: u16,
) -> bool {
    scaled_slider(u, r, name, v, range, step, None)
}

// Interpolate each half separately when a default must sit at the midpoint.
// The same scale drives drawing and pointer input. Keys always step in real units.
struct SliderScale {
    min: f32,
    mid: f32,
    max: f32,
}
impl SliderScale {
    fn fraction(&self, value: f32) -> f32 {
        if value <= self.mid {
            0.5 * (value - self.min) / (self.mid - self.min)
        } else {
            0.5 + 0.5 * (value - self.mid) / (self.max - self.mid)
        }
    }
    fn value(&self, fraction: f32) -> f32 {
        if fraction <= 0.5 {
            self.min + 2. * fraction * (self.mid - self.min)
        } else {
            self.mid + (2. * fraction - 1.) * (self.max - self.mid)
        }
    }
}

#[test]
fn wave_slider_has_centered_default_and_roundtrips() {
    let scale = SliderScale {
        min: crate::model::WAVE_MIN as f32,
        mid: crate::model::WAVE_DEFAULT as f32,
        max: 100.,
    };
    assert_eq!(scale.fraction(75.), 0.5);
    assert_eq!(scale.value(0.), 20.);
    assert_eq!(scale.value(0.5), 75.);
    assert_eq!(scale.value(1.), 100.);
    for value in (20..=100).step_by(5) {
        assert_eq!(
            scale.value(scale.fraction(value as f32)).round() as i32,
            value
        );
    }
}

fn slider_step(value: u16, lo: u16, hi: u16, step: u16, increase: bool) -> u16 {
    // Preserve an off-grid hardware reading until edited. Move to the next
    // grid point in the requested direction, even from e.g. a 32% threshold.
    let remainder = value.saturating_sub(lo) % step;
    if increase {
        value.saturating_add(step - remainder).min(hi)
    } else {
        value
            .saturating_sub(if remainder == 0 { step } else { remainder })
            .max(lo)
    }
}

#[test]
fn low_power_threshold_moves_in_five_percent_steps() {
    for n in 5..=100 {
        let up = slider_step(n, 5, 100, 5, true);
        let down = slider_step(n, 5, 100, 5, false);
        assert_eq!((up % 5, down % 5), (0, 0));
        assert!(up >= n && up <= 100 && up - n <= 5);
        assert!(down <= n && down >= 5 && n - down <= 5);
    }
}

#[test]
fn slider_only_grabs_the_thumb_and_keeps_the_pointer_offset() {
    let ctx = Context::default();
    let mut value = 50;
    let mut frame = |x: f32, press: Option<bool>| {
        let pos = pos2(x, 50.);
        let mut input = RawInput::default();
        input.events.push(Event::PointerMoved(pos));
        if let Some(pressed) = press {
            input.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        let _ = ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |u| {
                slider(
                    u,
                    at(26., 34., 228., 32.),
                    "Glass finish",
                    &mut value,
                    0..=100,
                    1,
                );
            });
        });
        value
    };
    frame(190., None);
    assert_eq!(frame(190., Some(true)), 50);
    assert_eq!(frame(140., None), 50);
    assert_eq!(frame(140., Some(false)), 50);
    assert_eq!(frame(151., Some(true)), 50);
    assert_eq!(frame(191., None), 70);
    assert_eq!(frame(301., None), 100);
    assert_eq!(frame(30., None), 0);
    assert_eq!(frame(30., Some(false)), 0);
}

#[test]
fn slider_hover_eases_both_ways_without_snapping_or_drifting() {
    let ctx = Context::default();
    ctx.style_mut(|s| s.animation_time = 0.17);
    let mut widths = Vec::new();
    for frame in 0..=30 {
        let inside = (1..=15).contains(&frame);
        let input = RawInput {
            time: Some(frame as f64 / 60.),
            events: vec![Event::PointerMoved(pos2(
                if inside { 140. } else { 190. },
                50.25,
            ))],
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |u| {
                slider(
                    u,
                    at(26., 34.25, 228., 32.),
                    "Glass finish",
                    &mut 50,
                    0..=100,
                    1,
                );
            });
        });
        let thumb = output
            .shapes
            .iter()
            .rev()
            .find_map(|s| match &s.shape {
                Shape::Rect(r) if r.fill == c(0xf5fff9) => Some(r),
                _ => None,
            })
            .unwrap();
        assert_eq!(thumb.round_to_pixels, Some(false));
        assert_eq!(thumb.rect.center(), pos2(140., 50.25));
        assert_eq!(thumb.rect.height(), 15.);
        widths.push(thumb.rect.width());
    }
    assert_eq!((widths[0], widths[15], widths[30]), (26., 28., 26.));
    for (samples, direction) in [(&widths[..=15], 1.), (&widths[15..], -1.)] {
        assert!(
            samples
                .windows(2)
                .all(|w| (0.0..0.5).contains(&((w[1] - w[0]) * direction)))
        );
    }
}

pub fn scaled_slider(
    u: &Ui,
    r: Rect,
    name: &str,
    v: &mut u16,
    range: std::ops::RangeInclusive<u16>,
    step: u16,
    middle: Option<u16>,
) -> bool {
    let before = *v;
    let lo = *range.start();
    let hi = *range.end();
    let y = r.center().y;
    let l = r.left() + 14.;
    let width = r.width() - 28.;
    let scale = SliderScale {
        min: lo as f32,
        mid: middle
            .map(f32::from)
            .unwrap_or((lo as f32 + hi as f32) * 0.5),
        max: hi as f32,
    };
    // Only the pill and its halo can start a drag. Keep the grab offset
    // through the drag so clicking the edge of the thumb never jumps.
    let center = pos2(l + width * scale.fraction(*v as f32).clamp(0., 1.), y);
    let grab = Rect::from_center_size(center, vec2(36., 26.)).intersect(r);
    let a = u
        .interact(grab, u.id().with(name), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    let drag_id = a.id.with("grab offset");
    if a.is_pointer_button_down_on()
        && u.input(|i| i.pointer.primary_pressed())
        && let Some(start) = u.input(|i| i.pointer.press_origin())
    {
        u.data_mut(|m| {
            m.remove::<f32>(drag_id);
            if grab.contains(start) {
                m.insert_temp(drag_id, start.x - center.x);
            }
        });
    }
    if (a.dragged_by(PointerButton::Primary) || a.drag_stopped_by(PointerButton::Primary))
        && let Some(pt) = a.interact_pointer_pos()
        && let Some(offset) = u.data(|m| m.get_temp::<f32>(drag_id))
    {
        let z = scale.value(((pt.x - offset - l) / width).clamp(0., 1.)) - lo as f32;
        *v = ((z / step as f32).round() * step as f32 + lo as f32).clamp(lo as f32, hi as f32)
            as u16;
    }
    if a.has_focus() {
        u.memory_mut(|m| {
            m.set_focus_lock_filter(
                a.id,
                EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
        u.input(|i| {
            if i.key_pressed(Key::ArrowRight) {
                *v = slider_step(*v, lo, hi, step, true);
            }
            if i.key_pressed(Key::ArrowLeft) {
                *v = slider_step(*v, lo, hi, step, false);
            }
            if i.key_pressed(Key::Home) {
                *v = lo;
            }
            if i.key_pressed(Key::End) {
                *v = hi;
            }
        });
    }
    a.widget_info(|| WidgetInfo::slider(u.is_enabled(), f64::from(*v), name));
    let h = anim(
        u,
        a.id.with("lit"),
        a.hovered() || a.has_focus() || a.dragged(),
    );
    let f = scale.fraction(*v as f32).clamp(0., 1.);
    let x = l + width * f;
    let p = u.painter();
    p.rect_filled(at(l, y - 3., width, 6.), 4, WHITE.gamma_multiply(0.28));
    if f > 0. {
        p.rect_filled(at(l, y - 3., width * f, 6.), 4, TEAL);
        if x > l + 3. {
            let mut fill = Mesh::default();
            for (xx, ink) in [(l + 3., TEAL), (x, ACC)] {
                fill.colored_vertex(pos2(xx, y - 3.), ink);
                fill.colored_vertex(pos2(xx, y + 3.), ink);
            }
            fill.add_triangle(0, 1, 2);
            fill.add_triangle(1, 2, 3);
            p.add(Shape::mesh(fill));
        }
        glow(
            p,
            pos2((x + l) / 2., y),
            width * f / 2.,
            9.,
            ACC.gamma_multiply(0.26 + h * 0.22),
        );
    }
    let pt = pos2(x, y);
    glow(
        p,
        pt,
        21. + h * 8.,
        21. + h * 8.,
        ACC.gamma_multiply(0.32 + h * 0.23),
    );
    glow(
        p,
        pt + vec2(0., 2.),
        16. + h * 2.,
        15. + h * 2.,
        C::from_black_alpha(145),
    );
    if let Some(mid) = middle {
        let tick = pos2(r.center().x, y + 11.);
        p.line_segment(
            [tick, tick + vec2(0., 4.)],
            Stroke::new(1.5_f32, if *v == mid { ACC } else { MUTED }),
        );
    }
    let pressed = anim(u, a.id.with("held"), a.is_pointer_button_down_on());
    // Keep the pill on the track centerline. Pixel snapping would quantize
    // the entire hover transition into a single step at normal DPI.
    let thumb = Rect::from_center_size(pt, vec2(26. + 2. * h, 15.));
    for (rect, ink) in [
        (thumb.translate(vec2(0., 1.5)), C::from_black_alpha(55)),
        (thumb, mix(c(0xf5fff9), ACC, 0.22 * pressed)),
    ] {
        p.add(egui::epaint::RectShape::filled(rect, 9., ink).with_round_to_pixels(false));
    }
    before != *v
}
pub fn field(
    u: &mut Ui,
    r: Rect,
    name: &str,
    s: &mut String,
    hint: &str,
    limit: usize,
) -> Response {
    let id = u.id().with(name);
    let focus = u.memory(|m| m.has_focus(id));
    let h = anim(u, id.with("h"), u.rect_contains_pointer(r) || focus);
    glass(u.painter(), r, 11., 0., h, c(0x0e161d));

    u.put(
        r.shrink2(vec2(10., 0.)),
        TextEdit::singleline(s)
            .id(id)
            .margin(Margin::ZERO)
            .vertical_align(Align::Center)
            .font(FontId::proportional(15.))
            .char_limit(limit)
            .hint_text(hint)
            .frame(false),
    )
}
pub const INKS: [[u8; 3]; 7] = [
    [118, 255, 194],
    [53, 218, 251],
    [95, 137, 255],
    [181, 115, 255],
    [255, 98, 159],
    [255, 171, 87],
    [244, 245, 255],
];
pub fn swatch(u: &Ui, pt: Pos2, color: [u8; 3], on: bool) -> bool {
    let name = format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2]);
    let (a, h, d) = hit(u, Rect::from_center_size(pt, vec2(30., 34.)), color, &name);
    let p = u.painter();
    let t = anim(u, a.id.with(0), on);
    let col = rgb(color);
    glow(p, pt, 21., 21., col.gamma_multiply(t * 0.32 + h * 0.25));
    p.circle_stroke(pt, 13.5, Stroke::new(1.4f32, col.gamma_multiply(t.max(h))));
    p.circle_filled(pt, 10. + h - d, col);
    glow(p, pt - vec2(0., 6.), 7., 4., C::from_white_alpha(108));
    if t > 0.1 {
        glyph(p, pt, 0xe73e, 10., BG.gamma_multiply(t));
    }
    a.on_hover_text(name).clicked()
}

pub(super) fn menu<T>(u: &Ui, res: &Response, contents: impl FnOnce(&mut Ui) -> T) -> Option<T> {
    let id = res.id.with("menu");
    if res.clicked() {
        u.memory_mut(|m| m.toggle_popup(id));
    }
    let side = if res.rect.center().y > u.ctx().screen_rect().center().y {
        AboveOrBelow::Above
    } else {
        AboveOrBelow::Below
    };
    popup::popup_above_or_below_widget(
        u,
        id,
        res,
        side,
        popup::PopupCloseBehavior::CloseOnClickOutside,
        contents,
    )
}
pub(super) fn choice(u: &Ui, r: Rect, key: &str, text: &str, size: f32, col: C) -> Response {
    let (a, h, d) = hit(u, r, key, text);
    let p = u.painter();
    glass(p, r.shrink(d), 10., 0., h, c(0x152930));
    title(
        p,
        r.left() + 10.,
        r.center().y,
        &super::shortened(p, text, r.width() - 32., bold(size)),
        size,
        col,
    );
    glyph(p, pos2(r.right() - 15., r.center().y), 0xe70d, 11., MUTED);
    a
}
