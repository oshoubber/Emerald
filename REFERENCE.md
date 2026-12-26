# Emerald

## Automated Windows builds and releases

Each push to `master` tests and packages the Windows x64 executable. Download the **Emerald-Windows-x64** artifact from the [workflow run](https://github.com/oshoubber/Emerald/actions/workflows/windows-release.yml).

Push a tag matching the version in `Cargo.toml` with a leading `v`. GitHub publishes the tested executable and a SHA-256 checksum. Stable releases include a [signed update manifest](docs/updates.md). Release notes come from `docs/releases/<tag>.md` when present. The v0.2.0 public beta and versions with prerelease suffixes are marked as prereleases.

## Running Emerald

Emerald is an independent Windows x64 app for selected Razer devices. Open `dist\Emerald.exe`. The app needs no installer or browser. The full visual effects require an OpenGL 3.3 graphics driver.

X hides Emerald in the Windows tray. Minimize keeps it on the taskbar. Click the tray icon or reopen the desktop shortcut to restore the window. Right-click the tray icon to exit.

**Settings → Pause Razer services** is optional. Turn it on to request a normal exit from Synapse and Chroma, then approve the Windows prompt. If an app stays open, use **Exit All Apps** from the Razer tray and retry. Canceling the prompt leaves startup settings unchanged. Closed apps stay closed. Emerald saves and removes the Razer App Engine sign-in entry for your Windows account. It stops and disables Chroma SDK, SDK Server, diagnostics, Experience, Elevation, Gaming Services Updater and Game Manager Service 3 for all users where installed. This persists across restarts even when Emerald is closed. Chroma integrations and Razer updates may be unavailable while paused. Drivers are untouched.

Switch it off from the same Windows account to restore the original sign-in command, each service’s startup mode and the services that were running. Restore before removing Emerald. If you uninstall Synapse first, Emerald skips missing services and the uninstalled launcher. It preserves replacement sign-in entries. The service backup is stored in the machine registry and the sign-in backup in the user registry. If you see **Partly paused** after upgrading, switch off and on again to include the additional components.

Choose a device on the left. Click the DPI reading for precise X and Y values. Connection and battery are read-only. Select ⓘ beside the connection status for device readings and notes. Changes stay pending until you apply them. Profiles in the top navigation can save and apply settings across devices.

The Base Station icon in `assets/headset-stand.svg` is adapted from [IcoSVG’s CC0 headphone stand](https://icosvg.com/icon/icosvg-headphone-stand). The native renderer draws its vector strokes at display scale.

Choose Lighting on a device. **Apply changes** sends lighting edits only. After confirmation the checkmark fades and the buttons stay hidden until you edit a setting. Select the current effect again to reapply or share it at its current speed. Devices that cannot confirm their effect may still offer a retry. Escape discards the selected device’s pending edits when no dialog or popup is open.

The original Mouse Dock has one lighting zone. Mouse Dock Pro and Mouse Dock V2 Pro each have eight Studio zones. Support for the original dock and V2 Pro is experimental. Paired mouse discovery and automatic switch-off are specific to Mouse Dock Pro.

**Apply to all** opens a review of the selected effect across connected devices. It skips incompatible devices and conflicting effects, and leaves brightness, audio and other settings alone. For legacy onboard effects each target keeps its own Wave speed unless you enable Copy speed. The confirmation lists the individual speeds. Devices start their animations separately. Open Preferences for the Clear–Matte glass slider, Aurora switch, Synapse status and credits.

Available settings depend on the model and connection. Synapse may interrupt device replies or override lighting. Unknown readings stay unset. Other models and firmware versions may require additional device support. Emerald does not yet replace every Synapse feature.

Emerald remembers the Wave speed for each device. Where adjustable, the initial speed is 75%. “Last sent” means Emerald remembers an acknowledged command and cannot read the current timing from the device. An external lighting app can override it. Launch with `--lighting` to open the selected device’s Lighting controls.

Emerald streams Rainbow Wave on a shared 25 Hz clock where supported. At 75%, three cycles take four seconds. At 50% a cycle takes two seconds and at 100% it takes one. These timings describe the software animation. Firmware timing varies by device.

Lighting continues in the tray. On exit, Emerald attempts to restore the previous onboard effect. Firefly V2 falls back to onboard Wave at 75%. Opening Synapse or Chroma interrupts active streams. A normal launch restores the selected setup. Use `--apply-wave-defaults` only for recovery. It overrides the selected setup for that launch and requests 75% Wave on eligible devices without changing brightness. It allows up to five minutes for a remembered mouse to wake.

Older profiles and devices without streaming support use firmware timing. It sends a delay of 80 at 50%, 53 at 75%, and 40 at 100%. [OpenRazer’s Wave implementation](https://github.com/openrazer/openrazer/blob/master/driver/razerchromacommon.c) documents the speed direction. The delay byte has no established conversion to the time between visible cycles on each model. Sharing a percentage does not guarantee synchronization.

### Onboard Rainbow Wave

Matrix keyboards with native Wave support and the Base Station Chroma use a temporary onboard effect for quick Rainbow Wave. This avoids continuous USB writes for those devices. Their animations can drift apart. Studio and other software effects still use streamed frames.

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

## Recording a macro

1. Open **Macros → New macro** and name the recording.
2. Choose the mouse input and delay settings. Click **Record**, then Alt+Tab to your game during the three-second countdown. Emerald records keys and your selected mouse actions in the window that has focus when the countdown ends. Avoid entering private information during a take.
3. Switch back to Emerald to finish and review the recording. Changing to any other window also ends the take. You can still record inside Emerald and use **Stop recording** or **Esc**.
4. Select an event to insert an input or delay after it. Use the arrows to move events, edit delays in milliseconds and set **Repeat** from 1 to 100. **Record** appends another take. Older macros open as editable events.
5. Choose an assignment and **Save macro**. Enable **Shortcuts** on the Macros page for this session. Hold **F12** to cancel playback. Changing the foreground window also stops it.

![Macro editor with an example mouse drag, delays and two assignments](docs/macros.png)

**Mouse input** defaults to movement, clicks and scrolling together. Choose **Clicks & scrolling** to leave the pointer in place, or **Keyboard only** to ignore mouse actions.

With movement enabled, **From pointer position** replays pixel distances from the current pointer. **Raw movement (games)** records mouse deltas even when a game locks the pointer. Windows may scale them during playback. **Fixed screen positions** uses desktop coordinates. **Positions in window** measures from the recording window’s content area and replays relative to the playback window. Fixed delays apply between events and preserve the motion within each path. **No delays** also removes timing within paths.

**Set device key or button** learns a key, a standard mouse button or a wheel direction from the device you press. It keeps the original action and triggers the macro on release or scroll outside Emerald. Windows must expose the input and identify the device. For example, a Tartarus key can be distinguished from the same letter on a keyboard with a different product ID. Identical models sharing a vendor and product ID use the same assignment.

**Set keyboard shortcut** works across keyboards. To replace a button action on the Basilisk V3 Pro, choose a macro with a compatible keyboard shortcut in **Customize** and apply the change. The mouse sends that shortcut even when Emerald is closed. If you change the shortcut, update the button too. Recognized Razer keyboards and keypads can also run a macro by name from **Customize** without a global shortcut.

Recordings stay in the editor until saved. Each take stops after five minutes or when it reaches the event or path limit. A macro can hold up to 4,096 events and 30,000 mouse samples. Device assignments store the vendor ID, product ID and input, without a serial number.

## Saving a profile

Open **Profiles** to see one row per device. A mint name means the profile matches the device’s current settings. If several match, Emerald prefers the profile linked to your current setup, then **Default**. If Emerald cannot confirm a match, the row shows how many profiles are saved. Pending changes appear in amber.

Select a device to see its settings and saved profiles. **Apply** loads a profile on that device. **Save to Default** updates the device’s Default profile with available settings and pending edits. **Save as new** creates a named copy. Saving is local and sends no device commands.

Use **New setup** to link one profile per device. Choose a **Current setup** to apply it now and restore it on launch. Select **None** to stop automatic restoration. Updating a linked profile changes what the setup applies next time.

![Device profiles with the mouse expanded and a linked Gaming setup](docs/profiles.png)

When applying a setup or device profile, watch the right side of its card. A spinner changes to a green check when all changes are confirmed. Select **Details** on a yellow warning to see skipped or unconfirmed changes.

## Lighting Studio

Studio opens in **Focus** on one device. Pick another device along the top, select a key or light, then choose **+ Add layer** and an effect. Drag to highlight a region or Ctrl-click individual zones to add or remove them. **Ctrl+A** selects every key or zone on the focused device. In **Desk view** it selects all devices. **Layers** shows the stack for this device. You can add another layer there, change its order, blend or opacity, or select **Base effects** to edit the lighting underneath.

Choose **Desk view** to work across devices. Selecting zones across devices creates an editable layer on each device when you choose **+ Add layer**. The right panel lists layers with the top effect drawn last. Drag a handle to reorder layers, use the eye to hide a layer, or use **…** to move or remove it. **Expand** gives the list the whole panel. Select a layer to return to its settings.

Use **Edit base** to change the original lighting underneath the stack. Older scenes keep their original per-zone assignments. Select **Focus** to return to one device.

**Blend & intensity** lets you set the effect intensity, layer opacity and blend mode.

- **Normal** replaces the underlying color at full opacity.
- **Screen** lets light show through dark parts of the effect. Ripple and Reactive use it by default.
- **Add** brightens each color channel up to its maximum.
- **Multiply** darkens the underlying colors.

For a wave with one steady key, set Rainbow Wave on the keyboard, select P, then choose **+ Add layer → Solid color**. Press **Ctrl+A** in keyboard Focus and add a Ripple above it.

Studio previews lighting automatically unless Windows animations are turned off. **Stop preview** freezes the canvas and **Preview** resumes it. Both views share playback. Input and audio are simulated on screen. **Save** stores the scene locally. **Apply scene** sends it immediately to the included devices. Disconnected devices and devices with pending lighting edits in Devices are skipped. Keep Emerald running for layered effects. The Goliathus Extended has one lighting zone.

## Additional lighting effects

Matrix keyboards, the Basilisk V3 Pro, Mouse Dock Pro, Firefly V2, Base Station Chroma and Seiren V3 Chroma offer nine additional effects when their lighting interface is available. Choose one under Lighting and use Apply changes or Apply to all. The Goliathus Extended Chroma keeps its basic onboard effects.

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

## Keyboard and keypad customization

Every catalogued keyboard and keypad can use software controls when Windows exposes a Razer keyboard input. The key picker lists Windows inputs. Some models have fewer keys, a different layout or special buttons that do not send standard keys. Lighting depends on the model and connection. All lighting-capable keyboard connections appear in Studio. A key map uses ANSI positions. Where only the LED coordinates are known, use the numbered grid to locate lights. Zone keyboards control groups of keys together. A whole-keyboard device offers its onboard effects without a layer stack. Hardware with no supported lighting interface keeps its software controls.

Check the [connection table](docs/lighting-compatibility.md) for your USB ID. New layouts are experimental. To test a layout, try a solid color on a single key before building a scene. Extra underglow and wrist-rest rows are outside the key map.

In Customize, select a key on the US ANSI diagram or find it by name. Choose a keyboard key, mouse button or scroll direction, saved macro, saved profile or keyboard lighting effect. You can also disable the key. Choose a hold key for Hypershift (initially Caps Lock) to access a second layer. Fn, Pause and Num Lock are unavailable as software triggers.

To repeat a click, select **V → Mouse → Left click**. Under **Turbo**, choose **While held** to stop on release or **Fixed count** for 2–100 clicks per press. The interval sets the time between clicks, from 20 to 1,000 ms. Choose **Assign**, then **Apply changes**. For keyboard output, select the destination key first and open **Turbo** beside the key layout selector. **Standard** restores normal behavior.

A new press restarts an unfinished burst. Emerald cancels repeats if the target window changes, the computer sleeps or keyboard controls stop.

Assignments and Snap Tap pairs are saved locally. The **Snap Tap** switch takes effect immediately and keeps its editable pairs. Automatic setup restoration leaves system-wide keyboard controls off at launch. Enable them in Customize or explicitly apply a profile with those controls enabled. Ctrl + Shift + Esc stops them.

These are Windows software rules. They affect every keyboard while a supported keyboard is connected and Emerald is running, including in the tray. Disconnect detection can take two seconds. Raw input games and elevated apps can bypass these controls. The mouse and keyboard use independent Hypershift layers. The game-only option applies to Gaming Mode. Choose a game's executable to include windowed games and exclude other full-screen apps. An empty game list uses Windows full-screen detection. Snap Tap gives the most recently pressed key in a pair priority and resumes the other if still held. Check your game’s rules before using it.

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

### Device previews

Choose **2D** or **3D** below a device preview. Emerald remembers one choice for all devices. In 2D, the preview shows a still of the model from above, or from the front for upright devices. Mouse customization opens as a list. Switching back to 3D restores your previous map or list preference. Drag a model to rotate it and release to ease it back into place.

Previews use a shared model for each family. For example, the BlackWidow V4 Pro has a macro column and dial, while smaller keyboards omit the number pad. Headset ear cups, microphone bodies and mouse shapes vary by family. Emerald uses the catalog identity and, for unfamiliar devices, the USB product name when available. Unidentified hardware gets a neutral module. A device icon remains available if the graphics driver cannot render a preview.

For a recognized Wolverine, switch between **Front** and **Rear**. Hover over a control in the model or button map to locate it. Selected [V3 and V4 PC connections](docs/wolverine.md) include experimental onboard controls. Run `Emerald.exe --demo-wolverine --device=0a7c --customize` for the V4 Tournament Edition or `Emerald.exe --demo-wolverine` for the V3 Pro. Changes last only for the demo session.

These illustrations do not determine hardware support. Button assignments, Studio zones and settings still use the device's own capabilities. A connected headset may have a preview with no editable controls.

On compatible GPUs the 3D view uses 4× multisample anti-aliasing to smooth the edges of the geometry, including the thin illuminated rims on mats. Emerald then averages four samples from the rendered texture and blends the glow into the remaining color range. If the GPU cannot provide the multisample buffers, the preview falls back to supersampling alone. Switching to 2D releases the multisample storage.

To reproduce the [device gallery](docs/gallery/README.md) and README screenshots with simulated devices, run these commands from the repository root in PowerShell 7.

```powershell
cargo build --locked --release --features visual-fixtures
.\qa\check-layouts.ps1 -Only GalleryKeys,GalleryMice,GalleryAudio,GalleryDesk,GalleryHardware,GalleryControllers,Wolverine,WolverineBack,Buttons,Desk,ProfileOpen
```

The script saves compact and regular captures in `qa/results/layouts`. The documentation uses the regular captures.

### Memory

Emerald keeps one device mesh on the GPU at a time. In 2D it renders a single image, releases the mesh and depth buffer, then reuses that image even when the window resizes. Small text uses an atlas up to 2048 pixels wide, with glyphs rasterized on demand. The font definitions and rasterizer share immutable Segoe data.

Run `.\qa\measure-cpu.ps1` to check resident RAM (working set), private resident RAM and private committed memory on 64-bit Windows. Resident RAM includes shared code. Private commit includes allocations that need not be resident. The peak working set covers the entire session. Compare the same window state, device count and time since startup where possible.

On December 4, the prior tray session measured 141.8 MiB resident, 106.1 MiB private resident and 193.0 MiB private commit. With all six Wave devices streaming after the update, the tray measured 88.8, 53.9 and 90.3 MiB respectively. The open unfocused and taskbar samples also measured 53.9 MiB private resident. Session ages differed. During a separate five-second focused redraw test before the mouse woke, the five active streams ran alongside 239.9 UI draws per second at 53.4 MiB private resident.

### Window performance

To compare preview costs on Windows, run `cargo build --release --features visual-fixtures` followed by `.\qa\measure-view.ps1 -Gpu`. The script renders a simulated Basilisk offscreen and samples its Windows 3D engine counter, CPU, memory and draw rate. It compares focused 3D, focused 2D, unfocused 3D and the 3D button map at the same window size. The idle rates differ by design. Compare GPU percentages on the same machine at the same display scaling.

With six Rainbow Wave streams on the 16-thread test PC, the continuous redraw test on the open, unfocused app measured 1.60% CPU and 240 UI draws per second. The previous timing policy in the same build measured 3.43% and 222.4 draws per second. The 99th percentile draw interval improved from 5.88 ms to 4.73 ms. Tray CPU averaged 0.02% with zero UI draws. These are short samples from this PC.

When Emerald has focus, a floating 3D preview or Aurora targets 60 idle draws per second. The Devices page in 2D, sparkles alone and unfocused windows target 30. Window animations pause in the tray or when minimized. These limits apply only to idle motion. During interaction, controls and camera drags can update at the monitor's refresh rate.

Idle deadlines compensate for the predicted frame duration that egui subtracts. During rapid repaints the Windows event loop uses a high-resolution timer and the current monitor's refresh interval. Frame start deadlines absorb small timer overshoots. After a stall or an idle interval the schedule restarts. OpenGL swap waiting is disabled for the composited desktop window. Aurora and the floating model reuse their rendered surfaces between animation updates.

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

The device light and particles are native interpretations of Aceternity UI’s [Lamp](https://ui.aceternity.com/components/lamp-effect) and [Sparkles](https://ui.aceternity.com/components/sparkles). Sparkles animate independently of Aurora. They pause with Windows reduced motion or when the app is minimized, and leave the key editor unobstructed. The interface palette is derived in OKLCH from the Emerald mark and lives in `src/graphics/palette.rs`.
