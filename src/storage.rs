use crate::{macros::MacroDefinition, model::Change};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write, path::PathBuf};
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub assignments: BTreeMap<String, Vec<Change>>,
}

impl Preset {
    pub fn selected(
        name: &str,
        tasks: &[crate::service::Task],
        excluded: &std::collections::BTreeSet<(usize, usize)>,
    ) -> Self {
        let assignments = tasks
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
            assignments,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub dock_mice: Option<std::collections::BTreeSet<String>>,
    pub keyboard: crate::keyboard::Config,
    pub last_wave: BTreeMap<String, u8>,
    // Remember applied rates separately from unverified last-sent effects.
    pub wave_speeds: BTreeMap<String, u8>,
    pub matte: u16,
    pub reduced: bool,
    pub continuous: bool,
    pub profiles: Vec<Preset>,
    pub macros: Vec<MacroDefinition>,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            dock_mice: None,
            keyboard: Default::default(),
            last_wave: BTreeMap::new(),
            wave_speeds: BTreeMap::new(),
            matte: 18,
            continuous: true,
            reduced: false,
            profiles: vec![],
            macros: vec![],
        }
    }
}
fn path() -> Result<PathBuf, String> {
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
    fn profile_round_trip() {
        let p = Preset {
            name: "Twilight".into(),
            assignments: [("board".into(), vec![Change::Keys(vec![[10, 2, 240]; 132])])].into(),
        };
        let j = serde_json::to_string(&p).unwrap();
        assert_eq!(
            serde_json::from_str::<Preset>(&j).unwrap().assignments,
            p.assignments
        );
    }
}
