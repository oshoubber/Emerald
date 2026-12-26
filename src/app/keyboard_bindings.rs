use super::*;
use crate::app::assignment::Category;

pub(in crate::app) fn binding_summary(binding: &Assignment) -> String {
    match binding {
        Assignment::Key(key) => key_name(*key),
        Assignment::Turbo(t) => {
            let name = binding_summary(&t.output.binding());
            match t.count {
                Some(n) => format!("{name} · Turbo ×{n}"),
                None => format!("{name} · Turbo"),
            }
        }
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

impl App {
    pub(in crate::app) fn binding_choices(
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
}

pub(in crate::app) fn key_change(
    config: &Config,
    source: u16,
    shifted: bool,
    current: Option<&Assignment>,
    output: Option<Assignment>,
) -> Option<Change> {
    let layer = if shifted {
        Layer::Hypershift
    } else {
        Layer::Standard
    };
    if !physical_key(source)
        || layer.assignments(config).get(&source) != current
        || (source == config.layer_key && (shifted || !config.hypershift.is_empty()))
        || (shifted && config.standard.contains_key(&config.layer_key))
    {
        return None;
    }
    let mut cfg = config.clone();
    layer.assign(
        &mut cfg,
        source,
        output.unwrap_or(Assignment::Key(DEFAULT_KEY)),
    );
    if layer.assignments(&cfg) == layer.assignments(config) {
        return None;
    }
    cfg.enabled = cfg.has_rules();
    cfg.validate().ok()?;
    Some(Change::Keyboard(cfg))
}
