# CalculatorCraft

An open-source calculator for Windows, written in Rust (egui). It has a simple main screen, scientific, medical, unit, clothing-size, currency and crypto tabs, quick everyday answers, and a layout you can rebuild on every tab.

**English** · [Русский](README.ru.md)

![Eight CalculatorCraft looks](docs/screenshots/calculator.png)

*Eight looks, all made in Settings. Each has its own corner design, button layout, theme, accent and number font: leaf corners, circles, a squircle number pad, cut corners with extra keys, scoop corners on paper, a square retro LCD, capsule operators and a small-round pro layout.*

## Download

Get **CalculatorCraftSetup.exe** from [Releases](https://github.com/Un1que0ff/CalculatorCraft/releases). It installs for your user only (no administrator rights) into `%LOCALAPPDATA%\Programs\CalculatorCraft` and adds a Start menu entry, plus a desktop shortcut if you want one. You can uninstall it from Windows Settings → Apps.

There is also a portable zip. Put an empty file named `portable.txt` next to `CalculatorCraft.exe` and your profile stays in a `data` folder beside it.

## What it does

![The other tabs](docs/screenshots/tabs.png)

*Scientific, Quick answers, Units, Currency and crypto, Medical, Sizes, History with saved numbers, and Settings → Themes. Every picture is in [docs/screenshots](docs/screenshots).*

**Calculating**
- The main screen has `( ) . % + − × ÷ =` and the digits. The percent sign works the way people expect: `100+10%` = 110, `200−15%` = 170, `50×10%` = 5.
- Answer rounding on `=`: whole number, 0.0, 0.00, 0.000 or full. A long number is shortened with `…` next to its last digits and fitted to the screen.
- Scientific tab: trigonometry and hyperbolic functions (degrees or radians), logarithms, powers and roots, factorial, nCr / nPr, mod, π, e, memory.
- **Quick** tab, for popular questions answered as you type two numbers:
  - what % A is of B, A% of B, % change, plus or minus a %, A is B% of what;
  - difference, average, ratio;
  - tax/VAT, margin and markup, rule of three, split by ratio, tip and split, loan payment, savings and interest, which is cheaper, average of a list.
- Medical tab: BMI, body surface area, calories (BMR and daily need), ideal weight, body fat, dose by weight, infusion and drip rate, drug rate (mcg/kg/min → mL/h), creatinine clearance, eGFR, mean arterial pressure, QTc, pregnancy due date, maintenance fluids, heart-rate zones, lab units (mg/dL ↔ mmol/L). *For information only, not medical advice.*
- Units: length, weight, area, volume, temperature, speed, time, data, pressure, energy and more.
- Sizes: shoes, rings, women's and men's clothes, hats (EU, US, UK, Japan and others).
- Currency and crypto: fiat rates plus coins. Rates are stored offline. One **Update rates** button downloads fresh ones, from open.er-api.com (with frankfurter.dev as a backup) and CoinGecko, and they are kept until you press it again.

**History and saved numbers**
- Every answer goes to the history. Bookmark an entry with a colour of your choice.
- Save any number, not only answers: type it in, give it a name and a comment, and pick a colour. A click puts it back into the calculation.

**Look**
- Dark and light themes (Darker, Dark, OLED, Light, Lighter, or follow Windows), ready-made colour themes, and your own colours for every part of the interface. The **BrowserCraft Outline** theme matches BrowserCraft: yellow accent, outlined tabs with a glow.
- Three tab styles, as in BrowserCraft: filled, outline and underline.
- Interface size from 60% to 200% (85% by default). The window grows and shrinks with it at once; the title bar keeps Windows' own size.
- A font choice for the whole app (any font installed on your computer), and a separate one for the display and buttons. The digits on the buttons are centred for every font; a slider moves them up or down if you like.
- Five icon styles: regular, bold, fill, light, thin.
- The app icon is BrowserCraft's badger with a 7: white on a dark taskbar, black on a light one. It switches when you change the Windows mode.
- Corner designs: square, round, squircle, cut, scoop, pill. The window itself gets the same corners.
- Glow: a sheen on the selected tab and the `=` key, plus a halo on focused fields.
- Space between buttons and at the window edges can be adjusted.

**Layout editor** (Settings → Layout editor)
- Drag and drop any element on any tab: keys, the answer screen, history, saved numbers, converters, quick answers.
- Resize every element on X and Y separately. Edges snap to the grid and to the other elements.
- Build tall (portrait) or wide (landscape) layouts. Undo and redo work in the editor.

**Tabs** (Settings → Tabs, or ▾ → Manage tabs… in the title bar)
- Sort tabs by dragging, with the arrows, A–Z or back to the default order.
- Switch off the tabs you don't need. They stay in the ▾ menu, where a click brings one back.
- Add, rename and delete tabs, and choose their icons.

**Profile**
- Backup and restore (Settings → Backup and restore): one file holds your settings, layouts, themes, history and saved numbers. Restore it on another computer.
- Update check: once a day the app asks GitHub for the latest release. Only the version is compared; nothing about you is sent. When installed with the setup, **Update now** installs the new version for you.

## Keyboard

| Key | Does |
| --- | --- |
| digits, `+ - * / ( ) . %` | type |
| `Enter` or `=` | equals |
| `Backspace` | delete the last character |
| `Esc` | clear |
| `Delete` | clear the entry |
| `Ctrl+Z` | undo |
| `Ctrl+S` | save the current number |
| `Ctrl+Tab`, `Ctrl+Shift+Tab` | next / previous tab |
| `Ctrl+1` … `Ctrl+9` | go to tab 1…9 |
| `Ctrl+,` | settings |
| `Ctrl+E` | edit this tab's layout |
| `Ctrl` `+` / `Ctrl` `−` | interface size up / down by 5% |
| `Ctrl+0` | interface size back to 85% |

## Building from source

On Windows, run **build.bat**. It installs Rust and the Microsoft C++ Build Tools if they are missing, then builds `dist\CalculatorCraft.exe` and `dist\CalculatorCraftSetup.exe`.

By hand (Rust 1.85 or newer, MSVC toolchain):

```powershell
cargo test
cargo build --release
cd installer; cargo build --release
```

The setup embeds `target\release\CalculatorCraft.exe`, so build the app first.

The app draws its window with OpenGL so that the rounded corners can be see-through. If OpenGL can't start, it opens again with DirectX by itself (you can force that with the environment variable `CALCULATORCRAFT_DIRECTX=1`).

The screenshots are made by `tools\screenshots.ps1` from the looks in `tools\looks`. Each look file sets the theme, colours, corners, fonts, button layout, open tab and example history. The script runs a debug build once per look, each time from a fresh portable profile (your own profile is not touched), and saves the pictures to `docs\screenshots`.

## Releases

Push a tag `v<version>` (the version in `Cargo.toml`). GitHub Actions then builds the app and the setup and publishes them. Release notes come from `docs/release-notes/<version>.md`.

## License

[MIT](LICENSE)
