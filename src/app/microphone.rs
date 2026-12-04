use super::*;
use crate::hardware::{
    audio::{self, EndpointState, SeirenAudioSetting as Audio},
    seiren::{Gain, MicSetting as Mic},
};

impl Layout {
    fn band(&self, y: f32, height: f32) -> Rect {
        let r = self.row(y);
        at(r.left(), r.top(), r.width(), self.height * height)
    }
}

fn caption(u: &Ui, r: Rect, symbol: u32, text: &str, s: f32) {
    let p = u.painter();
    glyph(
        p,
        r.left_center() + vec2(12. * s, 0.),
        symbol,
        (17. * s).max(14.),
        MINT,
    );
    title(
        p,
        r.left() + 33. * s,
        r.center().y,
        text,
        (15. * s).max(12.),
        WHITE,
    );
}

fn level(u: &Ui, layout: &Layout, draft: &mut Draft, state: Option<&EndpointState>, input: bool) {
    let p = u.painter();
    let s = layout.scale;
    let y = if input { 87. } else { 171. };
    let symbol = if input { 0xe720 } else { 0xe7f6 };
    let Some(ep) = state else {
        let r = layout.band(y, 60.);
        caption(
            u,
            r,
            symbol,
            if input { "Microphone" } else { "Headphones" },
            s,
        );
        right(
            p,
            r.right(),
            r.center().y,
            "Unavailable",
            (14. * s).max(12.),
            MUTED,
        );
        return;
    };
    let label = if !input {
        "Headphones"
    } else if ep.hardware_level {
        "Mic gain"
    } else {
        "Input level"
    };
    let row = layout.band(y, 37.);
    caption(u, row, symbol, label, s);
    if !ep.enabled_in_windows {
        let x = row.left()
            + 33. * s
            + p.layout_no_wrap(label.into(), bold((15. * s).max(12.)), WHITE)
                .size()
                .x;
        glyph(p, pos2(x + 11., row.center().y), 0xe946, 12., ICE);
        u.interact(at(row.left(),row.top(),x-row.left()+22.,row.height()),
            u.id().with("disabled playback"),Sense::hover())
            .on_hover_text("Windows playback is disabled. These controls still adjust the microphone’s headphone jack.");
    }
    let w = (92. * s).max(74.);
    let mute = at(row.right() - w, row.top(), w, row.height());
    right(
        p,
        mute.left() - 11. * s,
        row.center().y,
        &format!("{}%", ep.level),
        (15. * s).max(12.),
        ICE,
    );
    let key = if input {
        "Mute microphone"
    } else {
        "Mute headphones"
    };
    let (a, h, d) = hit(u, mute, key, key);
    let active = anim(u, a.id.with("muted"), ep.muted);
    let face = mute.shrink(2. + d);
    let hue = mix(MINT, ORANGE, active);
    p.rect_filled(face, face.height() / 2., C::from_black_alpha(100));
    border(
        p,
        face,
        face.height() / 2.,
        hue.gamma_multiply(0.46 + 0.5 * h),
    );
    let actual = if input {
        &draft.live.audio.microphone
    } else {
        &draft.live.audio.headphones
    };
    let pending = actual.as_ref().is_some_and(|live| live.muted != ep.muted);
    let text = match (pending, ep.muted) {
        (true, true) => "Will mute",
        (true, false) => "Will unmute",
        (false, true) => "Muted",
        (false, false) => "Mute",
    };
    centered(p, face.center(), text, (13. * s).max(11.), hue);
    if a.on_hover_text(if ep.muted {
        "Unmute after applying changes"
    } else {
        "Mute after applying changes"
    })
    .clicked()
    {
        draft.edit(Change::Audio(if input {
            Audio::MicrophoneMute(!ep.muted)
        } else {
            Audio::HeadphoneMute(!ep.muted)
        }));
    }
    let mut v = u16::from(ep.level);
    if slider(u, layout.band(y + 36., 31.), label, &mut v, 0..=100, 1) {
        draft.edit(Change::Audio(if input {
            Audio::MicrophoneLevel(v as u8)
        } else {
            Audio::HeadphoneLevel(v as u8)
        }));
    }
}

fn switch(
    u: &Ui,
    r: Rect,
    s: f32,
    draft: &mut Draft,
    setting: fn(bool) -> Mic,
    value: Option<bool>,
    hint: &str,
) {
    let name = setting(false).field();
    let button = at(r.right() - 48., r.top(), 48., r.height());
    title(
        u.painter(),
        r.left() + 4. * s,
        r.center().y,
        name,
        (15. * s).max(12.),
        WHITE,
    );
    let label_rect = Rect::from_min_max(r.min, pos2(button.left(), r.bottom()));
    u.interact(label_rect, u.id().with((name, "hint")), Sense::hover())
        .on_hover_text(hint);
    if let Some(on) = value {
        if toggle(u, button, name, on) {
            draft.edit(Change::Mic(setting(!on)));
        }
    } else {
        right(
            u.painter(),
            r.right(),
            r.center().y,
            "Unavailable",
            (13. * s).max(11.),
            MUTED,
        );
    }
}

