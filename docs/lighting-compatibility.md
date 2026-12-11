# Lighting compatibility

This comparison covers the 283 product IDs in Emerald's catalog. A route is shown as hexadecimal interface / HID usage page / usage. It describes discovery only. Emerald requires a matching model, a supported command family and a 91-byte feature collection before enabling the extended-matrix controls.

The 31 added mappings offer solid color, spectrum cycling, lights off and brightness. Some also expose single-color breathing or wave. These send volatile whole-device or designated-zone settings. Individual LED painting requires a separate physical layout. New mappings still need a hardware test on the listed connection. Existing specialized adapters retain their own controls.

Sources: [OpenRGB detection and controller data at 86938c5](https://github.com/CalcProgrammer1/OpenRGB/tree/86938c51c4fded54c4dcb713f0a607dde1411364/Controllers/RazerController) and [OpenRazer device capabilities at 482fa7d](https://github.com/openrazer/openrazer/tree/482fa7d66c7d63c295b2ebcf591aa799ba86eddf/daemon/openrazer_daemon/hardware).

| USB PID | Model | OpenRGB route | Emerald lighting assessment |
| --- | --- | --- | --- |
| 0x0013 | Razer Orochi 2011 | — | No matching OpenRGB detector |
| 0x0015 | Razer Naga | — | No matching OpenRGB detector |
| 0x0016 | Razer DeathAdder 3.5G | — | No matching OpenRGB detector |
| 0x001F | Razer Naga Epic | — | No matching OpenRGB detector |
| 0x0020 | Razer Abyssus 1800 | — | No matching OpenRGB detector |
| 0x0024 | Razer Mamba 2012 | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0025 | Razer Mamba 2012 | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0029 | Razer DeathAdder 3.5G Black | — | No matching OpenRGB detector |
| 0x002E | Razer Naga 2012 | — | No matching OpenRGB detector |
| 0x002F | Razer Imperator 2012 | — | No matching OpenRGB detector |
| 0x0032 | Razer Ouroboros 2012 | — | No matching OpenRGB detector |
| 0x0034 | Razer Taipan | — | No matching OpenRGB detector |
| 0x0036 | Razer Naga Hex (Red) | — | No matching OpenRGB detector |
| 0x0037 | Razer DeathAdder 2013 | — | No matching OpenRGB detector |
| 0x0038 | Razer DeathAdder 1800 | — | No matching OpenRGB detector |
| 0x0039 | Razer Orochi 2013 | — | No matching OpenRGB detector |
| 0x003E | Razer Naga Epic Chroma | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x003F | Razer Naga Epic Chroma | — | No matching OpenRGB detector |
| 0x0040 | Razer Naga 2014 | — | No matching OpenRGB detector |
| 0x0041 | Razer Naga Hex | — | No matching OpenRGB detector |
| 0x0042 | Razer Abyssus 2014 | — | No matching OpenRGB detector |
| 0x0043 | Razer DeathAdder Chroma | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0044 | Razer Mamba | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0045 | Razer Mamba | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0046 | Razer Mamba Tournament Edition | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0048 | Razer Orochi | — | No matching OpenRGB detector |
| 0x004C | Razer Diamondback Chroma | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x004F | Razer DeathAdder 2000 | — | No matching OpenRGB detector |
| 0x0050 | Razer Naga Hex V2 | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0053 | Razer Naga Chroma | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0054 | Razer DeathAdder 3500 | — | No matching OpenRGB detector |
| 0x0059 | Razer Lancehead | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x005A | Razer Lancehead | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x005B | Razer Abyssus V2 | — | No matching OpenRGB detector |
| 0x005C | Razer DeathAdder Elite | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x005E | Razer Abyssus 2000 | — | No matching OpenRGB detector |
| 0x005F | Razer DeathAdder 2000 | — | No matching OpenRGB detector |
| 0x0060 | Razer Lancehead Tournament Edition | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0062 | Razer Atheris | — | No matching OpenRGB detector |
| 0x0064 | Razer Basilisk | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0065 | Razer Basilisk Essential | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0067 | Razer Naga Trinity | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0068 | Razer Firefly Hyperflux | 0/1/2 | Added native lighting; physical test pending |
| 0x006A | Razer Abyssus Elite (D.Va Edition) | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x006B | Razer Abyssus Essential | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x006C | Razer Mamba Elite | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x006E | Razer DeathAdder Essential | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x006F | Razer Lancehead Wireless | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0070 | Razer Lancehead Wireless | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0071 | Razer DeathAdder Essential (White Edition) | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0072 | Razer Mamba Wireless | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0073 | Razer Mamba Wireless | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0077 | Razer Pro Click | — | No matching OpenRGB detector |
| 0x0078 | Razer Viper | 0/1/2 | Added native lighting; physical test pending |
| 0x007A | Razer Viper Ultimate | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x007B | Razer Viper Ultimate | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x007C | Razer DeathAdder V2 Pro | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x007D | Razer DeathAdder V2 Pro | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x007E | Razer Mouse Dock | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0080 | Razer Pro Click | — | No matching OpenRGB detector |
| 0x0083 | Razer Basilisk X HyperSpeed | — | No matching OpenRGB detector |
| 0x0084 | Razer DeathAdder V2 | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0085 | Razer Basilisk V2 | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0086 | Razer Basilisk Ultimate | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0088 | Razer Basilisk Ultimate | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x008A | Razer Viper Mini | 0/1/2 | Added native lighting; physical test pending |
| 0x008C | Razer DeathAdder V2 Mini | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x008D | Razer Naga Left-Handed Edition | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x008F | Razer Naga Pro | 0/1/2 | Added native lighting; physical test pending |
| 0x0090 | Razer Naga Pro | 0/1/2 | Added native lighting; physical test pending |
| 0x0091 | Razer Viper 8KHz | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0094 | Razer Orochi V2 | — | No matching OpenRGB detector |
| 0x0095 | Razer Orochi V2 | — | No matching OpenRGB detector |
| 0x0096 | Razer Naga X | — | No matching OpenRGB detector |
| 0x0098 | Razer DeathAdder Essential (2021) | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0099 | Razer Basilisk V3 | 3/c/1 | Detector match; additional protocol or capability evidence needed |
| 0x009A | Razer Pro Click Mini | — | No matching OpenRGB detector |
| 0x009C | Razer DeathAdder V2 X HyperSpeed | — | No matching OpenRGB detector |
| 0x009E | Razer Viper Mini Signature Edition | — | No matching OpenRGB detector |
| 0x009F | Razer Viper Mini Signature Edition | — | No matching OpenRGB detector |
| 0x00A1 | Razer DeathAdder V2 Lite | — | No matching OpenRGB detector |
| 0x00A3 | Razer Cobra | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x00A4 | Razer Mouse Dock Pro | 0/1/2 | Existing specialized adapter |
| 0x00A5 | Razer Viper V2 Pro | — | No matching OpenRGB detector |
| 0x00A6 | Razer Viper V2 Pro | — | No matching OpenRGB detector |
| 0x00A7 | Razer Naga V2 Pro | 0/1/2 | Added native lighting; physical test pending |
| 0x00A8 | Razer Naga V2 Pro | 0/1/2 | Added native lighting; physical test pending |
| 0x00AA | Razer Basilisk V3 Pro | 0/1/2 | Existing specialized adapter |
| 0x00AB | Razer Basilisk V3 Pro | 0/1/2 | Existing specialized adapter |
| 0x00AF | Razer Cobra Pro | 0/1/2 | Added native lighting; physical test pending |
| 0x00B0 | Razer Cobra Pro | 0/1/2 | Added native lighting; physical test pending |
| 0x00B2 | Razer DeathAdder V3 | — | No matching OpenRGB detector |
| 0x00B3 | Razer HyperPolling Wireless Dongle | — | No matching OpenRGB detector |
| 0x00B4 | Razer Naga V2 HyperSpeed | — | No matching OpenRGB detector |
| 0x00B6 | Razer DeathAdder V3 Pro | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x00B7 | Razer DeathAdder V3 Pro | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x00B8 | Razer Viper V3 HyperSpeed | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x00B9 | Razer Basilisk V3 X HyperSpeed | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x00BE | Razer DeathAdder V4 Pro | — | No matching OpenRGB detector |
| 0x00BF | Razer DeathAdder V4 Pro | — | No matching OpenRGB detector |
| 0x00C0 | Razer Viper V3 Pro | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x00C1 | Razer Viper V3 Pro | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x00C2 | Razer DeathAdder V3 Pro | — | No matching OpenRGB detector |
| 0x00C3 | Razer DeathAdder V3 Pro | — | No matching OpenRGB detector |
| 0x00C4 | Razer DeathAdder V3 HyperSpeed | — | No matching OpenRGB detector |
| 0x00C5 | Razer DeathAdder V3 HyperSpeed | — | No matching OpenRGB detector |
| 0x00C7 | Razer Pro Click V2 Vertical Edition | — | No matching OpenRGB detector |
| 0x00C8 | Razer Pro Click V2 Vertical Edition | — | No matching OpenRGB detector |
| 0x00CB | Razer Basilisk V3 35K | 3/c/1 | Added native lighting; physical test pending |
| 0x00CC | Razer Basilisk V3 Pro 35K | 0/1/2 | Added native lighting; physical test pending |
| 0x00CD | Razer Basilisk V3 Pro 35K | 0/1/2 | Added native lighting; physical test pending |
| 0x00D0 | Razer Pro Click V2 | — | No matching OpenRGB detector |
| 0x00D1 | Razer Pro Click V2 | — | No matching OpenRGB detector |
| 0x00D3 | Razer Basilisk Mobile | — | No matching OpenRGB detector |
| 0x00D4 | Razer Basilisk Mobile | — | No matching OpenRGB detector |
| 0x00D6 | Razer Basilisk V3 Pro 35K Phantom Green Edition | 0/1/2 | Added native lighting; physical test pending |
| 0x00D7 | Razer Basilisk V3 Pro 35K Phantom Green Edition | 0/1/2 | Added native lighting; physical test pending |
| 0x00DA | Razer Cobra HyperSpeed | — | No matching OpenRGB detector |
| 0x00DB | Razer Cobra HyperSpeed | — | No matching OpenRGB detector |
| 0x00DE | Razer Viper V3 Pro SE | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x00DF | Razer Viper V3 Pro SE | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x00E0 | Razer Orochi V2 2026 | — | No matching OpenRGB detector |
| 0x00E5 | Razer Viper V4 Pro | — | No matching OpenRGB detector |
| 0x00E6 | Razer Viper V4 Pro | — | No matching OpenRGB detector |
| 0x00F1 | Razer Mouse Dock V2 Pro | 3/c/1 | Detector match; additional protocol or capability evidence needed |
| 0x010D | Razer BlackWidow Ultimate 2012 | — | No matching OpenRGB detector |
| 0x010E | Razer BlackWidow Classic (Alternate) | — | No matching OpenRGB detector |
| 0x010F | Razer Anansi | — | No matching OpenRGB detector |
| 0x0111 | Razer Nostromo | — | No matching OpenRGB detector |
| 0x0113 | Razer Orbweaver | — | No matching OpenRGB detector |
| 0x0118 | Razer DeathStalker (Essential) | — | No matching OpenRGB detector |
| 0x011A | Razer BlackWidow Ultimate 2013 | — | No matching OpenRGB detector |
| 0x011B | Razer BlackWidow Stealth | — | No matching OpenRGB detector |
| 0x011C | Razer BlackWidow Tournament Edition 2014 | — | No matching OpenRGB detector |
| 0x0201 | Razer Tartarus | — | No matching OpenRGB detector |
| 0x0202 | Razer DeathStalker Expert | — | No matching OpenRGB detector |
| 0x0203 | Razer BlackWidow Chroma | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0204 | Razer DeathStalker Chroma | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0205 | Razer Blade Stealth | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0207 | Razer Orbweaver Chroma | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0208 | Razer Tartarus Chroma | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0209 | Razer BlackWidow Tournament Edition Chroma | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x020F | Razer Blade QHD | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0210 | Razer Blade Pro (Late 2016) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0211 | Razer BlackWidow Chroma (Overwatch) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0214 | Razer BlackWidow Ultimate 2016 | — | No matching OpenRGB detector |
| 0x0215 | Razer Core | 0/ff00/1 | Detector match; additional protocol or capability evidence needed |
| 0x0216 | Razer BlackWidow X Chroma | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0217 | Razer BlackWidow X Ultimate | — | No matching OpenRGB detector |
| 0x021A | Razer BlackWidow X Tournament Edition Chroma | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x021E | Razer Ornata Chroma | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x021F | Razer Ornata | — | No matching OpenRGB detector |
| 0x0220 | Razer Blade Stealth (Late 2016) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0221 | Razer BlackWidow Chroma V2 | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0224 | Razer Blade (Late 2016) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0225 | Razer Blade Pro (2017) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0226 | Razer Huntsman Elite | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x0227 | Razer Huntsman | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x0228 | Razer BlackWidow Elite | 2/1/2 | Existing specialized adapter |
| 0x022A | Razer Cynosa Chroma | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x022B | Razer Tartarus V2 | 2/1/2 | Added native lighting; physical test pending |
| 0x022C | Razer Cynosa Chroma Pro | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x022D | Razer Blade Stealth (Mid 2017) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x022F | Razer Blade Pro FullHD (2017) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0232 | Razer Blade Stealth (Late 2017) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0233 | Razer Blade 15 (2018) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0234 | Razer Blade Pro 17 (2019) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0235 | Razer BlackWidow Lite (2018) | — | No matching OpenRGB detector |
| 0x0237 | Razer BlackWidow Essential | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x0239 | Razer Blade Stealth (2019) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x023A | Razer Blade 15 Advanced (2019) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x023B | Razer Blade 15 Base (2018) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x023F | Razer Cynosa Lite | 2/1/2 | Added native lighting; physical test pending |
| 0x0240 | Razer Blade 15 Mercury (2018) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0241 | Razer BlackWidow (2019) | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x0243 | Razer Huntsman Tournament Edition | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x0244 | Razer Tartarus Pro | 2/1/2 | Added native lighting; physical test pending |
| 0x0245 | Razer Blade 15 Mercury (Mid 2019) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0246 | Razer Blade 15 Base (Mid 2019) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x024A | Razer Blade Stealth (Late 2019) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x024B | Razer Blade Advanced (Late 2019) | — | No matching OpenRGB detector |
| 0x024C | Razer Blade Pro (Late 2019) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x024D | Razer Blade 15 Studio Edition (2019) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x024E | Razer BlackWidow V3 | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x0252 | Razer Blade Stealth (Early 2020) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0253 | Razer Blade 15 Advanced (2020) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0255 | Razer Blade 15 Base (Early 2020) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0256 | Razer Blade Pro 17 (Early 2020) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0257 | Razer Huntsman Mini | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x0258 | Razer BlackWidow V3 Mini HyperSpeed | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x0259 | Razer Blade Stealth (Late 2020) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x025A | Razer BlackWidow V3 Pro | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x025C | Razer BlackWidow V3 Pro | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x025D | Razer Ornata V2 | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x025E | Razer Cynosa V2 | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x0266 | Razer Huntsman V2 Analog | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x0268 | Razer Blade 15 Base (Late 2020) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0269 | Razer Huntsman Mini (JP) | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x026A | Razer Book 13 (2020) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x026B | Razer Huntsman V2 TKL | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x026C | Razer Huntsman V2 | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x026D | Razer Blade 15 Advanced (Early 2021) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x026E | Razer Blade 17 Pro (Early 2021) | — | No matching OpenRGB detector |
| 0x026F | Razer Blade 15 Base (Early 2021) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0270 | Razer Blade 14 (2021) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0271 | Razer BlackWidow V3 Mini HyperSpeed | 3/c/1 | Added native lighting; physical test pending |
| 0x0276 | Razer Blade 15 Advanced (Mid 2021) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0279 | Razer Blade 17 Pro (Mid 2021) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0282 | Razer Huntsman Mini Analog | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x0287 | Razer BlackWidow V4 | 3/1/0, 3/c/1 | Existing keyboard effects, exact HID route |
| 0x028A | Razer Blade 15 Advanced (Early 2022) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x028B | Razer Blade 17 (2022) | — | No matching OpenRGB detector |
| 0x028C | Razer Blade 14 (2022) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x028D | Razer BlackWidow V4 Pro | 3/1/0, 3/c/1 | Existing keyboard effects, exact HID route |
| 0x028F | Razer Ornata V3 | 2/1/2 | Added native lighting; physical test pending |
| 0x0290 | Razer DeathStalker V2 Pro | 2/1/2 | Added native lighting; physical test pending |
| 0x0292 | Razer DeathStalker V2 Pro | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x0293 | Razer BlackWidow V4 X | 2/1/2 | Added native lighting; physical test pending |
| 0x0294 | Razer Ornata V3 X | 2/1/2 | Added native lighting; physical test pending |
| 0x0295 | Razer DeathStalker V2 | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x0296 | Razer DeathStalker V2 Pro TKL | 2/1/2 | Added native lighting; physical test pending |
| 0x0298 | Razer DeathStalker V2 Pro TKL | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x029D | Razer Blade 14 (2023) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x029E | Razer Blade 15 (2023) | — | No matching OpenRGB detector |
| 0x029F | Razer Blade 16 (2023) | — | No matching OpenRGB detector |
| 0x02A0 | Razer Blade 18 (2023) | — | No matching OpenRGB detector |
| 0x02A1 | Razer Ornata V3 | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x02A2 | Razer Ornata V3 X | 2/1/2 | Added native lighting; physical test pending |
| 0x02A3 | Razer Ornata V3 Tenkeyless | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x02A5 | Razer BlackWidow V4 75% | 3/1/0 | Existing keyboard effects, exact HID route |
| 0x02A6 | Razer Huntsman V3 Pro | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x02A7 | Razer Huntsman V3 Pro TKL | 3/c/1 | Added native lighting; physical test pending |
| 0x02B0 | Razer Huntsman V3 Pro Mini | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x02B6 | Razer Blade 14 (2024) | — | No matching OpenRGB detector |
| 0x02B8 | Razer Blade 18 (2024) | — | No matching OpenRGB detector |
| 0x02B9 | Razer BlackWidow V4 Mini HyperSpeed | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x02BA | Razer BlackWidow V4 Mini HyperSpeed | — | No matching OpenRGB detector |
| 0x02C5 | Razer Blade 14 (2025) | — | No matching OpenRGB detector |
| 0x02C6 | Razer Blade 16 (2025) | — | No matching OpenRGB detector |
| 0x02C7 | Razer Blade 18 (2025) | — | No matching OpenRGB detector |
| 0x02CD | Razer Joro | — | No matching OpenRGB detector; existing Emerald adapter retained |
| 0x02CF | Razer Huntsman V3 Pro 8KHz | — | No matching OpenRGB detector |
| 0x02D2 | Razer BlackWidow V4 Low-profile Tenkeyless HyperSpeed | 2/1/2 | Added native lighting; physical test pending |
| 0x02D4 | Razer BlackWidow V4 Low-profile Tenkeyless HyperSpeed | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x02D5 | Razer BlackWidow V4 Tenkeyless HyperSpeed | 2/1/2 | Added native lighting; physical test pending |
| 0x02D7 | Razer BlackWidow V4 Tenkeyless HyperSpeed | 3/c/1 | Existing keyboard effects, exact HID route |
| 0x02E0 | Razer Blade 16 (2026) | — | No matching OpenRGB detector |
| 0x02E1 | Razer Blade 18 (2026) | — | No matching OpenRGB detector |
| 0x02E3 | Razer Reclusa X Mini 65% | — | No matching OpenRGB detector |
| 0x02EA | Razer Huntsman V3 HE Magnetic Tenkeyless 8KHz | — | No matching OpenRGB detector |
| 0x0501 | Razer Kraken 7.1 | 3/c/1 | Detector match; additional protocol or capability evidence needed |
| 0x0504 | Razer Kraken 7.1 Chroma | 3/c/1 | Detector match; additional protocol or capability evidence needed |
| 0x0506 | Razer Kraken 7.1 | 3/c/1 | Detector match; additional protocol or capability evidence needed |
| 0x0510 | Razer Kraken 7.1 V2 | 3/c/1 | Detector match; additional protocol or capability evidence needed |
| 0x0517 | Razer Nommo Chroma | 1/1/3, 0/1/0 | Detector match; additional protocol or capability evidence needed |
| 0x0518 | Razer Nommo Pro | 1/1/3, 0/1/0 | Detector match; additional protocol or capability evidence needed |
| 0x0520 | Razer Kraken Tournament Edition | — | No matching OpenRGB detector |
| 0x0527 | Razer Kraken Ultimate | 3/c/1 | Detector match; additional protocol or capability evidence needed |
| 0x0560 | Razer Kraken Kitty Edition V2 | 3/c/1 | Detector match; additional protocol or capability evidence needed |
| 0x0A24 | Razer BlackWidow V3 Tenkeyless | 2/1/2 | Existing keyboard effects, exact HID route |
| 0x0C00 | Razer Firefly | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0C01 | Razer Goliathus | 0/1/2 | Added native lighting; physical test pending |
| 0x0C02 | Razer Goliathus Extended | 0/1/2 | Existing specialized adapter |
| 0x0C04 | Razer Firefly V2 | 0/1/2 | Existing specialized adapter |
| 0x0C05 | Razer Strider Chroma | 0/1/2 | Added native lighting; physical test pending |
| 0x0C06 | Razer Goliathus Chroma 3XL | 0/1/2 | Added native lighting; physical test pending |
| 0x0C08 | Razer Firefly V2 Pro | 0/1/2 | Added native lighting; physical test pending |
| 0x0F07 | Razer Chroma Mug Holder | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0F08 | Razer Base Station Chroma | 0/1/2 | Existing specialized adapter |
| 0x0F09 | Razer Chroma Hardware Development Kit (HDK) | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0F0D | Razer Laptop Stand Chroma | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0F12 | Razer Raptor 27 | — | No matching OpenRGB detector |
| 0x0F13 | Lian Li O11 Dynamic - Razer Edition | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0F17 | Razer Tomahawk ATX | — | No matching OpenRGB detector |
| 0x0F19 | Razer Kraken Kitty Edition | 1/1/3 | Detector match; additional protocol or capability evidence needed |
| 0x0F1A | Razer Core X Chroma | 2/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0F1D | Razer Mouse Bungee V3 Chroma | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0F1F | Razer Chroma Addressable RGB Controller | — | Detector match; additional protocol or capability evidence needed |
| 0x0F20 | Razer Base Station V2 Chroma | 0/1/2 | Detector match; additional protocol or capability evidence needed |
| 0x0F21 | Razer Thunderbolt 4 Dock Chroma | 1/1/3 | Detector match; additional protocol or capability evidence needed |
| 0x0F26 | Razer Charging Pad Chroma | 0/c/1 | Detector match; additional protocol or capability evidence needed |
| 0x0F28 | Razer Raptor 27 (165Hz) | — | No matching OpenRGB detector |
| 0x0F2B | Razer Laptop Stand Chroma V2 | 0/1/2 | Detector match; additional protocol or capability evidence needed |
