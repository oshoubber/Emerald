# Emerald

**A lightweight, native Windows alternative to Razer Synapse, built in pure Rust.**

Adjust sensitivity, map buttons, layer lighting effects and switch your whole desk between profiles. Emerald runs as one portable executable and keeps your settings on your PC.

[Download v0.4.5 for Windows x64](https://github.com/oshoubber/Emerald/releases/tag/v0.4.5) · [Check your device](docs/lighting-compatibility.md) · [Browse all 46 previews](docs/gallery/README.md)

![Emerald showing a Basilisk V3 Pro in Customize with the wheel click highlighted on the 3D button map](docs/devices.png)

**New in v0.4.5** · Set up Turbo in the key assignment editor, keep device profiles together across connections, and restore accessory lighting after sleep. On v0.4.0 or later, use **Settings → About Emerald → Check for updates** to get the [signed update](docs/updates.md).

**[Wolverine setup](docs/wolverine.md)** · On the V4 Tournament Edition, hold **Function + Menu** and press **A** for PC mode. Use **Customize** to assign paddles or **Performance** to tune sticks and triggers. Controller support is experimental.

## 🧭 Inside the app

| Section | What you can do |
| --- | --- |
| **Devices** | Adjust DPI, polling, tracking distance, power, key assignments and quick lighting effects where supported. Select a button on the Basilisk map or switch to the list. |
| **Studio** | Start in **Focus** to select keys or zones. Stack effects, change their order, adjust opacity and blend modes, then **Apply scene**. Switch to **Desk view** to see multiple devices together. |
| [**Profiles**](REFERENCE.md#saving-a-profile) | See each device’s current profile at a glance. Expand a row to switch or save profiles. Link them into a setup that Emerald restores at launch. |
| [**Macros**](REFERENCE.md#recording-a-macro) | Record keys, clicks, scrolling and mouse paths. Edit the timing, set repeats and assign a shortcut or a key on a specific device model. |

![Studio in Desk view showing seven devices, a selected mouse wheel and the Ripple effect](docs/studio.png)

## 🖱️ Will my device work?

[Look up your exact model and connection](docs/lighting-compatibility.md). A cable and a wireless receiver can expose different controls for the same device.

| Coverage across 302 catalog product IDs | What Emerald implements |
| --- | --- |
| **73 with lighting** | Effects and brightness on compatible connections. Some devices also have dedicated controls. |
| **7 with experimental mouse controls** | DPI, polling rate and sleep settings on selected Viper and DeathAdder connections. |
| **11 experimental controller connections** | Selected Wolverine V3 and V4 models in PC mode. Available controls depend on the firmware and connection. |
| **211 with previews or mode guidance** | A device preview and connection information. These IDs have no editable hardware settings yet. |

The Seiren V3 Chroma has a dedicated microphone and lighting implementation outside this catalog. These counts describe the code, and physical testing covers the seven models below.

### Tested hardware

| Device tested on the development PC | Available controls |
| --- | --- |
| Basilisk V3 Pro | DPI, polling, tracking distance, power, buttons, scroll wheel and lighting |
| BlackWidow Elite | Key assignments, Gaming Mode, Snap Tap and per-key lighting |
| Mouse Dock Pro | Dock lighting and wireless mouse detection |
| Firefly V2 | Per-zone lighting |
| Goliathus Extended Chroma | Single-zone lighting |
| Base Station Chroma | Base lighting |
| Seiren V3 Chroma | Gain, mute, filters, dial, tap controls and lighting |

For example, a **BlackWidow V4 Pro** can use basic lighting if Emerald finds its control interface. Its macro keys appear in the preview, but the Elite’s key editor is specific to the Elite. A **Kraken 7.1 Chroma** currently has a preview only.

## ✨ Design

- **Device previews** — Drag to rotate a model or choose **2D** for a still view. Emerald builds the shape from its family, so details can vary from your hardware.
- **Dark liquid glass** — Adjust the panels from clear to matte. Emerald green (`#5CFFC8`) marks primary actions, cyan highlights editable values and amber signals unconfirmed changes.
- **Light and motion** — A native adaptation of [React Bits’ Soft Aurora](https://www.reactbits.dev/c/backgrounds/soft-aurora) moves behind the glass. Sliders, menus and tabs ease into and out of hover states. Emerald respects Windows’ reduced-motion setting.

[![Eight audio previews rendered by Emerald, including four headsets, three microphones and earbuds](docs/gallery/audio.png)](docs/gallery/README.md)

[View the full gallery of keyboards, mice, audio devices, mats, docks and accessories →](docs/gallery/README.md)

## ⚡ Performance

Emerald keeps one device model on the GPU at a time. **2D** reuses a single rendered image. Minimizing to the taskbar or closing to the tray stops UI redraws while software lighting continues.

| Development PC measurements | Result |
| --- | ---: |
| Tray CPU, six lighting streams | 0.11% |
| Private resident RAM, six streams | 54 MiB |
| Total resident RAM, six streams | 89 MiB |
| Idle 3D mouse preview with 4× MSAA | 58 FPS · 1.2–1.3% GPU |

The tray and preview figures come from separate short runs. Actual usage depends on hardware, effects and window state. [Measurement details](REFERENCE.md#memory)

## 🚀 Getting started

1. Exit Synapse from the tray to avoid conflicts, then run `Emerald.exe` from a writable folder. Profiles and scenes are stored separately.
2. Choose a device and try a quick effect under **Lighting**. Use **Apply to all** to share it with compatible devices. Keep Emerald open or in the tray for software effects.
3. To launch automatically, enable **Start with Windows** in Settings. The optional **Pause Razer services** setting affects all Windows users and persists across restarts. [How to restore services](REFERENCE.md#running-emerald)
4. **Settings → About Emerald** checks GitHub daily. You can turn this off or check manually. When an update is available, click the header arrow to verify, install and restart. Builds through v0.3.1 need [one manual upgrade](docs/updates.md).

## 🤝 Help expand support

Emerald is an independent project. We're working toward support for all modern Razer devices. If you test another model, [share what worked or failed](https://github.com/oshoubber/Emerald/issues) with the model name, connection type and USB product ID. Please leave out serial numbers.

[Build on Windows and explore the technical reference](REFERENCE.md)
