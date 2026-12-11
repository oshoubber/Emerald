# Emerald

## Automated Windows builds and releases

Each push to `master` tests and packages the Windows x64 executable. Download the **Emerald-Windows-x64** artifact from the [workflow run](https://github.com/oshoubber/Emerald/actions/workflows/windows-release.yml).

To publish, push a tag matching the version in `Cargo.toml` with a leading `v`. GitHub publishes the tested executable and a SHA-256 checksum. Release notes come from `docs/releases/<tag>.md` when present. The v0.2.0 public beta and versions with prerelease suffixes are marked as prereleases.

## Running Emerald

Emerald is an independent Windows x64 app for selected Razer devices. Open `dist\Emerald.exe`. The app needs no installer or browser. The full visual effects require an OpenGL 3.3 graphics driver.

X hides Emerald in the Windows tray. Minimize keeps it on the taskbar. Click the tray icon or reopen the desktop shortcut to restore the window. Right-click the tray icon to exit.

**Preferences → Pause Razer services** is optional. Exit Synapse first, then approve the Windows prompt. Emerald stops the Chroma SDK service, SDK server, diagnostics, Experience, Elevation and Gaming Services Updater where installed. These services stay disabled for all Windows users across restarts, including when Emerald is closed. Chroma integrations and Razer updates may be unavailable while paused. Drivers and Game Manager are left alone.

Switch it off to restore each service’s original startup mode and restart the ones that were running. Restore before removing Emerald. If you uninstall Synapse first, restore skips missing services. Emerald keeps the recovery record in the machine registry until restoration succeeds.

Choose a device on the left. Click the DPI reading for precise X and Y values. Connection and battery are read-only. Select ⓘ beside the connection status for device readings and notes. Changes stay pending until you apply them. Profiles in the top navigation can save and apply settings across devices.

The Base Station icon in `assets/headset-stand.svg` is adapted from [IcoSVG’s CC0 headphone stand](https://icosvg.com/icon/icosvg-headphone-stand). The native renderer draws its vector strokes at display scale.

Choose Lighting on a device. Apply changes sends lighting edits only. With no pending lighting edits, it reapplies the displayed effect, even on devices that cannot report it. Escape discards the selected device’s pending edits when no dialog or popup is open. Apply to all opens a review of the selected effect across connected devices. It skips incompatible devices and conflicting effects, and leaves brightness, audio and other settings alone. For legacy onboard effects each target keeps its own Wave speed unless you enable Copy speed. The confirmation lists the individual speeds. Devices start their animations separately. Open Preferences for the Clear–Matte glass slider, Aurora switch, Synapse status and credits.

Available settings depend on the model and connection. Synapse may interrupt device replies or override lighting. Unknown readings stay unset. Other models and firmware versions may require additional device support. Emerald does not yet replace every Synapse feature.

Emerald remembers the Wave speed for each device. Where adjustable, the initial speed is 75%. “Last sent” means Emerald remembers an acknowledged command and cannot read the current timing from the device. An external lighting app can override it. Launch with `--lighting` to open the selected device’s Lighting controls.

Emerald streams Rainbow Wave on a shared 25 Hz clock where supported. At 75%, three cycles take four seconds. At 50% a cycle takes two seconds and at 100% it takes one. These timings describe the software animation. Firmware timing varies by device.

Lighting continues in the tray. On exit, Emerald attempts to restore the previous onboard effect. Firefly V2 falls back to onboard Wave at 75%. Opening Synapse or Chroma interrupts active streams. A normal launch restores the selected setup. Use `--apply-wave-defaults` only for recovery. It overrides the selected setup for that launch and requests 75% Wave on eligible devices without changing brightness. It allows up to five minutes for a remembered mouse to wake.

Older profiles and devices without streaming support use firmware timing. It sends a delay of 80 at 50%, 53 at 75%, and 40 at 100%. [OpenRazer’s Wave implementation](https://github.com/openrazer/openrazer/blob/master/driver/razerchromacommon.c) documents the speed direction. The delay byte has no established conversion to the time between visible cycles on each model. Sharing a percentage does not guarantee synchronization.

### Onboard Rainbow Wave

The BlackWidow Elite and Base Station Chroma use a temporary onboard effect for quick Rainbow Wave. This avoids continuous USB writes for those two devices. Their animations can drift apart. Studio and other software effects still use streamed frames.

Set `EMERALD_STARTUP_TIMING=1` for a diagnostic launch. The startup log in `%TEMP%\Emerald-wave-<PID>.log` records acknowledgements and stream rates. Acknowledgement confirms that the device accepted a command. Check Windows Kernel-PnP Device Management event 1010 separately for disconnects.

## Basilisk V3 Pro

Once identified on a Mouse Dock Pro, the mouse stays in the sidebar while that dock is attached, including when Emerald restarts. If the mouse stops responding, Emerald keeps pending edits, hides stale readings and checks again while Devices is open and focused. A different confirmed pairing clears the remembered entry.

During streamed lighting, an empty dock slot pauses the mouse alone. Emerald checks the original dock every two seconds, including in the tray. It resumes on the shared animation clock after matching the mouse model and serial and checking the first frame acknowledgment. The [serial-number request](https://github.com/openrazer/openrazer/blob/master/driver/razerchromacommon.c#L50-L55) distinguishes the mouse from the dock. The stream holds the serial in memory only. A replacement mouse, removal of the dock, an unverifiable identity or repeated USB errors can require a fresh Apply. The optional read-only test `cargo test --release dock_mouse_identity_live -- --ignored` simulates a missing slot between real identity checks.

Performance includes the Low Power Mode battery threshold (5–100% in 5% steps). It applies wirelessly at up to 1,000 Hz. Customize shows the active onboard profile, wheel mode, Smart-Reel, scroll acceleration and 13 controls on each of the Standard and Hypershift layers. Select a button in the text list and pick an assignment. Customized actions are highlighted. Apply changes in Customize to write those edits. Emerald checks the stored and effective assignments and protects standalone primary click and unrecognized values. If an assignment changed since the edit was staged or saved to a profile, refresh and create the edit again.

HyperSpeed pairing opens instructions and can launch the installed Synapse 4 app. [Razer’s pairing utility](https://mysupport.razer.com/app/answers/detail/a_id/6188) handles receiver and dock pairing. Button actions specific to Synapse software and its macros are outside the onboard assignment editor.

## Automatic lighting shutoff

Under Devices → Lighting → Switch off lighting, choose whether this device should go dark when Windows turns the display off, after 1–60 minutes of inactivity, or both. Save the rule for each device separately. Inactivity means time since the last input in your Windows session. With both conditions enabled, the lights stay off until neither applies. Emerald needs to be running, including in the tray.

Emerald preserves the stream or temporarily changes the device's lighting. Some devices cannot report their original brightness or effect. If Emerald cannot safely restore the lights, it reports the problem. For Firefly V2, apply a brightness level in Emerald before enabling the rule if necessary.

When Windows ends the session for shutdown or restart, Emerald attempts to switch off the Mouse Dock Pro's own light without changing the saved profile. This requires Emerald to be running and the dock to respond before Windows stops USB communication. The dock may relight if its firmware resets while USB power remains available.

## Saving a profile

Every device starts with a Default profile. **Save** updates it with available settings and pending edits. **Save as new** creates another named profile. Saving is local and sends no device commands. In Profiles, use **New setup** to link one profile per device. Choose a **Current setup** to apply it now and restore it on launch. Select **None** to stop automatic restoration. Updating a linked profile changes what the setup applies next time.

## Additional lighting effects

The BlackWidow Elite, Basilisk V3 Pro, Mouse Dock Pro, Firefly V2, Base Station Chroma and Seiren V3 Chroma offer nine additional effects when their lighting interface is available. Choose one under Lighting and use Apply changes or Apply to all. The Goliathus Extended Chroma keeps its basic onboard effects.

- Audio Meter fills from green to red with the peak level of the default Windows playback device. Silence leaves the lights dark. Emerald reads only the level and does not record audio.
- Fire animates warm flickering flames.
- Reactive lights individual BlackWidow keys using the [extended matrix Reactive command](https://github.com/openrazer/openrazer/blob/master/driver/razerchromacommon.c). On the other devices, clicks from any Windows mouse trigger a flash in your chosen color. This samples mouse button state during the effect and may miss very short clicks.
- Starlight fades individual LEDs in and out in your chosen color.
- [Ripple](https://dl.razer.com/master-guides/RazerSynapse3/BlackWidowElite-00000552-en.pdf#page=22) draws overlapping rings in your chosen color. On the BlackWidow, each ring begins at the corresponding ANSI key position. While active, Emerald samples Windows key states across keyboards, including when minimized. It keeps held states and up to 24 short-lived light positions in memory and saves no keystrokes. Very short taps can be missed. Both Enter keys share an origin. Fn, remapped keys and alternate layouts may be missing or mapped differently. Mouse clicks trigger rings on other supported devices.
- [Wheel](https://www.razer.com/gb-en/chroma) rotates a rainbow around the device.
- Radiate sends automatic pulses outward from the center in your chosen color.
- [Ambient Awareness](https://mysupport.razer.com/app/answers/detail/a_id/6261) follows the colors of your primary display, including in the tray. Devices share a low-resolution sample in memory. Nothing is saved or sent over the network. Protected content may appear black. Switch effects or quit Emerald to stop sampling.
- Tidal moves mirrored rainbow bands toward and away from the center, following the movement described in [Razer’s lighting guide](https://dl.razerzone.com/master-guides/RazerSynapse4/HUNTSMANV3TENKEYLESS8KHZ-00000741-en.pdf#page=24).

These are Emerald implementations with their own animation timings. Apart from keyboard Reactive, they use the same temporary frames and tray behavior as Rainbow Wave. Close Synapse and keep Emerald running for these effects.

## BlackWidow Elite

In Customize, select a key on the US ANSI diagram or find it by name. Choose a keyboard key, mouse button or scroll direction, saved macro, saved profile or keyboard lighting effect. You can also disable the key. Choose a hold key for Hypershift (initially Caps Lock) to access a second layer. Fn, Pause and Num Lock are unavailable as software triggers.

Assignments and Snap Tap pairs are saved locally. The **Snap Tap** switch takes effect immediately and keeps its editable pairs. Automatic setup restoration leaves system-wide keyboard controls off at launch. Enable them in Customize or explicitly apply a profile with those controls enabled. Ctrl + Shift + Esc stops them.

These are Windows software rules. They affect every keyboard while the Elite is connected and Emerald is running, including in the tray. Disconnect detection can take two seconds. Raw input games and elevated apps can bypass these controls. The mouse and keyboard use independent Hypershift layers. The game-only option applies to Gaming Mode. Choose a game's executable to include windowed games and exclude other full-screen apps. An empty game list uses Windows full-screen detection. Snap Tap gives the most recently pressed key in a pair priority and resumes the other if still held. Check your game’s rules before using it.

A macro, profile or lighting assignment runs once when you release the key. A macro assigned to a key can be saved without a global shortcut. Choose unique names for macros and profiles. If you rename or delete one, update the key assignment. A lighting assignment targets the keyboard. Use a saved profile to switch effects across devices.

## Seiren V3 Chroma

Audio controls microphone gain and mute, headphone jack volume and mute, gain control, high-pass filter and noise gate. Open Windows Sound from the sample rate row to access the endpoint’s format settings. Controls includes the dial, extra tap gestures, radio voice EQ and indicator switches. Edits take effect when applied. Emerald reads endpoint controls without recording audio or enabling playback routes. Custom tap assignments and stream mixing still require Synapse. See [Razer’s microphone guide](https://dl.razerzone.com/master-guides/RazerSynapse3/SEIRENV3CHROMA-00001391-en.pdf#page=15).

Lighting uses the 64-byte control report and verifies the returned mode. When running an onboard effect, the microphone manages its own Wave speed. Its firmware reports no delay and can vary the effect with sound, as described in [OpenRazer’s hardware test](https://github.com/openrazer/openrazer/pull/2896#issuecomment-6405493740).

Profiles, macros and preferences are saved under `%LOCALAPPDATA%\Emerald Devices`. Before its first save, Emerald can read existing Luma preferences without changing the original file.

## Build on Windows

Install stable Rust for x64 MSVC, the Visual Studio C++ build tools, the Windows SDK and PowerShell 7. In this folder, run

```powershell
cargo fetch --locked
.\package.ps1
```

The script refreshes credits, tests, builds and verifies the portable executable. When updating an existing installation, it exits and relaunches Emerald automatically. Finish device writes and save any pending edits first. Tests that change device settings are skipped. Run `dist\Emerald.exe --inspect | Out-String` in PowerShell for read-only discovery.

### Memory

Large center icons use the same Windows glyph outlines as the sidebar. Emerald uploads one tightly sized texture per visited symbol type and releases its CPU bitmap. Resizing replaces the cached resolution for that type. Small text uses an atlas up to 2048 pixels wide, with glyphs rasterized on demand. The font definitions and rasterizer share immutable Segoe data. These limits leave the Aurora and glass render targets unchanged.

Run `.\qa\measure-cpu.ps1` to check resident RAM (working set), private resident RAM and private committed memory on 64-bit Windows. Resident RAM includes shared code. Private commit includes allocations that need not be resident. The peak working set covers the entire session. Compare the same window state, device count and time since startup where possible.

On December 4, the prior tray session measured 141.8 MiB resident, 106.1 MiB private resident and 193.0 MiB private commit. With all six Wave devices streaming after the update, the tray measured 88.8, 53.9 and 90.3 MiB respectively. The open unfocused and taskbar samples also measured 53.9 MiB private resident. Session ages differed. During a separate five-second focused redraw test before the mouse woke, the five active streams ran alongside 239.9 UI draws per second at 53.4 MiB private resident.

### Window performance

With six Rainbow Wave streams on the 16-thread test PC, the continuous redraw test on the open, unfocused app measured 1.60% CPU and 240 UI draws per second. The previous timing policy in the same build measured 3.43% and 222.4 draws per second. The 99th percentile draw interval improved from 5.88 ms to 4.73 ms. Tray CPU averaged 0.02% with zero UI draws. These are short samples from this PC.

Focused idle Aurora targets 60 draws per second. Sparkles alone and visible unfocused Aurora target 30. Neither animates in the tray or when minimized. Idle deadlines compensate for the predicted frame duration that egui subtracts. During rapid repaints the Windows event loop uses a high-resolution timer and the current monitor's refresh interval. Frame start deadlines absorb small timer overshoots. After a stall or an idle interval the schedule restarts. OpenGL swap waiting is disabled for the composited desktop window. Aurora reuses its backdrop between updates while controls can animate at the full draw rate.

For a continuous repaint comparison, launch with `EMERALD_MOTION_TEST=2` and immediately run `.\qa\measure-cpu.ps1 -PacingTest`. The first 16 seconds use the old post-paint wait and OpenGL VSync. The remaining test uses the normal event timer. Both phases use the same scene and renderer. The script reports process CPU and UI draws per second and returns the app to the tray. The optional timing summary in `%TEMP%\Emerald-timing-<PID>.txt` counts UI intervals exceeding 6.25 ms, or 1.5 refresh intervals at 240 Hz. Displayed frame times and input latency are outside this test.

The Windows event loop in `vendor/eframe/src/native/run.rs` differs from eframe 0.31.1. It waits for the next event or deadline after requesting a redraw. Windows sometimes suppresses redraws on hidden windows, so explicit background wakeups deliver a paint message to process device replies and shutdown. The app skips UI construction in both the tray and the taskbar. Lighting runs independently. Keep this behavior when updating eframe. Upstream provenance is recorded in `vendor/eframe/.cargo_vcs_info.json`.

Run `.\qa\measure-cpu.ps1` for a passive sample. It checks the actual app window, excluding the tray host and winit helper. CPU is process CPU time divided by elapsed time and logical processor count. The UI draw counter measures application passes, which can differ from frames displayed. Use `-Cycle` to show, minimize, then hide Emerald. For a short render test, launch with `EMERALD_MOTION_TEST=1` in the process environment and immediately run the script with `-StartupMotionTest`. This keeps open-window motion active without keyboard or mouse input for 24 seconds, then requests continuous redraws for 10 seconds. Ordinary launches do not run this test.

## Source layout

- `src/app` contains pages, dialogs and shared controls.
- `src/hardware` contains device protocols, HID transport and opt-in hardware tests.
- `src/graphics` contains rendering and shaders. The saved Atlas crystal in `src/graphics/crystal` is included only in test builds.
- `src/windows` contains window behavior, Synapse integration and foreground game detection.
- `src/keyboard` contains the software keyboard rules, input handling and tests.
- `src/model.rs`, `service.rs`, `storage.rs` and `macros.rs` contain shared device types, the worker, persistence and macro playback.

The device light and particles are native interpretations of Aceternity UI’s [Lamp](https://ui.aceternity.com/components/lamp-effect) and [Sparkles](https://ui.aceternity.com/components/sparkles). Sparkles animate independently of Aurora. They pause with Windows reduced motion or when the app loses focus, and leave the key editor unobstructed. The interface palette is derived in OKLCH from the Emerald mark and lives in `src/graphics/palette.rs`.
