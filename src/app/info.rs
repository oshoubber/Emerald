use super::*;

fn section(u: &mut Ui, heading: &str) {
    let (_, r) = u.allocate_space(vec2(u.available_width(), 31.));
    let p = u.painter();
    title(p, r.left(), r.center().y, heading, 15., MINT);
    let width = p
        .layout_no_wrap(heading.to_owned(), bold(15.), MINT)
        .size()
        .x;
    p.hline(
        (r.left() + width + 12.)..=r.right(),
        r.center().y,
        Stroke::new(1_f32, WHITE.gamma_multiply(0.17)),
    );
}

fn row(u: &mut Ui, key: &str, value: Option<String>) {
    let (_, r) = u.allocate_space(vec2(u.available_width(), 26.));
    let p = u.painter();
    label(p, r.left(), r.center().y, key, 15., MUTED);
    let color = if value.is_some() { WHITE } else { MUTED };
    let text = value.as_deref().unwrap_or("Unavailable");
    let display = shortened(p, text, r.width() - 148., bold(15.));
    right(p, r.right(), r.center().y, &display, 15., color);
    if display != text {
        u.interact(r, u.id().with(key), Sense::hover())
            .on_hover_text(text);
    }
}

impl App {
    pub(super) fn info(&self, u: &mut Ui, r: Rect, d: &Device) {
        let current = self.devices.iter().find(|device| device.key == d.key);
        let d = current.unwrap_or(d);
        let Some(draft) = self.drafts.get(&d.key) else {
            return;
        };
        let v = &draft.live;
        let area = at(r.left(), r.top(), r.width(), r.height() - 31.);
        let mut child = u.new_child(UiBuilder::new().max_rect(area));
        child.set_clip_rect(child.clip_rect().intersect(area));
        ScrollArea::vertical()
            .id_salt(&d.key)
            .auto_shrink([false, false])
            .show(&mut child, |u| {
                u.set_max_width(area.width() - 14.);
                u.spacing_mut().item_spacing.y = 0.;
                section(u, "Device");
                row(
                    u,
                    "Connection",
                    match d.connection.as_str() {
                        _ if current.is_none() => Some("Disconnected".into()),
                        _ if d.waiting => Some("Waiting for mouse".into()),
                        "" => None,
                        "Mouse Dock Pro" | "HyperSpeed receiver" => {
                            Some(format!("Wireless via {}", d.connection))
                        }
                        _ => Some(d.connection.clone()),
                    },
                );
                row(u, "USB ID", Some(format!("1532:{:04X}", d.pid)));
                if let Some(editor) = draft.controller.as_deref() {
                    if gamepad::pad::v4(d.pid) {
                        section(u, "Controller modes");
                        row(u, "PC · XInput", Some("Function + Menu + A".into()));
                        row(u, "PC · HID", Some("Function + Menu + Y".into()));
                        row(u, "Xbox", Some("Function + Menu + X".into()));
                    }
                    section(
                        u,
                        if editor.simulated() {
                            "Simulated profile"
                        } else {
                            "Onboard profile"
                        },
                    );
                    if let Some(profile) = editor.profile.as_ref() {
                        let v = profile.values;
                        if let Some([a, b, c]) = profile.firmware {
                            row(u, "Firmware", Some(format!("{a}.{b}.{c}")));
                        }
                        if let Some(charging) = profile.charging {
                            row(
                                u,
                                "Charging",
                                Some(if charging { "Yes" } else { "No" }.into()),
                            );
                        }
                        if let Some(o) = v.socd {
                            row(
                                u,
                                "Opposite directions",
                                Some(gamepad::pad::SOCD[o as usize].into()),
                            );
                        }
                        row(
                            u,
                            "Profile",
                            Some(profile.names[usize::from(profile.slot) - 1].clone()),
                        );
                        row(
                            u,
                            "Polling rate",
                            v.interval
                                .map(|rate| gamepad::pad::rate_label(d.pid, rate).into()),
                        );
                        row(
                            u,
                            "D-pad",
                            v.four_way
                                .map(|four| if four { "4-way".into() } else { "8-way".into() }),
                        );
                        for (i, side) in ["Left", "Right"].iter().enumerate() {
                            row(
                                u,
                                &format!("{side} dead zone"),
                                v.zones[i].map(|v| format!("{}%", v[1])),
                            );
                            row(
                                u,
                                &format!("{side} clutch"),
                                v.sticks[i].map(|v| format!("{v}%")),
                            );
                            if v.digital[i] == Some(true)
                                && let Some([value, rapid]) = v.points[i]
                            {
                                row(
                                    u,
                                    &format!("{side} trigger"),
                                    Some(format!(
                                        "Digital · {value}%{}",
                                        if rapid > 0 { " · Rapid" } else { "" }
                                    )),
                                );
                            } else if let Some([min, max]) = v.ranges[i] {
                                row(
                                    u,
                                    &format!("{side} trigger"),
                                    Some(format!("{min}% – {max}%")),
                                );
                            }
                        }
                        if let Some(v) = v.haptics[0] {
                            row(u, "Vibration", Some(format!("{v}%")));
                        }
                        if gamepad::pad::lighting(d.pid) {
                            row(u, "Status light", v.led.map(|led| led.name().into()));
                            row(
                                u,
                                "Brightness",
                                v.brightness.map(|v| format!("{}%", percent(v))),
                            );
                        }
                        section(u, "Button assignments");
                        for (key, value) in gamepad::SOURCES.into_iter().zip(v.buttons) {
                            row(u, key.label(), value.map(gamepad::assignment_text));
                        }
                    } else {
                        row(u, "Controller", None);
                    }
                    return;
                }
                if d.seiren() {
                    section(u, "Audio");
                    for (key, state) in [
                        ("Microphone", &v.audio.microphone),
                        ("Headphones", &v.audio.headphones),
                    ] {
                        row(
                            u,
                            key,
                            state.as_ref().map(|s| {
                                format!("{}%{}", s.level, if s.muted { " · Muted" } else { "" })
                            }),
                        );
                    }
                    row(
                        u,
                        "Sample rate",
                        v.audio
                            .microphone
                            .as_ref()
                            .and_then(|s| s.sample_rate_hz)
                            .map(|hz| format!("{} kHz", hz as f32 / 1000.)),
                    );
                    if v.audio
                        .headphones
                        .as_ref()
                        .is_some_and(|s| !s.enabled_in_windows)
                    {
                        row(u, "Windows playback", Some("Disabled".into()));
                    }
                }
                if v.battery.is_some() || (d.kind == Kind::Mouse && d.idle) {
                    row(
                        u,
                        "Battery",
                        v.battery.map(|b| {
                            if v.charging == Some(true) {
                                format!("{b}% · Charging")
                            } else {
                                format!("{b}%")
                            }
                        }),
                    );
                }
                if d.dpi_max.is_some() || !d.rates.is_empty() || d.idle {
                    section(u, "Performance");
                    if d.dpi_max.is_some() {
                        row(
                            u,
                            "Sensitivity",
                            v.dpi.map(|(x, y)| {
                                if x == y {
                                    format!("{x} DPI")
                                } else {
                                    format!("X {x}  /  Y {y} DPI")
                                }
                            }),
                        );
                    }
                    if !d.rates.is_empty() {
                        row(u, "Polling rate", v.rate.map(devices::polling_label));
                    }
                    if d.idle {
                        row(u, "Sleep after", v.idle.map(devices::sleep_label));
                    }
                    if d.basilisk() {
                        row(
                            u,
                            "Low power mode",
                            v.low_power_threshold.map(|n| format!("Below {n}%")),
                        );
                        row(
                            u,
                            "Scroll mode",
                            v.scroll_mode.map(|m| match m {
                                ScrollMode::Tactile => "Tactile".into(),
                                ScrollMode::FreeSpin => "Free-spin".into(),
                            }),
                        );
                        for (label, value) in [
                            ("Smart-Reel", v.smart_reel),
                            ("Scroll acceleration", v.scroll_acceleration),
                        ] {
                            row(
                                u,
                                label,
                                value.map(|on| if on { "On" } else { "Off" }.into()),
                            );
                        }
                    }
                }
                if !d.effects.is_empty() || d.brightness {
                    section(u, "Lighting");
                    if !d.effects.is_empty() {
                        row(u, "Effect", v.light.map(|(e, _)| effect_name(e).into()));
                        if let Some((effect, rgb)) = v.light
                            && effect.colored()
                        {
                            row(u, "Color", Some(hex(rgb)));
                        }
                        if let Some((Effect::Wave, _)) = v.light {
                            row(
                                u,
                                "Wave speed",
                                if let Some(speed) = v.timed_wave {
                                    Some(format!("{speed}% · Streaming from Emerald"))
                                } else if d.seiren() {
                                    Some("Device-controlled".into())
                                } else {
                                    v.wave_delay
                                        .map(|delay| format!("{}%", wave_percent(delay)))
                                },
                            );
                        }
                        if v.light.is_none()
                            && let Some(Change::RainbowWave(speed)) = draft
                                .accepted
                                .iter()
                                .find(|op| service::field(op) == "Lighting")
                        {
                            row(u, "Last sent", Some(format!("Rainbow Wave · {speed}%")));
                        }
                    }
                    if d.brightness {
                        row(
                            u,
                            "Brightness",
                            v.brightness.map(|b| format!("{}%", percent(b))),
                        );
                    }
                }
                section(u, "Notes");
                for note in [
                    v.audio.note.as_str(),
                    v.note.as_str(),
                    d.note.as_str(),
                    "Synapse can override settings or interrupt readings.",
                ] {
                    if !note.is_empty() {
                        u.add(
                            Label::new(RichText::new(note).size(14.).color(WHITE))
                                .wrap()
                                .selectable(true),
                        );
                        u.add_space(5.);
                    }
                }
            });
        label(
            u.painter(),
            r.left(),
            r.bottom() - 9.,
            "Device readings exclude pending edits.",
            13.,
            MUTED,
        );
    }
}
