#Requires -Version 7.4
# Disposable versions with the real Windows UI, worker, helper, lock and startup handshake.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/..").Path
$token = [guid]::NewGuid().ToString()
$copy = Join-Path $root "target/update-$token"
New-Item -ItemType Directory -Path $copy | Out-Null
foreach ($item in 'src','assets','vendor','Cargo.toml','Cargo.lock','build.rs','scripts') {
    Copy-Item -LiteralPath (Join-Path $root $item) -Destination $copy -Recurse
}
function Edit-Fixture([string]$File, [string]$Before, [string]$After) {
    $source = Get-Content -Raw -LiteralPath $File
    if (!$source.Contains($Before)) { throw "Outdated fixture at $File ($Before)" }
    Set-Content -NoNewline -LiteralPath $File -Value $source.Replace($Before,$After)
}
Push-Location $copy
try {
    Write-Host "Isolated update tests in $copy"
    New-Item -ItemType Directory -Path dist,v0.99.2 | Out-Null
    Copy-Item "$PSScriptRoot/update-net.rs" src/updater/net.rs -Force
    Edit-Fixture src/windows/tray.rs '71b57cb9-22c2-4710-88ec-54ee6139501e' $token
    Edit-Fixture src/windows/tray.rs 'SetForegroundWindow(state.window);' 'let _ = SetForegroundWindow;'
    Edit-Fixture src/windows/tray.rs 'ShowWindow(state.window, command);' 'let _ = command; ShowWindow(state.window, 8);'
    Add-Content src/windows/tray.rs @'
pub fn exercise_tray() {
    hide(TRAY.get());
    assert!(background() && TRAY.get().needs_icon);
    let host=TRAY.get().host as usize;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(550));
        unsafe {PostMessageW(host as HWND,ACTIVATE,0,0)};
    });
}
'@
    Edit-Fixture src/main.rs 'if snapshot && std::env::var_os("EMERALD_OFFSCREEN").is_some()' 'if true'
    Edit-Fixture src/main.rs 'centered: !snapshot || std::env::var_os("EMERALD_OFFSCREEN").is_none(),' 'centered: false,'
    Edit-Fixture src/main.rs 'let result = updater::handoff::helper' 'if std::env::var("EMERALD_CASE").as_deref()==Ok("handoff") {std::process::exit(19);} let result = updater::handoff::helper'
    Edit-Fixture src/app/mod.rs 'let isolated_capture = controller_demo' 'let isolated_capture = true || controller_demo'
    Edit-Fixture src/app/mod.rs 'if controller_demo {' 'if true {'
    Edit-Fixture src/app/mod.rs 'let data = if isolated_capture {' 'let data = if false {'
    Edit-Fixture src/app/mod.rs 'isolated_capture || std::env::var_os("EMERALD_SNAPSHOT").is_some(),' 'false,'
    Edit-Fixture src/main.rs 'let snapshot =' @'
    if std::env::args().any(|a| a=="--update-start") && std::env::var_os("FAIL_NEW").is_some() {
        std::process::exit(18);
    }
    let snapshot =
'@
    Edit-Fixture src/app/frame.rs 'self.poll_updates(ctx);' 'self.poll_updates(ctx); self.exercise_update(ctx, now);'
    Add-Content src/app/updates.rs @'