impl App {
    pub(super) fn microphone(&mut self, u: &Ui, layout: &Layout, draft: &mut Draft) {
        let s = layout.scale;
        let p = u.painter();
        let v = draft.value();
        let mic = &v.mic;
        if self.tab == Tab::Controls {
            let dial = layout.band(94., 40.);
            title(
                p,
                dial.left() + 4. * s,
                dial.center().y,
                "Front dial",
                (15. * s).max(12.),
                WHITE,
            );
            if let Some(headphones) = mic.headphone_dial {
                let w = dial.width() * 0.34;
                let bar = at(dial.right() - 2. * w, dial.top(), 2. * w, dial.height());
                let cell = |offset: f32| at(bar.left() + offset * w, bar.top(), w, bar.height());
                p.rect_filled(bar, bar.height() * 0.5, C::from_black_alpha(62));
                self.lens(p, cell(anim(u, u.id().with("dial"), headphones)).shrink(1.));
                for (target, text) in [(false, "Mic gain"), (true, "Headphones")] {
                    let r = cell(f32::from(target));
                    let (a, hover, _) = hit(u, r, ("dial", target), text);
                    let t = if target == headphones { 1. } else { hover };
                    centered(
                        p,
                        r.center(),
                        text,
                        (14. * s).max(12.),
                        mix(MUTED, WHITE, t),
                    );
                    if a.clicked() {
                        draft.edit(Change::Mic(Mic::HeadphoneDial(target)));
                    }
                }
            } else {
                right(
                    p,
                    dial.right(),
                    dial.center().y,
                    "Unavailable",
                    (13. * s).max(11.),
                    MUTED,
                );
            }
            switch(
                u,
                layout.band(143., 48.),
                s,
                draft,
                Mic::MultiTap,
                mic.multi_tap,
                "Enable extra tap gestures. Custom assignments require Synapse.",
            );
            switch(
                u,
                layout.band(194., 48.),
                s,
                draft,
                Mic::RadioEq,
                mic.radio_eq,
                "Use the microphone’s radio voice preset.",
            );
            divider(p, layout.row(253.));
            let r = layout.band(264., 39.);
            caption(u, r, 0xe706, "Light indicators", s);
            for (i, (setting, value, hint)) in [
                (
                    Mic::PeakLed as fn(bool) -> Mic,
                    mic.peak_led,
                    "Flash when the input peaks.",
                ),
                (
                    Mic::MicLed,
                    mic.mic_led,
                    "Show microphone level when turning the dial.",
                ),
                (
                    Mic::HeadphoneLed,
                    mic.headphone_led,
                    "Show headphone volume when turning the dial.",
                ),
                (
                    Mic::MuteLed,
                    mic.mute_led,
                    "Show the mute color on the microphone.",
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let row = layout.band(303. + i as f32 * 46., 46.);
                switch(u, row, s, draft, setting, value, hint);
            }
            return;
        }
        level(u, layout, draft, v.audio.microphone.as_ref(), true);
        level(u, layout, draft, v.audio.headphones.as_ref(), false);
        if let Some(ep) = &v.audio.microphone {
            let r = layout.band(247., 44.);
            caption(u, r, 0xe9d2, "Sample rate", s);
            let w = 36. * s;
            let hz = ep
                .sample_rate_hz
                .map(|n| format!("{} kHz", n as f32 / 1000.))
                .unwrap_or_else(|| "Windows".into());
            right(p, r.right() - w, r.center().y, &hz, (15. * s).max(12.), ICE);
            if icon(
                u,
                at(r.right() - w, r.top(), w, r.height()),
                "Open microphone properties in Windows Sound",
                0xe8a7,
            ) && let Err(e) = audio::open_settings(ep)
            {
                self.open(Overlay::Messages("Windows Sound".into(), e), u.ctx());
            }
        }
        divider(p, layout.row(298.));
        let mode = layout.band(303., 32.);
        title(
            p,
            mode.left() + 4. * s,
            mode.center().y,
            "Gain control",
            (15. * s).max(12.),
            WHITE,
        );
        if let Some(selected) = mic.gain_mode {
            let bar = layout.band(340., 39.);
            p.rect_filled(bar, bar.height() / 2., C::from_black_alpha(52));
            let w = bar.width() / 3.;
            let index = match selected {
                Gain::Off => 0.,
                Gain::Limiter => 1.,
                Gain::Auto => 2.,
            };
            let x = u.ctx().animate_value_with_time(
                u.id().with("gain"),
                index,
                u.style().animation_time,
            );
            let cell = |i: f32| at(bar.left() + i * w, bar.top(), w, bar.height());
            self.lens(p, cell(x).shrink(1.));
            for (i, (gain, text)) in [
                (Gain::Off, "Off"),
                (Gain::Limiter, "Limiter"),
                (Gain::Auto, "Auto"),
            ]
            .into_iter()
            .enumerate()
            {
                let rect = cell(i as f32);
                let (a, h, _) = hit(u, rect, ("gain tab", i), gain.label());
                centered(
                    p,
                    rect.center(),
                    text,
                    (14. * s).max(12.),
                    mix(MUTED, WHITE, if gain == selected { 1. } else { h }),
                );
                if a.on_hover_text(gain.label()).clicked() {
                    draft.edit(Change::Mic(Mic::GainMode(gain)));
                }
            }
        } else {
            right(
                p,
                mode.right(),
                mode.center().y,
                "Unavailable",
                (13. * s).max(11.),
                MUTED,
            );
        }
        switch(
            u,
            layout.band(393., 47.),
            s,
            draft,
            Mic::HighPass,
            mic.high_pass,
            "Reduce low-frequency hum and rumble.",
        );
        switch(
            u,
            layout.band(442., 47.),
            s,
            draft,
            Mic::NoiseGate,
            mic.noise_gate,
            "Reduce background noise during pauses.",
        );
    }
}
