# Wolverine controllers

**Experimental in Emerald v0.4.3.** A user confirmed the connection fix on a wired V4 Tournament Edition. Other models and individual settings still need hardware testing. Start with a spare onboard profile and note the original assignment.

## Connect the V4 Tournament Edition

1. Plug the controller into the PC. Emerald recognizes USB ID `1532:0A7A` even without Synapse.
2. Hold **Function + Menu** and press **A** for PC XInput. Use **Y** for PC HID instead. Windows may briefly disconnect the controller. The PC IDs are `0A7C` and `0A7D`. To return to Xbox mode, hold the same two buttons and press **X**. See the [V4 Tournament Edition guide](https://manuals.plus/m/b8186923586d41e688b264d12e0e24962f9525e3b09763fec84868a8b179deb1).
3. Open **Devices → Wolverine → Customize**. Choose a spare **Active profile** and select **Use profile**. Switching changes the active slot on the controller.
4. Select **M3**, choose **Y**, then **Apply changes**. A check mark means the controller reported the requested settings back. Test it in a game or a controller tester and restore the previous assignment when done.

If you cannot open the editor, wake the controller, close other controller software and check the USB ID under **ⓘ**. If the configuration interface is missing, switch PC modes. If a change fails, inspect **Check controller** and reload. Some settings may already have applied.

## Controls

- **Customize** · Assign M1–M6 and Share where the firmware exposes them. Choose controller buttons, sensitivity clutches, media controls, profile navigation or keyboard shortcuts. In Keyboard, select modifiers and a Turbo rate before picking the key.
- **Performance** · Set the polling rate, four- or eight-way D-pad, opposite direction priority on V4, and vibration intensity on models with motors. The original V3 supports 250 and 1,000 Hz. The high-speed models have options up to 8,000 Hz. A global polling change can affect all profiles.
- **Thumbsticks** · Set dead zones, double dead zone prevention, clutch sensitivity and circularity.
- **Triggers** · Choose analog travel limits or digital actuation and Rapid Trigger where supported.
- **Calibrate** · Measure a stick or, on V4, a trigger. Leave the input at rest until prompted. Trace full circles or press and release the unlocked trigger several times. **Save calibration** affects the selected input across profiles. **Restore original** is available before leaving the measurement screen.
- **Lighting** · The original wired V3 Pro in PC mode exposes a configurable status light.

## Connection coverage

| Controller | Editable PC IDs |
| --- | --- |
| V4 Tournament Edition | 0A7C, 0A7D |
| V4 Pro | 0A74, 0A75 wired and 0A78, 0A79 via receiver |
| V3 Pro 8K PC | 0A57 wired and 0A59 via receiver |
| V3 Tournament Edition 8K PC | 0A5A |
| V3 Pro for Xbox | 0A4C wired |
| V3 Tournament Edition | 0A45 |

Windows must expose the matching configuration report. Xbox connections may need a cable and PC mode. The original Wolverine, Ultimate, V2 and V2 Chroma remain visual previews. Settings vary by firmware. Emerald does not install drivers or write settings on discovery.

**Try it offline** · Run `Emerald.exe --demo-wolverine --device=0a7c --customize`. Changes stay in temporary slots. The demo never opens a controller.

**Feedback** · Include the model, connection, USB ID, firmware, setting and result. Omit serial numbers and device paths.

## Protocol references

Emerald uses Windows HID directly. The [V4 Tournament Edition](https://apps.razer.com/synapse/products/2684/mw/main.35aed041f572227bf5d5.js) and [V4 Pro](https://apps.razer.com/synapse/products/2676/mw/main.feb69c7064d2cfa9794d.js) definitions distinguish their wired and receiver IDs. See [wolverine-ctl hardware notes](https://github.com/ShawnMcCool/wolverine-ctl/blob/main/SOURCES.md) and [hyprdeck-razer](https://github.com/mikkeyboi/hyprdeck-razer/blob/main/docs/controller-linux-support.md) for the newer reports, pacing, button codes and polling periods. The original wired V3 protocol is documented by [wv3c](https://github.com/pascalfilippi/wv3c/blob/d74b12af3fe5b67ffa223b0cde4e2588d09be787/docs/protocol.md).