impl App {
    pub(super) fn exercise_update(&mut self,ctx:&Context, now:f64) {
        let dir=std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
        let v=env!("CARGO_PKG_VERSION");
        assert!(self.prefs.profiles.iter().any(|p|p.name=="Fixture"));
        let mode=std::env::var("EMERALD_CASE").unwrap();
        let finish=|s:&str|{
            std::fs::write(dir.join("result"),s).unwrap();
            crate::windows::tray::exit_for_update(ctx);
        };
        if mode=="offline" || mode=="optout" {
            if now>1.4 {
                assert!(self.updates.view.phase==Phase::Idle);
                assert_eq!(self.updates.view.automatic,mode=="offline");
                finish(v);
            }
            return;
        }
        if std::env::args().any(|a| a=="--update-start" || a=="--update-rollback") {
            if now>1.3 {
                std::fs::write(dir.join("result"),v).unwrap();
                crate::windows::tray::exit_for_update(ctx);
            }
            return;
        }
        if self.updates.view.phase == Phase::Restarting && !self.updates.exiting {
            // Hold the handoff past its 280 ms grace period. Release it only once
            // the updater has actually waited, without simulating a second click.
            static DRAINED: AtomicBool = AtomicBool::new(false);
            if self.updates.waiting_for_device {
                DRAINED.store(true, Ordering::Relaxed);
            }
            self.busy = !DRAINED.load(Ordering::Relaxed);
            return;
        }
        if let Phase::Failed(ref msg)=self.updates.view.phase {
            std::fs::write(dir.join("result"),msg).unwrap();
            crate::windows::tray::exit_for_update(ctx);
        } else if self.updates.view.phase==Phase::Available && now>0.4 {
            static HIDDEN:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
            if mode=="upgrade" && !HIDDEN.swap(true,Ordering::Relaxed) {
                crate::windows::tray::exercise_tray();
                return;
            }
            if self.updates.waiting_for_device {
                assert!(self.updates.blocked.is_none());
                self.writing=false;
                return;
            }
            self.glass_preview=Some(45);
            self.begin_update(ctx);
            assert!(self.updates.blocked.is_some());
            self.glass_preview=None;
            self.writing=true;
            self.begin_update(ctx);
            assert!(self.updates.waiting_for_device && self.updates.blocked.is_none());
        }
    }
}
'@
    Edit-Fixture Cargo.toml 'name = "Emerald"' 'name = "EmeraldUpdateTest"'
    $v = (Select-String -Path Cargo.toml -Pattern '^version = "([^"]+)"').Matches[0].Groups[1].Value
    # Only the fixture process receives a temporary signing key.
    $key = node -e "const c=require('crypto'),k=c.generateKeyPairSync('ed25519');require('fs').writeFileSync('assets/update.pub',k.publicKey.export({format:'der',type:'spki'}).subarray(-32));process.stdout.write(k.privateKey.export({format:'der',type:'pkcs8'}).toString('base64'))"
    if ($LASTEXITCODE) {throw 'Fixture key generation failed'}
    foreach ($next in '0.99.1','0.99.2') {
        Edit-Fixture Cargo.toml "version = `"$v`"" "version = `"$next`""
        $lock = (Get-Content -Raw Cargo.lock).Replace("`r","")
        Set-Content Cargo.lock -NoNewline -Value $lock
        Edit-Fixture Cargo.lock "name = `"emerald`"`nversion = `"$v`"" "name = `"emerald`"`nversion = `"$next`""
        cargo build --release --offline --locked --target-dir "$root/target" --quiet
        if ($LASTEXITCODE) {throw 'Fixture build failed'}
        $v = $next
        Copy-Item "$root/target/release/EmeraldUpdateTest.exe" "$next.exe"
    }
    Copy-Item 0.99.2.exe dist/Emerald.exe
    $si = [Diagnostics.ProcessStartInfo]::new((Get-Command node).Source,'scripts/sign-update.mjs v0.99.2')
    $si.WorkingDirectory=$copy
    $si.UseShellExecute=$false
    $si.CreateNoWindow=$true
    $si.Environment['EMERALD_UPDATE_KEY']=$key
    $sign = [Diagnostics.Process]::Start($si)
    $sign.WaitForExit()
    if($sign.ExitCode){throw 'Signing failed'}
    Copy-Item dist/* v0.99.2/
    Set-Content latest -Value '{"draft":false,"prerelease":false,"tag_name":"v0.99.2","assets":[{"name":"Emerald.exe","state":"uploaded"},{"name":"update.json","state":"uploaded"},{"name":"update.json.sig","state":"uploaded"}]}'
    foreach ($case in 'offline','optout','upgrade','rollback','handoff','truncated') {
        $homeDir = Join-Path $copy "$case profile"
        New-Item -ItemType Directory -Path "$homeDir/Emerald Devices" | Out-Null
        $prefs = "$homeDir/Emerald Devices/preferences.json"
        Set-Content $prefs '{"profiles":[{"name":"Fixture","assignments":{}}],"matte":32,"flat_preview":true}'
        $unchanged=(Get-FileHash $prefs).Hash
        $dest = "$homeDir/My Emerald.exe"
        Copy-Item 0.99.1.exe $dest
        if ($case -eq 'truncated'){ Set-Content v0.99.2/Emerald.exe 'partial payload' }
        $argsForTest = @{LOCALAPPDATA=$homeDir; EMERALD_QA=$copy; EMERALD_CASE=$case; FAIL_NEW=$null; EMERALD_SNAPSHOT=$null}
        if ($case -eq 'offline') { $argsForTest.EMERALD_QA=$homeDir }
        if ($case -eq 'optout') { Set-Content "$homeDir/Emerald Devices/updates.json" '{"automatic":false,"checked":0,"offer":null}' }
        if ($case -eq 'rollback') { $argsForTest.FAIL_NEW='1' }
        $process = Start-Process -FilePath $dest -ArgumentList '--settings' -PassThru -WorkingDirectory $homeDir -WindowStyle Hidden -Environment $argsForTest
        $end = [datetime]::UtcNow.AddSeconds(35)
        while (!(Test-Path "$homeDir/result") -and [datetime]::UtcNow -lt $end) { Start-Sleep -Milliseconds 150 }
        if (!(Test-Path "$homeDir/result")){throw "Timeout during $case, initial PID $($process.Id)"}
        $result=Get-Content "$homeDir/result" -Raw
        $expected=if ($case -eq 'upgrade'){'0.99.2'}else{'0.99.1'}
        if ($case -eq 'truncated') {
            if ($result -notmatch 'incomplete') {throw $result}
        } elseif ($case -eq 'handoff') {
            if ($result -notmatch 'handoff') {throw $result}
        } elseif ($result -ne $expected){throw "$case returned $result"}
        if ((Get-FileHash $dest).Hash -ne (Get-FileHash "$expected.exe").Hash -or (Get-FileHash $prefs).Hash -ne $unchanged){throw 'EXE or settings mismatch'}
        Start-Sleep -Milliseconds 900
        if (Get-Process | Where-Object {$_.Path -like "$homeDir*"} ) {throw 'Fixture processes still running'}
        Write-Host "$case passed with $result"
    }
} finally { Pop-Location }
