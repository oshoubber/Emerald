use crate::{macros::MacroDefinition, model::Change};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write, path::PathBuf};
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub assignments: BTreeMap<String, Vec<Change>>,
    // A setup links one device profile per exact device key. Older multi-device
    // snapshots keep their inline assignments until explicitly edited.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub links: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub device_names: BTreeMap<String, String>,
}

impl Preset {
    pub fn is_default(&self) -> bool {
        self.device().is_some() && self.name.eq_ignore_ascii_case("Default")
    }

    pub fn device(&self) -> Option<&str> {
        if self.links.is_empty() && self.assignments.len() == 1 {
            self.assignments.keys().next().map(String::as_str)
        } else {
            None
        }
    }

    /// Resolve exactly one level. Ambiguous, missing or retargeted references
    /// (including links to other setups) must never become device writes.
    pub fn targets<'a>(
        &'a self,
        profiles: &'a [Preset],
    ) -> BTreeMap<&'a str, Option<&'a [Change]>> {
        let mut targets: BTreeMap<_, _> = self
            .assignments
            .iter()
            .map(|(key, changes)| (key.as_str(), Some(changes.as_slice())))
            .collect();
        for (key, name) in &self.links {
            let mut matches = profiles
                .iter()
                .filter(|p| &p.name == name && p.device() == Some(key));
            let target = matches.next().filter(|p| {
                p.device() == Some(key)
                    && matches.next().is_none()
                    && !targets.contains_key(key.as_str())
            });
            targets.insert(key, target.map(|p| p.assignments[key].as_slice()));
        }
        targets
    }

    pub fn selected(
        name: &str,
        tasks: &[crate::service::Task],
        excluded: &std::collections::BTreeSet<(usize, usize)>,
    ) -> Self {
        let assignments: BTreeMap<_, _> = tasks
            .iter()
            .enumerate()
            .filter_map(|(i, (device, ops))| {
                let settings: Vec<_> = ops
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| !excluded.contains(&(i, *j)))
                    .map(|(_, op)| op.clone())
                    .collect();
                (!settings.is_empty()).then(|| (device.key.clone(), settings))
            })
            .collect();
        Self {
            name: name.into(),
            device_names: tasks
                .iter()
                .filter(|(d, _)| assignments.contains_key(&d.key))
                .map(|(d, _)| (d.key.clone(), d.name.clone()))
                .collect(),
            assignments,
            ..Default::default()
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LightingPower {
    pub display: bool,
    pub idle: bool,
    pub minutes: u16,
}

impl Default for LightingPower {
    fn default() -> Self {
        Self {
            display: false,
            idle: false,
            minutes: 5,
        }
    }
}

impl LightingPower {
    pub fn minutes(self) -> u16 {
        self.minutes.clamp(1, 60)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub scenes: Vec<SceneSet>,
    pub dock_mice: Option<std::collections::BTreeSet<String>>,
    pub keyboard: crate::keyboard::Config,
    pub last_wave: BTreeMap<String, u8>,
    // Remember applied rates separately from unverified last-sent effects.
    pub wave_speeds: BTreeMap<String, u8>,
    pub lighting_power: BTreeMap<String, LightingPower>,
    pub lighting_levels: BTreeMap<String, u8>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub controller_motors: BTreeMap<String, u8>,
    pub matte: u16,
    pub flat_preview: bool,
    pub mouse_button_list: bool,
    pub reduced: bool,
    pub continuous: bool,
    pub profiles: Vec<Preset>,
    pub selected_setup: Option<String>,
    pub macros: Vec<MacroDefinition>,
}
impl Prefs {
    pub fn setup(&self, name: &str) -> Option<&Preset> {
        let mut matches = self
            .profiles
            .iter()
            .filter(|p| p.device().is_none() && p.name == name);
        let setup = matches.next()?;
        matches.next().is_none().then_some(setup)
    }

    pub fn current_setup(&self) -> Option<&Preset> {
        self.setup(self.selected_setup.as_deref()?)
    }

    pub fn default_index(&self, key: &str) -> Option<usize> {
        self.profiles
            .iter()
            .position(|p| p.device() == Some(key) && p.is_default())
    }

    pub fn ensure_default(&mut self, d: &crate::model::Device) -> usize {
        if let Some(i) = self.default_index(&d.key) {
            return i;
        }
        self.profiles.push(Preset {
            name: "Default".into(),
            assignments: [(d.key.clone(), vec![])].into(),
            device_names: [(d.key.clone(), d.name.clone())].into(),
            ..Default::default()
        });
        self.profiles.len() - 1
    }
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            dock_mice: None,
            scenes: vec![],
            keyboard: Default::default(),
            last_wave: BTreeMap::new(),
            wave_speeds: BTreeMap::new(),
            lighting_power: BTreeMap::new(),
            lighting_levels: BTreeMap::new(),
            controller_motors: BTreeMap::new(),
            matte: 18,
            flat_preview: false,
            mouse_button_list: false,
            continuous: true,
            reduced: false,
            profiles: vec![],
            selected_setup: None,
            macros: vec![],
        }
    }
}
#[test]
fn mouse_map_is_the_default_and_remembers_list_view() {
    let mut prefs: Prefs = serde_json::from_str(r#"{"matte":42}"#).unwrap();
    assert!(!prefs.flat_preview);
    assert!(!prefs.mouse_button_list);
    prefs.flat_preview = true;
    let restored: Prefs = serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
    assert!(restored.flat_preview);
    assert!(!restored.mouse_button_list);
    prefs.flat_preview = false;
    prefs.mouse_button_list = true;
    let saved = serde_json::to_vec(&prefs).unwrap();
    let restored: Prefs = serde_json::from_slice(&saved).unwrap();
    assert!(restored.mouse_button_list);
    assert_eq!(restored.matte, 42);
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SceneSet {
    pub name: String,
    pub devices: BTreeMap<String, std::sync::Arc<crate::model::Scene>>,
}

pub(crate) fn path() -> Result<PathBuf, String> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Missing local data folder")?)
            .join("Emerald Devices")
            .join("preferences.json"),
    )
}
pub fn load() -> Result<Prefs, String> {
    match fs::read(path()?) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let legacy = path()?
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .join("Luma Devices")
                .join("preferences.json");
            // Import without altering Luma. Its old preview toggle controlled a different effect.
            let mut data: Prefs = match fs::read(legacy) {
                Ok(b) => serde_json::from_slice(&b).map_err(|e| e.to_string())?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Default::default(),
                Err(e) => return Err(e.to_string()),
            };
            data.continuous = true;
            Ok(data)
        }
        Err(e) => Err(e.to_string()),
        Ok(data) => serde_json::from_slice(&data).map_err(|e| e.to_string()),
    }
}
pub fn save(p: &Prefs) -> Result<(), String> {
    let dest = path()?;
    let tmp = dest.with_extension(format!("{}.tmp", std::process::id()));
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(dest.parent().expect("local directory"))?;
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&serde_json::to_vec_pretty(p)?)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, &dest)
    };
    write().map_err(|e| format!("Could not save preferences. {e}"))
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lighting_power_is_opt_in_and_round_trips_by_device() {
        let mut prefs: Prefs = serde_json::from_str("{}").unwrap();
        assert!(prefs.lighting_power.is_empty());
        assert!(!LightingPower::default().display);
        assert!(!LightingPower::default().idle);
        let setting = LightingPower {
            display: true,
            idle: true,
            minutes: 12,
        };
        prefs.lighting_power.insert("dock".into(), setting);
        let round_trip: Prefs =
            serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
        assert_eq!(round_trip.lighting_power.get("dock"), Some(&setting));
        assert!(!round_trip.lighting_power.contains_key("mouse"));
    }

    #[test]
    fn profile_round_trip() {
        let p = Preset {
            name: "Twilight".into(),
            assignments: [("board".into(), vec![Change::Keys(vec![[10, 2, 240]; 132])])].into(),
            ..Default::default()
        };
        let j = serde_json::to_string(&p).unwrap();
        assert_eq!(
            serde_json::from_str::<Preset>(&j).unwrap().assignments,
            p.assignments
        );
    }
}
