# Device compatibility

Search for your model and match the connection. A keyboard may have different product IDs for the cable and receiver. Emerald shows the USB ID under the **ⓘ** next to the device status. The control column describes features Emerald implements when Windows exposes the expected interface. See [hardware tested on the development PC](../README.md#tested-hardware) for physical test coverage.

| Emerald controls | What to expect |
| --- | --- |
| Preview only | Emerald can display a detected device. There are no editable hardware settings for this ID yet. |
| Lighting | Basic effects and brightness. The available effects vary. Studio and per-key editing require a separate zone map. |
| DPI, polling, sleep | Experimental mouse controls. Battery readings depend on the connection. |
| Mouse + lighting | Basilisk V3 Pro controls, including button assignments. The Mouse Dock Pro can also expose a paired mouse. |
| Keys | Software assignments, macros, Turbo, Snap Tap and Gaming Mode for standard Windows key events. These affect all keyboards while active. |
| Keys + lighting | The same software controls plus hardware lighting. Studio uses the layout listed for that USB ID. |
| Controller (experimental) | Onboard assignments and tuning in PC mode, subject to firmware support. See [Wolverine setup](wolverine.md). |
| Dock + lighting | Mouse Dock Pro lighting and paired mouse discovery. |

**Seiren V3 Chroma** (USB `0x056F`) has a dedicated microphone and lighting implementation outside the 302-entry catalog. Other Seiren models may receive a family preview from their USB name.

**Wolverine controllers** have an interactive button map. [V3 and V4 PC connections](wolverine.md) have experimental onboard controls. USB IDs follow the [original Wolverine](https://www.pcgamingwiki.com/wiki/Controller%3ARazer_Wolverine), [V2](https://www.pcgamingwiki.com/wiki/Controller%3ARazer_Wolverine_V2) and [V3](https://www.pcgamingwiki.com/wiki/Controller%3ARazer_Wolverine_V3) hardware tables and the [V3 Pro receiver report](https://github.com/openrazer/openrazer/issues/2672). A receiver entry identifies the USB adapter. It cannot confirm that the controller is awake or paired.

## Keyboard Studio coverage

The 53 keyboard and keypad connections with lighting include 38 ANSI key maps, two keypad maps, six numbered LED grids, five zone layouts and two whole-board controls. Cable and receiver IDs count separately. A grid identifies hardware coordinates where the key legends are uncertain. Some cells may be unused. The new layouts are experimental and require a compatible lighting interface in Windows. A software-only entry has no supported hardware lighting commands.

The maps use the [OpenRazer keyboard definitions](https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/keyboards.py), [custom frame protocol](https://github.com/openrazer/openrazer/blob/master/driver/razerkbd_driver.c) and [OpenRGB key positions](https://github.com/CalcProgrammer1/OpenRGB/blob/master/Controllers/RazerController/RazerDevices.cpp).

## Catalog

The catalog has 79 IDs with lighting controls, 72 with keyboard controls only, 7 with experimental mouse controls, 11 experimental controller connections and 133 with previews or mode guidance only. If you see **Detected only** on an ID with controls, include the exact connection, USB ID and model in your [report](https://github.com/oshoubber/Emerald/issues). Omit serial numbers.

<details>
<summary>How to read the technical columns</summary>

The OpenRGB route lists the hexadecimal interface, HID usage page and usage. It describes discovery. Emerald communicates directly with the device and does not require OpenRGB. Its extended lighting controls require a matching model, supported command family and compatible 91-byte feature collection.

The 31 extended lighting mappings include solid color, spectrum cycling, lights off and brightness. Some also offer single-color breathing or wave. These settings are volatile and apply to the whole device or a designated zone. They still need a physical test on the listed connection. The remaining implementations use their own feature sets.

The comparison uses [OpenRGB detection and controller data at 86938c5](https://github.com/CalcProgrammer1/OpenRGB/tree/86938c51c4fded54c4dcb713f0a607dde1411364/Controllers/RazerController) and [OpenRazer device capabilities at 482fa7d](https://github.com/openrazer/openrazer/tree/482fa7d66c7d63c295b2ebcf591aa799ba86eddf/daemon/openrazer_daemon/hardware).

</details>

| USB PID | Model | Connection | Emerald controls | OpenRGB route | Implementation notes |
| --- | --- | --- | --- | --- | --- |
| 0x0013 | Razer Orochi 2011 | USB | Preview only | — | No OpenRGB match |
| 0x0015 | Razer Naga | USB | Preview only | — | No OpenRGB match |
| 0x0016 | Razer DeathAdder 3.5G | USB | Preview only | — | No OpenRGB match |
| 0x001F | Razer Naga Epic | USB | Preview only | — | No OpenRGB match |
| 0x0020 | Razer Abyssus 1800 | USB | Preview only | — | No OpenRGB match |
| 0x0024 | Razer Mamba 2012 | Cable | Preview only | 0/1/2 | Detection only in reference data |
| 0x0025 | Razer Mamba 2012 | Receiver | Preview only | 0/1/2 | Detection only in reference data |
| 0x0029 | Razer DeathAdder 3.5G Black | USB | Preview only | — | No OpenRGB match |
| 0x002E | Razer Naga 2012 | USB | Preview only | — | No OpenRGB match |
| 0x002F | Razer Imperator 2012 | USB | Preview only | — | No OpenRGB match |
| 0x0032 | Razer Ouroboros 2012 | USB | Preview only | — | No OpenRGB match |
| 0x0034 | Razer Taipan | USB | Preview only | — | No OpenRGB match |
| 0x0036 | Razer Naga Hex (Red) | USB | Preview only | — | No OpenRGB match |
| 0x0037 | Razer DeathAdder 2013 | USB | Preview only | — | No OpenRGB match |
| 0x0038 | Razer DeathAdder 1800 | USB | Preview only | — | No OpenRGB match |
| 0x0039 | Razer Orochi 2013 | USB | Preview only | — | No OpenRGB match |
| 0x003E | Razer Naga Epic Chroma | Cable | Preview only | 0/1/2 | Detection only in reference data |
| 0x003F | Razer Naga Epic Chroma | Receiver | Preview only | — | No OpenRGB match |
| 0x0040 | Razer Naga 2014 | USB | Preview only | — | No OpenRGB match |
| 0x0041 | Razer Naga Hex | USB | Preview only | — | No OpenRGB match |
| 0x0042 | Razer Abyssus 2014 | USB | Preview only | — | No OpenRGB match |
| 0x0043 | Razer DeathAdder Chroma | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0044 | Razer Mamba | Cable | Preview only | 0/1/2 | Detection only in reference data |
| 0x0045 | Razer Mamba | Receiver | Preview only | 0/1/2 | Detection only in reference data |
| 0x0046 | Razer Mamba Tournament Edition | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0048 | Razer Orochi | Cable | Preview only | — | No OpenRGB match |
| 0x004C | Razer Diamondback Chroma | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x004F | Razer DeathAdder 2000 | USB | Preview only | — | No OpenRGB match |
| 0x0050 | Razer Naga Hex V2 | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0053 | Razer Naga Chroma | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0054 | Razer DeathAdder 3500 | USB | Preview only | — | No OpenRGB match |
| 0x0059 | Razer Lancehead | Cable | Preview only | 0/1/2 | Detection only in reference data |
| 0x005A | Razer Lancehead | Receiver | Preview only | 0/1/2 | Detection only in reference data |
| 0x005B | Razer Abyssus V2 | USB | Preview only | — | No OpenRGB match |
| 0x005C | Razer DeathAdder Elite | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x005E | Razer Abyssus 2000 | USB | Preview only | — | No OpenRGB match |
| 0x005F | Razer DeathAdder 2000 | USB | Preview only | — | No OpenRGB match |
| 0x0060 | Razer Lancehead Tournament Edition | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0062 | Razer Atheris | Receiver | Preview only | — | No OpenRGB match |
| 0x0064 | Razer Basilisk | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0065 | Razer Basilisk Essential | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0067 | Razer Naga Trinity | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0068 | Razer Firefly Hyperflux | USB | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x006A | Razer Abyssus Elite (D.Va Edition) | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x006B | Razer Abyssus Essential | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x006C | Razer Mamba Elite | Cable | Preview only | 0/1/2 | Detection only in reference data |
| 0x006E | Razer DeathAdder Essential | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x006F | Razer Lancehead Wireless | Receiver | Preview only | 0/1/2 | Detection only in reference data |
| 0x0070 | Razer Lancehead Wireless | Cable | Preview only | 0/1/2 | Detection only in reference data |
| 0x0071 | Razer DeathAdder Essential (White Edition) | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0072 | Razer Mamba Wireless | Receiver | Preview only | 0/1/2 | Detection only in reference data |
| 0x0073 | Razer Mamba Wireless | Cable | Preview only | 0/1/2 | Detection only in reference data |
| 0x0077 | Razer Pro Click | Receiver | Preview only | — | No OpenRGB match |
| 0x0078 | Razer Viper | USB | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x007A | Razer Viper Ultimate | Cable | Preview only | 0/1/2 | Detection only in reference data |
| 0x007B | Razer Viper Ultimate | Receiver | Preview only | 0/1/2 | Detection only in reference data |
| 0x007C | Razer DeathAdder V2 Pro | Cable | Preview only | 0/1/2 | Detection only in reference data |
| 0x007D | Razer DeathAdder V2 Pro | Receiver | Preview only | 0/1/2 | Detection only in reference data |
| 0x007E | Razer Mouse Dock | USB | Lighting | 0/1/2 | Experimental single-zone Studio, brightness, static, breathing, spectrum and off. See [dock capabilities](https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/accessory.py#L71-L107). |
| 0x0080 | Razer Pro Click | Cable | Preview only | — | No OpenRGB match |
| 0x0083 | Razer Basilisk X HyperSpeed | USB | Preview only | — | No OpenRGB match |
| 0x0084 | Razer DeathAdder V2 | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0085 | Razer Basilisk V2 | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0086 | Razer Basilisk Ultimate | Cable | Preview only | 0/1/2 | Detection only in reference data |
| 0x0088 | Razer Basilisk Ultimate | Receiver | Preview only | 0/1/2 | Detection only in reference data |
| 0x008A | Razer Viper Mini | USB | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x008C | Razer DeathAdder V2 Mini | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x008D | Razer Naga Left-Handed Edition | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x008F | Razer Naga Pro | Cable | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x0090 | Razer Naga Pro | Receiver | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x0091 | Razer Viper 8KHz | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0094 | Razer Orochi V2 | Receiver | Preview only | — | No OpenRGB match |
| 0x0095 | Razer Orochi V2 | Bluetooth | Preview only | — | No OpenRGB match |
| 0x0096 | Razer Naga X | USB | Preview only | — | No OpenRGB match |
| 0x0098 | Razer DeathAdder Essential (2021) | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0099 | Razer Basilisk V3 | USB | Preview only | 3/c/1 | Detection only in reference data |
| 0x009A | Razer Pro Click Mini | Receiver | Preview only | — | No OpenRGB match |
| 0x009C | Razer DeathAdder V2 X HyperSpeed | USB | Preview only | — | No OpenRGB match |
| 0x009E | Razer Viper Mini Signature Edition | Cable | Preview only | — | No OpenRGB match |
| 0x009F | Razer Viper Mini Signature Edition | Receiver | Preview only | — | No OpenRGB match |
| 0x00A1 | Razer DeathAdder V2 Lite | USB | Preview only | — | No OpenRGB match |
| 0x00A3 | Razer Cobra | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x00A4 | Razer Mouse Dock Pro | USB | Dock + lighting | 0/1/2 | Device-specific implementation |
| 0x00A5 | Razer Viper V2 Pro | Cable | Preview only | — | No OpenRGB match |
| 0x00A6 | Razer Viper V2 Pro | Receiver | Preview only | — | No OpenRGB match |
| 0x00A7 | Razer Naga V2 Pro | Cable | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x00A8 | Razer Naga V2 Pro | Receiver | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x00AA | Razer Basilisk V3 Pro | Cable | Mouse + lighting | 0/1/2 | Device-specific implementation |
| 0x00AB | Razer Basilisk V3 Pro | Receiver | Mouse + lighting | 0/1/2 | Device-specific implementation |
| 0x00AF | Razer Cobra Pro | Cable | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x00B0 | Razer Cobra Pro | Receiver | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x00B2 | Razer DeathAdder V3 | USB | Preview only | — | No OpenRGB match |
| 0x00B3 | Razer HyperPolling Wireless Dongle | USB | Preview only | — | No OpenRGB match |
| 0x00B4 | Razer Naga V2 HyperSpeed | Receiver | Preview only | — | No OpenRGB match |
| 0x00B6 | Razer DeathAdder V3 Pro | Cable | DPI, polling, sleep | — | Emerald implementation |
| 0x00B7 | Razer DeathAdder V3 Pro | Receiver | DPI, polling, sleep | — | Emerald implementation |
| 0x00B8 | Razer Viper V3 HyperSpeed | Receiver | DPI, polling, sleep | — | Emerald implementation |
| 0x00B9 | Razer Basilisk V3 X HyperSpeed | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x00BE | Razer DeathAdder V4 Pro | Cable | Preview only | — | No OpenRGB match |
| 0x00BF | Razer DeathAdder V4 Pro | Receiver | Preview only | — | No OpenRGB match |
| 0x00C0 | Razer Viper V3 Pro | Cable | DPI, polling, sleep | — | Emerald implementation |
| 0x00C1 | Razer Viper V3 Pro | Receiver | DPI, polling, sleep | — | Emerald implementation |
| 0x00C2 | Razer DeathAdder V3 Pro | Cable | Preview only | — | No OpenRGB match |
| 0x00C3 | Razer DeathAdder V3 Pro | Receiver | Preview only | — | No OpenRGB match |
| 0x00C4 | Razer DeathAdder V3 HyperSpeed | Cable | Preview only | — | No OpenRGB match |
| 0x00C5 | Razer DeathAdder V3 HyperSpeed | Receiver | Preview only | — | No OpenRGB match |
| 0x00C7 | Razer Pro Click V2 Vertical Edition | Cable | Preview only | — | No OpenRGB match |
| 0x00C8 | Razer Pro Click V2 Vertical Edition | Receiver | Preview only | — | No OpenRGB match |
| 0x00CB | Razer Basilisk V3 35K | USB | Lighting | 3/c/1 | Extended lighting, test pending |
| 0x00CC | Razer Basilisk V3 Pro 35K | Cable | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x00CD | Razer Basilisk V3 Pro 35K | Receiver | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x00D0 | Razer Pro Click V2 | Cable | Preview only | — | No OpenRGB match |
| 0x00D1 | Razer Pro Click V2 | Receiver | Preview only | — | No OpenRGB match |
| 0x00D3 | Razer Basilisk Mobile | Cable | Preview only | — | No OpenRGB match |
| 0x00D4 | Razer Basilisk Mobile | Receiver | Preview only | — | No OpenRGB match |
| 0x00D6 | Razer Basilisk V3 Pro 35K Phantom Green Edition | Cable | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x00D7 | Razer Basilisk V3 Pro 35K Phantom Green Edition | Receiver | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x00DA | Razer Cobra HyperSpeed | Cable | Preview only | — | No OpenRGB match |
| 0x00DB | Razer Cobra HyperSpeed | Receiver | Preview only | — | No OpenRGB match |
| 0x00DE | Razer Viper V3 Pro SE | Cable | DPI, polling, sleep | — | Emerald implementation |
| 0x00DF | Razer Viper V3 Pro SE | Receiver | DPI, polling, sleep | — | Emerald implementation |
| 0x00E0 | Razer Orochi V2 2026 | Receiver | Preview only | — | No OpenRGB match |
| 0x00E5 | Razer Viper V4 Pro | Cable | Preview only | — | No OpenRGB match |
| 0x00E6 | Razer Viper V4 Pro | Receiver | Preview only | — | No OpenRGB match |
| 0x00F1 | Razer Mouse Dock V2 Pro | USB | Lighting | 3/c/1 | Experimental onboard effects and brightness based on [OpenRazer protocol details](https://github.com/openrazer/openrazer/blob/master/driver/razeraccessory_driver.c). Eight Studio zones. No paired mouse controls. |
| 0x010D | Razer BlackWidow Ultimate 2012 | USB | Keys | — | No OpenRGB match |
| 0x010E | Razer BlackWidow Classic (Alternate) | USB | Keys | — | No OpenRGB match |
| 0x010F | Razer Anansi | USB | Keys | — | No OpenRGB match |
| 0x0111 | Razer Nostromo | USB | Keys | — | No OpenRGB match |
| 0x0113 | Razer Orbweaver | USB | Keys | — | No OpenRGB match |
| 0x0118 | Razer DeathStalker (Essential) | USB | Keys | — | No OpenRGB match |
| 0x011A | Razer BlackWidow Ultimate 2013 | USB | Keys | — | No OpenRGB match |
| 0x011B | Razer BlackWidow Stealth | USB | Keys | — | No OpenRGB match |
| 0x011C | Razer BlackWidow Tournament Edition 2014 | USB | Keys | — | No OpenRGB match |
| 0x0201 | Razer Tartarus | USB | Keys | — | No OpenRGB match |
| 0x0202 | Razer DeathStalker Expert | USB | Keys | — | No OpenRGB match |
| 0x0203 | Razer BlackWidow Chroma | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0204 | Razer DeathStalker Chroma | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0205 | Razer Blade Stealth | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0207 | Razer Orbweaver Chroma | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0208 | Razer Tartarus Chroma | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0209 | Razer BlackWidow Tournament Edition Chroma | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x020F | Razer Blade QHD | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0210 | Razer Blade Pro (Late 2016) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0211 | Razer BlackWidow Chroma (Overwatch) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0214 | Razer BlackWidow Ultimate 2016 | USB | Keys | — | No OpenRGB match |
| 0x0215 | Razer Core | USB | Preview only | 0/ff00/1 | Detection only in reference data |
| 0x0216 | Razer BlackWidow X Chroma | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0217 | Razer BlackWidow X Ultimate | USB | Keys | — | No OpenRGB match |
| 0x021A | Razer BlackWidow X Tournament Edition Chroma | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x021E | Razer Ornata Chroma | USB | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x021F | Razer Ornata | USB | Keys | — | No OpenRGB match |
| 0x0220 | Razer Blade Stealth (Late 2016) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0221 | Razer BlackWidow Chroma V2 | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0224 | Razer Blade (Late 2016) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0225 | Razer Blade Pro (2017) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0226 | Razer Huntsman Elite | USB | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x0227 | Razer Huntsman | USB | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x0228 | Razer BlackWidow Elite | USB | Keys + lighting | 2/1/2 | Studio · ANSI keys |
| 0x022A | Razer Cynosa Chroma | USB | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x022B | Razer Tartarus V2 | USB | Keys + lighting | 2/1/2 | Studio · Keypad (experimental) |
| 0x022C | Razer Cynosa Chroma Pro | USB | Keys + lighting | — | Studio · ANSI keys (experimental) |
| 0x022D | Razer Blade Stealth (Mid 2017) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x022F | Razer Blade Pro FullHD (2017) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0232 | Razer Blade Stealth (Late 2017) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0233 | Razer Blade 15 (2018) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0234 | Razer Blade Pro 17 (2019) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0235 | Razer BlackWidow Lite (2018) | USB | Keys | — | No OpenRGB match |
| 0x0237 | Razer BlackWidow Essential | USB | Keys + lighting | — | Studio · Whole keyboard |
| 0x0239 | Razer Blade Stealth (2019) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x023A | Razer Blade 15 Advanced (2019) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x023B | Razer Blade 15 Base (2018) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x023F | Razer Cynosa Lite | USB | Keys + lighting | 2/1/2 | Studio · Whole keyboard |
| 0x0240 | Razer Blade 15 Mercury (2018) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0241 | Razer BlackWidow (2019) | USB | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x0243 | Razer Huntsman Tournament Edition | USB | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x0244 | Razer Tartarus Pro | USB | Keys + lighting | 2/1/2 | Studio · Keypad (experimental) |
| 0x0245 | Razer Blade 15 Mercury (Mid 2019) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0246 | Razer Blade 15 Base (Mid 2019) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x024A | Razer Blade Stealth (Late 2019) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x024B | Razer Blade Advanced (Late 2019) | USB | Keys | — | No OpenRGB match |
| 0x024C | Razer Blade Pro (Late 2019) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x024D | Razer Blade 15 Studio Edition (2019) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x024E | Razer BlackWidow V3 | USB | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x0252 | Razer Blade Stealth (Early 2020) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0253 | Razer Blade 15 Advanced (2020) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0255 | Razer Blade 15 Base (Early 2020) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0256 | Razer Blade Pro 17 (Early 2020) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0257 | Razer Huntsman Mini | USB | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x0258 | Razer BlackWidow V3 Mini HyperSpeed | Cable | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x0259 | Razer Blade Stealth (Late 2020) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x025A | Razer BlackWidow V3 Pro | Cable | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x025C | Razer BlackWidow V3 Pro | Receiver | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x025D | Razer Ornata V2 | USB | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x025E | Razer Cynosa V2 | USB | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x0266 | Razer Huntsman V2 Analog | USB | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x0268 | Razer Blade 15 Base (Late 2020) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0269 | Razer Huntsman Mini (JP) | USB | Keys + lighting | — | Studio · LED grid (experimental) |
| 0x026A | Razer Book 13 (2020) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x026B | Razer Huntsman V2 TKL | USB | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x026C | Razer Huntsman V2 | USB | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x026D | Razer Blade 15 Advanced (Early 2021) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x026E | Razer Blade 17 Pro (Early 2021) | USB | Keys | — | No OpenRGB match |
| 0x026F | Razer Blade 15 Base (Early 2021) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0270 | Razer Blade 14 (2021) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0271 | Razer BlackWidow V3 Mini HyperSpeed | Receiver | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x0276 | Razer Blade 15 Advanced (Mid 2021) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0279 | Razer Blade 17 Pro (Mid 2021) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x0282 | Razer Huntsman Mini Analog | USB | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x0287 | Razer BlackWidow V4 | USB | Keys + lighting | 3/1/0, 3/c/1 | Studio · ANSI keys (experimental) |
| 0x028A | Razer Blade 15 Advanced (Early 2022) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x028B | Razer Blade 17 (2022) | USB | Keys | — | No OpenRGB match |
| 0x028C | Razer Blade 14 (2022) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x028D | Razer BlackWidow V4 Pro | USB | Keys + lighting | 3/1/0, 3/c/1 | Studio · ANSI keys (experimental) |
| 0x028F | Razer Ornata V3 | USB | Keys + lighting | 2/1/2 | Studio · 10 zones (experimental) |
| 0x0290 | Razer DeathStalker V2 Pro | Receiver | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x0292 | Razer DeathStalker V2 Pro | Cable | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x0293 | Razer BlackWidow V4 X | USB | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x0294 | Razer Ornata V3 X | USB | Keys + lighting | 2/1/2 | Studio · 1 zone (experimental) |
| 0x0295 | Razer DeathStalker V2 | USB | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x0296 | Razer DeathStalker V2 Pro TKL | Receiver | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x0298 | Razer DeathStalker V2 Pro TKL | Cable | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x029D | Razer Blade 14 (2023) | USB | Keys | 2/1/2 | Windows key assignments only |
| 0x029E | Razer Blade 15 (2023) | USB | Keys | — | No OpenRGB match |
| 0x029F | Razer Blade 16 (2023) | USB | Keys | — | No OpenRGB match |
| 0x02A0 | Razer Blade 18 (2023) | USB | Keys | — | No OpenRGB match |
| 0x02A1 | Razer Ornata V3 | USB | Keys + lighting | 2/1/2 | Studio · 10 zones (experimental) |
| 0x02A2 | Razer Ornata V3 X | USB | Keys + lighting | 2/1/2 | Studio · 1 zone (experimental) |
| 0x02A3 | Razer Ornata V3 Tenkeyless | USB | Keys + lighting | 2/1/2 | Studio · 8 zones (experimental) |
| 0x02A5 | Razer BlackWidow V4 75% | USB | Keys + lighting | 3/1/0 | Studio · LED grid (experimental) |
| 0x02A6 | Razer Huntsman V3 Pro | USB | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x02A7 | Razer Huntsman V3 Pro TKL | USB | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x02B0 | Razer Huntsman V3 Pro Mini | USB | Keys + lighting | — | Studio · ANSI keys (experimental) |
| 0x02B6 | Razer Blade 14 (2024) | USB | Keys | — | No OpenRGB match |
| 0x02B8 | Razer Blade 18 (2024) | USB | Keys | — | No OpenRGB match |
| 0x02B9 | Razer BlackWidow V4 Mini HyperSpeed | Cable | Keys + lighting | — | Studio · LED grid (experimental) |
| 0x02BA | Razer BlackWidow V4 Mini HyperSpeed | Receiver | Keys + lighting | — | Studio · LED grid (experimental) |
| 0x02C5 | Razer Blade 14 (2025) | USB | Keys | — | No OpenRGB match |
| 0x02C6 | Razer Blade 16 (2025) | USB | Keys | — | No OpenRGB match |
| 0x02C7 | Razer Blade 18 (2025) | USB | Keys | — | No OpenRGB match |
| 0x02CD | Razer Joro | USB | Keys + lighting | — | Studio · LED grid (experimental) |
| 0x02CF | Razer Huntsman V3 Pro 8KHz | USB | Keys + lighting | — | Studio · ANSI keys (experimental) |
| 0x02D2 | Razer BlackWidow V4 Low-profile Tenkeyless HyperSpeed | Receiver | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x02D4 | Razer BlackWidow V4 Low-profile Tenkeyless HyperSpeed | Cable | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x02D5 | Razer BlackWidow V4 Tenkeyless HyperSpeed | Receiver | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x02D7 | Razer BlackWidow V4 Tenkeyless HyperSpeed | Cable | Keys + lighting | 3/c/1 | Studio · ANSI keys (experimental) |
| 0x02E0 | Razer Blade 16 (2026) | USB | Keys | — | No OpenRGB match |
| 0x02E1 | Razer Blade 18 (2026) | USB | Keys | — | No OpenRGB match |
| 0x02E3 | Razer Reclusa X Mini 65% | USB | Keys + lighting | — | Studio · LED grid (experimental) |
| 0x02EA | Razer Huntsman V3 HE Magnetic Tenkeyless 8KHz | USB | Keys + lighting | — | Studio · ANSI keys (experimental) |
| 0x0501 | Razer Kraken 7.1 | USB | Preview only | 3/c/1 | Detection only in reference data |
| 0x0504 | Razer Kraken 7.1 Chroma | USB | Preview only | 3/c/1 | Detection only in reference data |
| 0x0506 | Razer Kraken 7.1 | USB | Preview only | 3/c/1 | Detection only in reference data |
| 0x0510 | Razer Kraken 7.1 V2 | USB | Preview only | 3/c/1 | Detection only in reference data |
| 0x0517 | Razer Nommo Chroma | USB | Preview only | 1/1/3, 0/1/0 | Detection only in reference data |
| 0x0518 | Razer Nommo Pro | USB | Preview only | 1/1/3, 0/1/0 | Detection only in reference data |
| 0x0520 | Razer Kraken Tournament Edition | USB | Preview only | — | No OpenRGB match |
| 0x0527 | Razer Kraken Ultimate | USB | Preview only | 3/c/1 | Detection only in reference data |
| 0x0560 | Razer Kraken Kitty Edition V2 | USB | Preview only | 3/c/1 | Detection only in reference data |
| 0x0A24 | Razer BlackWidow V3 Tenkeyless | USB | Keys + lighting | 2/1/2 | Studio · ANSI keys (experimental) |
| 0x0A14 | Razer Wolverine Ultimate | USB | Preview only | — | Controller layout |
| 0x0A15 | Razer Wolverine Tournament Edition | USB | Preview only | — | Controller layout |
| 0x0A29 | Razer Wolverine V2 | USB | Preview only | — | Controller layout |
| 0x0A2E | Razer Wolverine V2 Chroma | USB | Preview only | — | Controller layout |
| 0x0A3F | Razer Wolverine V3 Pro | Receiver | Preview only | — | [Switch to PC mode](wolverine.md) |
| 0x0A43 | Razer Wolverine V3 Tournament Edition | USB | Preview only | — | [Switch to PC mode](wolverine.md) |
| 0x0A45 | Razer Wolverine V3 Tournament Edition | USB | Controller (experimental) | — | [PC mode](wolverine.md) |
| 0x0A4C | Razer Wolverine V3 Pro | Cable | Controller (experimental) | — | [PC mode](wolverine.md) |
| 0x0A57 | Razer Wolverine V3 Pro 8K PC | Cable | Controller (experimental) | — | [PC mode](wolverine.md) |
| 0x0A59 | Razer Wolverine V3 Pro 8K PC | Receiver | Controller (experimental) | — | [PC mode](wolverine.md) |
| 0x0A5A | Razer Wolverine V3 Tournament Edition 8K PC | USB | Controller (experimental) | — | [PC mode](wolverine.md) |
| 0x0A74 | Razer Wolverine V4 Pro | Cable | Controller (experimental) | — | [PC mode](wolverine.md) |
| 0x0A75 | Razer Wolverine V4 Pro | Cable | Controller (experimental) | — | [PC mode](wolverine.md) |
| 0x0A76 | Razer Wolverine V4 Pro | Receiver | Preview only | — | [Switch to PC mode](wolverine.md) |
| 0x0A78 | Razer Wolverine V4 Pro | Receiver | Controller (experimental) | — | [PC mode](wolverine.md) |
| 0x0A79 | Razer Wolverine V4 Pro | Receiver | Controller (experimental) | — | [PC mode](wolverine.md) |
| 0x0A7A | Razer Wolverine V4 Tournament Edition | Cable | Preview only | — | [Switch to PC mode](wolverine.md) |
| 0x0A7C | Razer Wolverine V4 Tournament Edition | Cable | Controller (experimental) | — | [PC mode](wolverine.md) |
| 0x0A7D | Razer Wolverine V4 Tournament Edition | Cable | Controller (experimental) | — | [PC mode](wolverine.md) |
| 0x0C00 | Razer Firefly | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0C01 | Razer Goliathus | USB | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x0C02 | Razer Goliathus Extended | USB | Lighting | 0/1/2 | Device-specific implementation |
| 0x0C04 | Razer Firefly V2 | USB | Lighting | 0/1/2 | Device-specific implementation |
| 0x0C05 | Razer Strider Chroma | USB | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x0C06 | Razer Goliathus Chroma 3XL | USB | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x0C08 | Razer Firefly V2 Pro | USB | Lighting | 0/1/2 | Extended lighting, test pending |
| 0x0F07 | Razer Chroma Mug Holder | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0F08 | Razer Base Station Chroma | USB | Lighting | 0/1/2 | Device-specific implementation |
| 0x0F09 | Razer Chroma Hardware Development Kit (HDK) | USB | Preview only | 2/1/2 | Detection only in reference data |
| 0x0F0D | Razer Laptop Stand Chroma | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0F12 | Razer Raptor 27 | USB | Preview only | — | No OpenRGB match |
| 0x0F13 | Lian Li O11 Dynamic - Razer Edition | USB | Preview only | 2/1/2 | Detection only in reference data |
| 0x0F17 | Razer Tomahawk ATX | USB | Preview only | — | No OpenRGB match |
| 0x0F19 | Razer Kraken Kitty Edition | USB | Preview only | 1/1/3 | Detection only in reference data |
| 0x0F1A | Razer Core X Chroma | USB | Preview only | 2/1/2 | Detection only in reference data |
| 0x0F1D | Razer Mouse Bungee V3 Chroma | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0F1F | Razer Chroma Addressable RGB Controller | USB | Preview only | — | Detection only in reference data |
| 0x0F20 | Razer Base Station V2 Chroma | USB | Preview only | 0/1/2 | Detection only in reference data |
| 0x0F21 | Razer Thunderbolt 4 Dock Chroma | USB | Preview only | 1/1/3 | Detection only in reference data |
| 0x0F26 | Razer Charging Pad Chroma | USB | Preview only | 0/c/1 | Detection only in reference data |
| 0x0F28 | Razer Raptor 27 (165Hz) | USB | Preview only | — | No OpenRGB match |
| 0x0F2B | Razer Laptop Stand Chroma V2 | USB | Preview only | 0/1/2 | Detection only in reference data |
