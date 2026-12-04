//! Game-only rules check the foreground executable. Never launch the selected file.
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::{
        Controls::Dialogs::*,
        WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
};

pub fn same_game(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

pub fn foreground_matches(games: &[PathBuf]) -> bool {
    let mut pid = 0;
    let mut path = [0u16; 4096];
    let mut n = path.len() as u32;
    // The monitor only requests the image name. Missing or protected window = no match.
    unsafe {
        let w = GetForegroundWindow();
        if w.is_null() || GetWindowThreadProcessId(w, &mut pid) == 0 || pid == std::process::id() {
            return false;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut n);
        CloseHandle(process);
        if ok == 0 {
            return false;
        }
    }
    let exe = PathBuf::from(OsString::from_wide(&path[..n as usize]));
    games.iter().any(|game| same_game(game, &exe))
}

pub fn choose_game() -> Result<Option<PathBuf>, String> {
    let mut file = [0u16; 4096];
    let filter: Vec<u16> = "Game program (*.exe)\0*.exe\0\0".encode_utf16().collect();
    let title: Vec<u16> = "Choose a game for Gaming Mode\0".encode_utf16().collect();
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: unsafe { GetForegroundWindow() },
        lpstrFilter: filter.as_ptr(),
        lpstrTitle: title.as_ptr(),
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        Flags: OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_DONTADDTORECENT
            | OFN_EXPLORER,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        return match unsafe { CommDlgExtendedError() } {
            0 => Ok(None),
            e => Err(format!("Could not open the file picker ({e}).")),
        };
    }
    let len = file.iter().position(|&c| c == 0).unwrap_or(file.len());
    let path = PathBuf::from(OsString::from_wide(&file[..len]));
    if path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("exe"))
    {
        Ok(Some(path))
    } else {
        Err("Choose the game's .exe file.".into())
    }
}

#[test]
fn match_full_game_path() {
    let game = Path::new(r"D:\Games\A\play.exe");
    assert!(same_game(game, Path::new(r"d:\games\A\PLAY.EXE")));
    assert!(!same_game(game, Path::new(r"D:\Games\B\play.exe")));
    assert!(!same_game(game, Path::new("play.exe")));
}
