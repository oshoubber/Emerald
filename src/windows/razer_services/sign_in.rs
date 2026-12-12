//! Pause the current user's Razer sign-in entry without changing Windows'
//! Startup Apps approval state or any other user's Run values.
use super::*;
use std::path::{Path, PathBuf};

const RUN: *const u16 = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const VALUE: *const u16 = w!("RazerAppEngine");

pub(super) struct Startup {
    pub current: Option<String>,
    pub saved: Option<String>,
}

fn executable(command: &str) -> io::Result<PathBuf> {
    let command = command.trim_start();
    let path = if let Some(quoted) = command.strip_prefix('"') {
        let (exe, rest) = quoted.split_once('"').ok_or_else(invalid)?;
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return Err(invalid());
        }
        exe
    } else {
        command.split_whitespace().next().ok_or_else(invalid)?
    };
    let expected = ["ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .any(|var| {
            std::env::var_os(var).is_some_and(|root| {
                Path::new(&root)
                    .join(r"Razer\RazerAppEngine\RazerAppEngine.exe")
                    .to_string_lossy()
                    .eq_ignore_ascii_case(path)
            })
        });
    if !expected {
        return Err(invalid());
    }
    Ok(path.into())
}

fn invalid() -> io::Error {
    io::Error::other("Unexpected Razer sign-in entry")
}

fn get(key: *const u16) -> io::Result<Option<String>> {
    let mut buf = [0u16; 2048];
    let mut size = size_of_val(&buf) as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            VALUE,
            RRF_RT_REG_SZ | RRF_NOEXPAND,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    match code {
        ERROR_FILE_NOT_FOUND => Ok(None),
        ERROR_SUCCESS => {
            let words = buf.get(..size as usize / 2).ok_or_else(invalid)?;
            let words = words.strip_suffix(&[0]).ok_or_else(invalid)?;
            if !size.is_multiple_of(2) || words.contains(&0) {
                return Err(invalid());
            }
            Ok(Some(String::from_utf16(words).map_err(|_| invalid())?))
        }
        _ => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

fn write(key: *const u16, value: Option<&str>) -> io::Result<()> {
    let code = match value {
        Some(command) => {
            let data = wide(command);
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key,
                    VALUE,
                    REG_SZ,
                    data.as_ptr().cast(),
                    size_of_val(data.as_slice()) as u32,
                )
            }
        }
        None => unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, VALUE) },
    };
    if code != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(code as i32));
    }
    if get(key)?.as_deref() != value {
        return Err(io::Error::other(
            "Razer sign-in setting changed during update",
        ));
    }
    Ok(())
}

pub(super) fn read() -> io::Result<Startup> {
    Ok(Startup {
        current: get(RUN)?,
        saved: get(KEY)?,
    })
}

impl Startup {
    pub fn pause(&self) -> io::Result<bool> {
        let Some(command) = self.current.as_deref() else {
            return Ok(false);
        };
        executable(command)?;
        if let Some(saved) = &self.saved {
            if saved != command {
                return Err(invalid());
            }
        } else {
            write(KEY, Some(command))?;
        }
        if get(RUN)? != self.current {
            return Err(invalid());
        }
        write(RUN, None)?;
        Ok(true)
    }

    pub fn restore(&self) -> io::Result<()> {
        let Some(saved) = self.saved.as_deref() else {
            return Ok(());
        };
        // Respect a replacement startup entry or a Synapse uninstall.
        if self.current.is_none() && executable(saved)?.try_exists()? && get(RUN)?.is_none() {
            write(RUN, Some(saved))?;
        }
        write(KEY, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_only_the_installed_app_engine() {
        let path = PathBuf::from(std::env::var_os("ProgramFiles").unwrap())
            .join(r"Razer\RazerAppEngine\RazerAppEngine.exe");
        let cmd = format!(
            r#""{}" --url-params=apps=synapse,chroma-app --autoStart=1"#,
            path.display()
        );
        assert_eq!(executable(&cmd).unwrap(), path);
        assert!(executable(r#""C:\Unrelated\RazerAppEngine.exe" --autoStart=1"#).is_err());
        assert!(executable("RazerAppEngine.exe").is_err());
        assert!(executable(&format!(r#""{}".other"#, path.display())).is_err());
    }
}
