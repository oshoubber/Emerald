# Emerald

Emerald is an independent, native Windows alternative to Razer Synapse, built in pure Rust. Our goal is a fast, beautiful app that uses as little CPU and RAM as possible while keeping every interaction smooth and easy to follow.

## The app

- **Devices** lets you tune performance, customize controls and apply lighting to one device or all compatible devices.
- **Profiles** lets you save and reuse settings across devices.
- **Macros** lets you create and play back key sequences.

## Design

Dark liquid glass over a near-black background. Emerald green highlights the main actions, with mint, teal and blue accents. You can adjust the glass from clear to matte and turn the animated background off.

We adapted [React Bits’ Soft Aurora](https://www.reactbits.dev/c/backgrounds/soft-aurora) for the native renderer. Soft lighting, animated menus and pill-shaped sliders respond smoothly as you hover, press and move away.

## Performance

On the development PC, Emerald used **54 MiB of private RAM** and **89 MiB total resident RAM** with six lighting streams active. Tray CPU averaged **0.11%**. A separate test with five streams reached **240 UI redraws per second**.

Emerald stops drawing the interface when minimized or in the tray. Device lighting keeps running.

## Device support

| Category | Models on the development PC |
| --- | --- |
| Mouse | Basilisk V3 Pro |
| Keyboard | BlackWidow Elite |
| Dock | Mouse Dock Pro |
| Mouse mats | Firefly V2, Goliathus Extended Chroma |
| Headset stand | Base Station Chroma |
| Microphone | Seiren V3 Chroma |

Support for all modern Razer devices is a work in progress. Features vary by model, and testing so far is limited to one PC. Have another device? [Open an issue](https://github.com/oshoubber/Emerald/issues) with its model, connection type and what worked or failed.

[Build instructions, device notes and benchmarks](REFERENCE.md)
