# Emerald

**A lightweight, native Windows alternative to Razer Synapse, built in pure Rust.**

Emerald brings device controls, RGB lighting and shortcuts into one app. The goal is to make settings easy to find and interactions feel fluid, while using as little CPU and RAM as possible. Emerald is an independent project, and device support is still growing.

**[Download Emerald v0.3.0 for Windows x64](https://github.com/oshoubber/Emerald/releases/tag/v0.3.0)** · [Check your device](docs/lighting-compatibility.md)

Run the portable `Emerald.exe`. To update, exit Emerald from the tray and replace the old executable. Profiles and scenes are stored separately. If Synapse is installed, exit its tray app first. The optional **Pause Razer services** switch affects all Windows users until you restore it in Preferences.

![Emerald’s Devices section showing Basilisk V3 Pro sensitivity, polling rate and power controls over the Aurora background](docs/devices.png)

## 🧭 Inside the app

### Devices

Choose a device in the left rail to see its connection, available readings and controls. The panel on the right changes with the device.

- **Performance & power** — Adjust mouse sensitivity, polling rate, sleep time and the low-power threshold.
- **Customize** — Reassign buttons or keys, configure scrolling, or set up keyboard features such as Gaming Mode and Snap Tap.
- **Lighting** — Pick an effect, adjust brightness and tune Wave speed. Use **Apply to all** to share an effect across compatible devices. Ripple spreads outward from a press, Reactive lights the pressed key, and Starlight sparkles on its own.

### Studio

Studio opens in **Focus** with an animated preview. Select keys or lighting zones and choose **+ Add layer**. Open **Layers** to edit the stack, or switch to **Desk view** to work across devices and drag layers into order. **Stop preview** freezes the canvas. **Apply scene** sends the result to your devices. Keep Emerald running for layered effects. Quick effects remain under Devices → Lighting.

### Profiles

Save changes to a device’s Default profile or create a named copy. Link one profile per device in a setup. Emerald restores the current setup at launch and picks up changes to linked profiles the next time it applies them.

### Macros

Build and edit sequences of keystrokes and delays. Assign a Windows shortcut and enable global shortcuts to run a sequence while Emerald is in the tray.

## ✨ Design

- **Dark liquid glass** — A near-black canvas and translucent panels keep the device and its controls in view. Slide from clear to matte for more contrast behind the text.
- **Color with a purpose** — Emerald green (`#5CFFC8`) marks primary actions, mint and teal highlight controls, and red flags errors. The interface palette stays independent of your device lighting.
- **Light and depth** — A native adaptation of [React Bits’ Soft Aurora](https://www.reactbits.dev/c/backgrounds/soft-aurora) blends green, teal and blue. A lamp below the device status and a fine line of sparkles below the icon frame the center. Aurora can be switched off independently.
- **Motion and feedback** — Glass tabs, dropdowns and pill-shaped sliders ease into and out of hover and press states. Progress, confirmation and errors appear in the same spot. The app respects Windows’ reduced-motion preference.

## ⚡ Performance

Emerald draws the interface natively and runs lighting independently. Minimizing the window or closing it to the tray stops UI redraws while effects continue.

| Short test on the development PC | Result |
| --- | ---: |
| Private RAM, six lighting streams | 54 MiB |
| Total resident RAM, including shared memory | 89 MiB |
| Average CPU in the tray, six streams | 0.11% |
| Continuous UI redraws, five streams | 240 per second |

The redraw rate measures app rendering. Actual display refresh and resource use vary by system and workload.

## 🖱️ Device support

Emerald recognizes 283 product IDs from the [OpenRazer device list](https://github.com/openrazer/openrazer#device-support). Emerald uses native Rust lighting controls for compatible keyboards, mice and mats. The [lighting compatibility table](docs/lighting-compatibility.md) lists the evidence and test status for each model and connection. Other recognized devices can appear with their model name and icon while their controls are still in development.

These are the models available for testing on the development PC. Features vary by model and connection.

| Category | Model | Main controls |
| --- | --- | --- |
| Mouse | Basilisk V3 Pro | DPI, polling, power, buttons, scroll wheel, lighting |
| Keyboard | BlackWidow Elite | Key assignments, Gaming Mode, Snap Tap, per-key lighting |
| Dock | Mouse Dock Pro | Dock lighting and wireless mouse detection |
| Mouse mats | Firefly V2 · Goliathus Extended Chroma | Per-zone effects on Firefly and single-zone effects on Goliathus |
| Headset stand | Base Station Chroma | Base lighting |
| Microphone | Seiren V3 Chroma | Gain, mute, filters, dial and tap controls, lighting |

## 🤝 Help expand support

We want to support all modern Razer devices, but testing so far is limited to one PC. If you have another model or connection type, [open an issue](https://github.com/oshoubber/Emerald/issues) with the model, how it connects and which controls worked or failed. Please leave out serial numbers.

[Build on Windows, explore the source and read the detailed device notes](REFERENCE.md)
