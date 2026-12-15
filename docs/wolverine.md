# Wolverine V3 Pro for Xbox · Experimental support

This build has passed simulated tests. It still needs a test on a physical controller. Use a spare onboard profile and record its original values before making changes.

## Connect or try the demo

- **Controller** — Connect the Xbox Wolverine V3 Pro directly by USB in PC mode. Close Razer Controller Setup and Synapse, then open Emerald and choose the wired controller under Devices. Look for USB ID `1532:0A4C` in the information panel.
- **Demo** — Run `Emerald.exe --demo-wolverine --customize` to try the animated model and four temporary profiles. Changes disappear when you close the demo. The demo never opens the controller or runs its motors.
- **Other connections** — The receiver, 8K PC edition and other Wolverine variants have a visual button map only. Connecting the wrong variant will not unlock the wired controls.

## Wolverine V4 Tournament Edition

Connect the controller by USB. Emerald checks the product name reported by Windows even if the USB ID is missing from the catalog. This does not require Synapse. The V4 uses the existing six-button Wolverine layout for preview. Onboard editing remains limited to the wired V3 Pro in PC mode.

If you see **Razer Xbox controller**, Windows identified the driver but didn't provide a Wolverine model name. Open **ⓘ** and share the USB ID and [controller mode](https://www.pcgamingwiki.com/wiki/Controller%3ARazer_Wolverine_V4) with your report. If the controller is missing, check Windows Game Controllers (`joy.cpl`) and include just the VID and PID from Device Manager. Omit serial numbers.

## Try one change first on the V3 Pro

1. Under **Active profile**, choose a spare slot and select **Use profile**. This switches the controller's active onboard settings. Emerald leaves the other slots alone.
2. In **Customize**, hover over M3 to locate it. Select it, choose **Controller** and pick Y. You can also choose a keyboard key, return to Default or disable an assignment. M1 and M2 are the extra bumpers. M3 through M6 are the rear paddles.
3. Select **Apply changes**. A check mark means Emerald read the saved values back. Verify the button in a controller tester or game, reopen Emerald, then restore the original assignment. Some bumper and trigger destination labels still need physical confirmation.
4. If the controller reports an error, open **Check controller** for details. Reload before retrying. Some changes may already have reached the controller. Unavailable fields stay locked.

## Tune the controller

**Performance** includes 250 and 1,000 Hz polling when available, four- or eight-way D-pad input and separate stick dead zones. Lower dead zones register smaller movements. Select **Trigger range** to set when each analog trigger starts registering and when it reaches full input. The polling rate can affect every profile on firmware with a global rate.

**Vibration** uses a short Windows motor test. To save an intensity, select **Link vibration to profile**. Note your original vibration settings. Use Razer's controller app to set all vibration levels on that same profile to 0%, save and close the app, then take the first reading in Emerald. Repeat at 100%. Emerald only enables saving for channels that followed both readings. This check may fail on some firmware. Restore your preferred levels afterward, even if you cancel. Emerald cannot undo changes you made in another app.

**Lighting** previews the status light, including brightness, custom solid colors, spectrum cycling, wave, breathing, reactive and off. Try a solid color first. Firmware support and readback for animated effects still need verification. The animation in Emerald illustrates the selected effect.

## Send feedback

Include the model, USB ID, firmware version if known, profile slot, the setting you tried and what actually happened. A screenshot of the details helps. Omit serial numbers, device paths and personal information.

## References

The [Razer guide](https://dl.razerzone.com/master-guides/WolverineV3Pro/RazerWolverineV3Pro-en.pdf) covers physical controls and setup. Emerald uses native Windows HID feature reports. Packet layouts were checked against the [wv3c protocol notes](https://github.com/pascalfilippi/wv3c/blob/d74b12af3fe5b67ffa223b0cde4e2588d09be787/docs/protocol.md) and [USB examples](https://github.com/pascalfilippi/wv3c/tree/d74b12af3fe5b67ffa223b0cde4e2588d09be787/docs/captures). The function of command 0C/06 is undocumented, which is why vibration writes require reference readings.
