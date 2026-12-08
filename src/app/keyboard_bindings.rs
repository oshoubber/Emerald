use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Category {
    Default,
    Keyboard,
    Mouse,
    Macro,
    Profile,
    Lighting,
    Disabled,
}

impl Category {
    pub(super) const ALL: [Self; 7] = [
        Self::Default,
        Self::Keyboard,
        Self::Mouse,
        Self::Macro,
        Self::Profile,
        Self::Lighting,
        Self::Disabled,
    ];

    pub(super) fn of(binding: Option<&Assignment>) -> Self {
        match binding {
            None => Self::Default,
            Some(Assignment::Key(0)) => Self::Disabled,
            Some(Assignment::Key(_)) => Self::Keyboard,
            Some(Assignment::Mouse(_)) => Self::Mouse,
            Some(Assignment::Macro(_)) => Self::Macro,
            Some(Assignment::Profile(_)) => Self::Profile,
            Some(Assignment::Effect(..)) => Self::Lighting,
        }
    }

    pub(super) fn label(self, shifted: bool) -> &'static str {
        match self {
            Self::Default if shifted => "Use Standard",
            Self::Default => "Default",
            Self::Keyboard => "Keyboard function",
            Self::Mouse => "Mouse function",
            Self::Macro => "Macro",
            Self::Profile => "Switch profile",
            Self::Lighting => "Switch lighting",
            Self::Disabled => "Disabled",
        }
    }

    pub(super) fn target_label(self) -> Option<&'static str> {
        Some(match self {
            Self::Keyboard => "Sends",
            Self::Mouse => "Button or scroll",
            Self::Macro => "Saved macro",
            Self::Profile => "Saved profile",
            Self::Lighting => "Effect",
            _ => return None,
        })
    }
}

pub(super) fn binding_summary(binding: &Assignment) -> String {
    match binding {
        Assignment::Key(key) => key_name(*key),
        Assignment::Mouse(action) => match action {
            MouseAction::Left => "Left click",
            MouseAction::Right => "Right click",
            MouseAction::Middle => "Middle click",
            MouseAction::Back => "Back",
            MouseAction::Forward => "Forward",
            MouseAction::ScrollUp => "Scroll up",
            MouseAction::ScrollDown => "Scroll down",
            MouseAction::ScrollLeft => "Scroll left",
            MouseAction::ScrollRight => "Scroll right",
        }
        .into(),
        Assignment::Macro(name) | Assignment::Profile(name) => name.clone(),
        Assignment::Effect(e, _) => effect_name(*e).into(),
    }
}

fn select_target(
    u: &mut Ui,
    items: Vec<Assignment>,
    current: Option<&Assignment>,
) -> Option<Assignment> {
    if items.is_empty() {
        field_label(u, "None available", 13.);
    }
    let mut counts = BTreeMap::new();
    for item in &items {
        *counts.entry(binding_summary(item)).or_insert(0) += 1;
    }
    let mut result = None;
    for item in items {
        let label = binding_summary(&item);
        let enabled = !label.trim().is_empty() && counts[&label] == 1;
        let display = shortened(u.painter(), &label, 260., FontId::proportional(15.));
        if !enabled {
            field_label(u, &format!("{display} · needs a unique name"), 13.);
        } else if u
            .selectable_label(Some(&item) == current, display)
            .on_hover_text(&label)
            .clicked()
        {
            result = Some(item);
        }
    }
    result
}

impl App {
    fn binding_choices(
        &self,
        kind: Category,
        draft: &Draft,
        color: Option<[u8; 3]>,
    ) -> Vec<Assignment> {
        match kind {
            Category::Mouse => MouseAction::ALL
                .into_iter()
                .map(Assignment::Mouse)
                .collect(),
            Category::Macro => self
                .prefs
                .macros
                .iter()
                .map(|m| Assignment::Macro(m.name.clone()))
                .collect(),
            Category::Profile => self
                .prefs
                .profiles
                .iter()
                .map(|m| Assignment::Profile(m.name.clone()))
                .collect(),
            Category::Lighting => self
                .devices
                .iter()
                .find(|d| d.key == self.device)
                .map_or_else(Vec::new, |d| {
                    let rgb = color.unwrap_or_else(|| draft.light(d).1);
                    d.effects
                        .iter()
                        .copied()
                        .filter(|e| service::valid(d, &Change::Light(*e, rgb)))
                        .map(|e| Assignment::Effect(e, if e.colored() { rgb } else { [0; 3] }))
                        .collect()
                }),
            _ => vec![],
        }
    }

    pub(super) fn binding_picker(
        &self,
        u: &mut Ui,
        width: f32,
        kind: Category,
        current: Option<&Assignment>,
        draft: &Draft,
    ) -> Option<Assignment> {
        if kind == Category::Keyboard {
            let key = match current {
                Some(Assignment::Key(k)) => *k,
                _ => DEFAULT_KEY,
            };
            return key_picker(u, "output", "Sends", width, key, &[], |_| true)
                .map(Assignment::Key);
        }
        let color = match current {
            Some(Assignment::Effect(e, rgb)) if e.colored() => Some((*e, *rgb)),
            _ => None,
        };
        let selected = current
            .map(binding_summary)
            .unwrap_or_else(|| "Choose…".into());
        let unavailable = match current {
            Some(Assignment::Macro(name)) => {
                library::unique_target(self.prefs.macros.iter().map(|m| m.name.as_str()), name)
                    .is_none()
            }
            Some(Assignment::Profile(name)) => {
                library::unique_target(self.prefs.profiles.iter().map(|m| m.name.as_str()), name)
                    .is_none()
            }
            _ => false,
        };
        let mut result = None;
        u.horizontal(|u| {
            let swatch = if color.is_some() {
                u.spacing().interact_size.x + u.spacing().item_spacing.x
            } else {
                0.
            };
            u.allocate_ui_with_layout(
                vec2(width - swatch, u.spacing().interact_size.y),
                egui::Layout::top_down(Align::Min),
                |u| {
                    u.set_width(width - swatch);
                    let picker = ComboBox::from_id_salt("assignment target")
                        .width(width - swatch)
                        .height(245.)
                        .truncate()
                        .selected_text(RichText::new(&selected).color(if unavailable {
                            ORANGE
                        } else {
                            ICE
                        }))
                        .show_ui(u, |u| {
                            let items =
                                self.binding_choices(kind, draft, color.map(|(_, rgb)| rgb));
                            result = select_target(u, items, current);
                        })
                        .response;
                    let label = kind.target_label().unwrap_or("Target");
                    picker.widget_info(|| {
                        WidgetInfo::labeled(
                            WidgetType::ComboBox,
                            u.is_enabled(),
                            format!("{label} · {selected}"),
                        )
                    });
                    picker.on_hover_text(if unavailable {
                        format!(
                            "{selected} is missing or has a duplicate name. Choose another target."
                        )
                    } else {
                        selected
                    });
                },
            );
            if let Some((effect, mut rgb)) = color
                && u.color_edit_button_srgb(&mut rgb)
                    .on_hover_text("Effect color")
                    .changed()
            {
                result = Some(Assignment::Effect(effect, rgb));
            }
        });
        result
    }
}
