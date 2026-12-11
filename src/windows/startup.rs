use std::{io, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};

use windows_sys::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
        System::Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
            RegSetKeyValueW,
        },
    },
    w,
};

pub const TRAY_ARG: &str = "--start-in-tray";
const RUN: *const u16 = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const EMERALD: *const u16 = w!("Emerald");

pub fn enabled() -> io::Result<bool> {
    // A portable copy can move between updates. A stale entry pointing to
    // another copy must not make this executable appear to start at sign-in.
    let mut value = [0u16; 261];
    let mut size = size_of_val(&value) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            EMERALD,
            RRF_RT_REG_SZ,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut size,
        )
    };
    match result {
        ERROR_SUCCESS => Ok(matches_command(&value, &std::env::current_exe()?)),
        ERROR_FILE_NOT_FOUND => Ok(false),
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

fn matches_command(value: &[u16], executable: &Path) -> bool {
    let Some(end) = value.iter().position(|&c| c == 0) else {
        return false;
    };
    let Ok(expected) = command_line(executable) else {
        return false;
    };
    String::from_utf16_lossy(&value[..end])
        .eq_ignore_ascii_case(&String::from_utf16_lossy(&expected[..expected.len() - 1]))
}

pub fn set_enabled(on: bool) -> io::Result<()> {
    if !on {
        let result = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, EMERALD) };
        return match result {
            ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
            code => Err(io::Error::from_raw_os_error(code as i32)),
        };
    }

    let command = command_line(&std::env::current_exe()?)?;
    let result = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN,
            EMERALD,
            REG_SZ,
            command.as_ptr().cast(),
            size_of_val(command.as_slice()) as u32,
        )
    };
    match result {
        ERROR_SUCCESS => Ok(()),
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

fn command_line(executable: &Path) -> io::Result<Vec<u16>> {
    let mut command = vec![u16::from(b'"')];
    command.extend(executable.as_os_str().encode_wide());
    command.extend("\" ".encode_utf16());
    command.extend(TRAY_ARG.encode_utf16());
    // Windows limits Run commands to 260 characters.
    if command.len() > 260 {
        return Err(io::Error::other(
            "Move Emerald to a shorter path to start it with Windows.",
        ));
    }
    command.push(0);
    Ok(command)
}

#[test]
fn startup_command_quotes_the_executable_and_opens_in_tray() {
    let command = command_line(Path::new(r"C:\My Apps\Émerald.exe")).unwrap();
    assert_eq!(
        String::from_utf16(&command).unwrap(),
        "\"C:\\My Apps\\Émerald.exe\" --start-in-tray\0"
    );
    assert!(command_line(Path::new(&"x".repeat(260))).is_err());
    assert!(matches_command(
        &command,
        Path::new(r"c:\my apps\Émerald.exe")
    ));
    assert!(!matches_command(&command, Path::new(r"C:\Old\Emerald.exe")));
    assert!(!matches_command(
        &command[..command.len() - 1],
        Path::new(r"C:\My Apps\Émerald.exe")
    ));
}
