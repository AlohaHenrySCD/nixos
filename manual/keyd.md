# keyd — physical keys

The Asahi host selects the Mac bottom-row layout with `my.keyd.keymapIds` for `05ac:0342:89b7fedc` (Apple SPI Keyboard) and the standard PC bottom-row layout with `my.keyd.standardKeymapIds` for `k:3554:fa09` (Kzzi 2.4G via Compx 2.4G Wireless Receiver). The default device group excludes `1d50:615e` (pskeeb5, which has its own ZMK layout) and explicitly includes the three mouse IDs listed in the source.

## On this page

[Main layer](#main-layer) · [Navigation layer](#navigation-layer) · [Number and function-key layer](#number-and-function-key-layer) · [Symbol layer](#symbol-layer)

[Useful sequences](#useful-sequences)

## Main layer

All keys in this section are **physical** keys.

| Physical key | Output / action |
| --- | --- |
| Esc, `` ` `` (Grave) | Tap for `Ctrl+Shift+F12` (Fcitx5 toggle) or hold for 150 ms for `Caps Lock` |
| `1`, `2` | `Ctrl+Shift+C`, `Ctrl+Shift+V` (terminal copy/paste) |
| `3`, `4`, `5` | `Ctrl+C`, `Ctrl+V`, `Ctrl+X` |
| `6`, `7` | Brightness down / up |
| `8`, `9`, `0` | Mute / volume down / volume up |
| Left Shift | `Esc` |
| Backspace | Toggle the `plain` layer for literal digits, letters and punctuation. Press again to return. |
| Caps Lock | `Backspace` |
| Right Shift | `Delete` |
| Left Ctrl | Toggle the `raw` layer. Press again to return. |
| Left Alt (Mac) / Left Super (PC) | Hold the `symbol` layer |
| Left Meta (Mac) / Left Alt (PC) | Hold the `num` layer |
| Right Meta (Mac) / Right Alt (PC) | Hold the `nav` layer |
| Right Alt (Mac) / Right Ctrl (PC) | Disabled (`noop`) on the main layer. Sends `@` on the symbol layer. |
| Mouse back / forward button | Hold Ctrl / Meta (default device group) |

Tap a home-row key to type its character, or hold it for 150 ms to use the modifier or layer below.

| Physical key | Hold action |
| --- | --- |
| `a` | Alt |
| `s`, `l` | Meta / Super |
| `d`, `k` | Shift |
| `f`, `j` | Ctrl |
| `g`, `h` | `symbol` layer |
| `;` | AltGr |

Backspace switches `1…0` and the 30 letter and punctuation keys to literal input. In this `plain` layer, the edge keys and bottom-row layer keys keep their main-layer actions. Left Ctrl switches to `raw`, which restores native behavior to every remapped keyboard key except Left Ctrl itself.

## Navigation layer

Hold Right Meta (Mac) / Right Alt (PC).

| Physical keys | Outputs in the same order |
| --- | --- |
| `1`, `2` | `Ctrl+Shift+C`, `Ctrl+Shift+V` (terminal copy/paste) |
| `3`, `4`, `5` | `Ctrl+C`, `Ctrl+V`, `Ctrl+X` |
| `j k l ;` | Left, Down, Up, Right arrows |
| `m , . /` | Home, Page Down, Page Up, End |
| `x c` | Page Up, Page Down |
| `w e` | `Ctrl+Shift+U`, `Ctrl+Shift+D` (Kitty half-page scroll) |
| `a s d f b` | `Ctrl+A`, `Ctrl+U`, `Ctrl+D`, `Ctrl+F`, `Ctrl+B` (application-dependent) |

`6…0`, `-`, `=` and `q r t y u i o p g h z v n` are disabled. Esc and Grave keep their main-layer behavior.

## Number and function-key layer

Hold Left Meta (Mac) / Left Alt (PC).

| Physical keys | Outputs in the same order |
| --- | --- |
| `q w e r t y u i o p` | F1…F10 |
| `b n` | F11, F12 |
| `a s d f g h j k l ;` | `1 2 3 4 5 6 7 8 9 0`. Tap `s` / `l` for `2` / `9`, or hold for 150 ms for Super. Tap `f` / `j` for `4` / `7`, or hold for 150 ms for Ctrl. |
| `z x c v` | `+`, `-`, `*`, `/` |
| `m , . /` | `-`, `=`, `.`, `%` |

`1…0`, `-` and `=` are disabled. Esc and Grave keep their main-layer behavior.

## Symbol layer

Hold Left Alt (Mac) / Left Super (PC), or hold `g` or `h` for 150 ms. To type `&` on `g`, hold `h`. To type `#` on `h`, hold `g`. The bottom-row symbol key works for both.

| Physical keys | Outputs in the same order |
| --- | --- |
| `q w e r t` | Backtick, `<`, `>`, `-`, `$` |
| `y u i o p` | `^`, `{`, `}`, vertical bar, `'` |
| `a s d f g` | `!`, `:`, `_`, `=`, `&` |
| `h j k l ;` | `#`, `(`, `)`, `"`, `;` |
| `z x c v b` | `~`, `?`, `[`, `]`, `+` |
| `n m , . /` | Backslash, `*`, `,`, `.`, `/` |
| Left Ctrl, Right Alt (Mac) / Right Ctrl (PC) | `%`, `@` |

`1…0`, `-` and `=` are disabled (`noop`) on the symbol and number layers; the navigation layer keeps `1…5` for copy/paste and disables `6…0`, `-` and `=`. Esc and Grave keep their main-layer behavior on all three.

## Useful sequences

| Shortcut | Use |
| --- | --- |
| `1 → switch app → 2` | Copy/paste terminal text. Use physical `3` / `4` for ordinary GUI copy/paste. |
| Hold Right Meta (Mac) / Right Alt (PC) + `w` / `e` | Scroll Kitty history up / down by half a page |
| Hold Left Meta (Mac) / Left Alt (PC) + `w` / `q` | Open the screenshot selector (F2) / take a screen screenshot (F1) |
| Hold Left Meta (Mac) / Left Alt (PC) + `a…;` | Type digits `1…0`. Hold `s` / `l` for Super combinations or `f` / `j` for Ctrl combinations. |
| Tap Backspace | Toggle the `plain` layer on / off |
| Tap Left Ctrl | Toggle the original (`raw`) keyboard layout on / off |
| Hold `s` + `t` | Open Kitty with Super+T |
| Hold Left Alt (Mac) / Left Super (PC) or `g` / `h`, then press `c` / `v` | Type `[` / `]` |
| Tap physical Esc or `` ` `` → type pinyin | Toggle Fcitx5 and compose text. Hold for Caps Lock. |
| Physical Caps Lock / physical Right Shift | Delete the previous / next character (`Backspace` / `Delete`) |
| Physical Left Shift | Send `Esc` |

Unlisted keys keep their inherited behavior. Press Backspace again to leave `plain`, or Left Ctrl again to leave `raw`. The default device group maps only the mouse back/forward buttons to held Ctrl/Super.

---

[Asahi device selection](../hosts/asahi/default.nix) · [Shared keymap and mouse rules](../modules/keyd.nix) · Checked 2026-12-16 · [Index](shortcuts.md) · [Find by task](task-index.md)
