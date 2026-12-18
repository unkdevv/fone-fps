<p align="center">
  <img src="assets/icon.png" alt="Fone FPS icon" width="96">
</p>

<h1 align="center">Fone FPS: Headphone Left/Right Test, Swap L/R Channels & FPS Equalizer for Windows</h1>

<p align="center">
  <b>Check in one click whether your headphones are reversed, fix them system-wide with a hotkey, test your 3D sound stage and load the EQ that pros use to hear footsteps in Valorant, CS2, Apex, Fortnite and Warzone.</b>
</p>

<p align="center">
  <a href="https://github.com/unkdevv/fone-fps/releases/latest"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows%2010%2F11-ff8c28?style=for-the-badge&logo=windows&logoColor=white"></a>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-egui-1f1f1f?style=for-the-badge&logo=rust">
  <img alt="MIT license" src="https://img.shields.io/badge/License-MIT-2f80ed?style=for-the-badge">
</p>

<p align="center">
  <img src="docs/hero.png" alt="Fone FPS: headphone left right channel test, 3D spatial audio test, swap L/R channels and FPS EQ presets for Windows" width="100%">
</p>

**Fone FPS** is a free, open-source and portable Windows app for gamers who care about positional audio. It answers the three questions every FPS player has about their headset:

1. **Which side is left and which is right?** Play a sound in the left channel, the right channel or both, and watch the per-ear meters.
2. **Can I hear where enemies are?** A 3D spatial audio test moves footsteps around your head on a 360° radar, so you can judge your headphone imaging and sound stage.
3. **How do I fix it?** One click, or the **F8** hotkey in the middle of a match, swaps the left and right audio channels for the whole PC. One-click EQ presets tune your headset for footsteps, and a reset button brings everything back to default.

The interface is available in **English and Brazilian Portuguese** (it follows your Windows language; switch any time with EN / PT).

---

## Download

1. Download **`Fone-FPS-windows-x64.exe`** from the [latest release](https://github.com/unkdevv/fone-fps/releases/latest). There is no installer: it is a single portable `.exe` of about 6 MB.
2. For **swap** and **EQ**, install the free [Equalizer APO](https://sourceforge.net/projects/equalizerapo/). On first launch Fone FPS turns Equalizer APO on for the output you actually use (and your headsets): just click **Set up** and accept the Windows prompt.
   The left/right and 3D tests work without Equalizer APO.

Windows SmartScreen may warn about an unsigned app the first time: click **More info → Run anyway**, or [build it from source](#build-from-source).

## Features

<p align="center">
  <img src="docs/features.png" alt="Left right center headphone test, swap L/R channels with hotkey, 3D spatial audio radar and FPS equalizer presets" width="85%">
</p>

| Feature | What it does |
| --- | --- |
| **Left / Right / Center test** | Plays pink-noise bursts, footsteps or a beep in one channel only. The other ear stays completely silent, so a reversed headset is obvious. |
| **3D spatial audio test** | *L–R sweep* moves the sound side to side, *360° orbit* circles your head, and clicking the radar places the sound anywhere. Uses interaural time and level differences, head shadow and a short room reverb for a natural, out-of-head sound. |
| **Swap L/R channels** | Reverses left and right for every app and game (Discord, Spotify, Valorant, CS2...). An animated headset shows the current state, and the side test shows where each sound really comes out. |
| **Global hotkey** | **F8** by default, works while the game has focus. Click the hotkey button to pick another key (F1–F12, Insert, Home, End, Page Up/Down). A short beep confirms: rising = swapped, falling = normal. |
| **FPS EQ presets** | Six one-click presets plus a 10-band graphic EQ from 31 Hz to 16 kHz. Pre-amp is set automatically, so boosts never clip. |
| **Reset EQ** | Back to a flat, untouched sound in one click. |
| **Left / right volume** | Make only the left or only the right side louder (-12 to +6 dB), system-wide. It follows the swap: when channels are swapped, the *Left* control moves the ear where the left side now plays. |
| **Automatic test output** | Test sounds go to the Windows default output, the same one your games and Discord use, so the test hears exactly what the swap and EQ change. You can still pick any output by hand. |
| **Automatic setup** | Checks that Equalizer APO is active on the output in use (for example a headset plugged into your monitor) and enables it there for you. Changes apply instantly, even mid-match. |
| **Built to stay open in-game** | ~0% CPU and about 10–25 MB of RAM in the background: no redraws while idle, the audio device is only opened during a test, and memory is released when you switch back to the game. |

## EQ presets for hearing footsteps

| Preset | Best for | 31 | 62 | 125 | 250 | 500 | 1k | 2k | 4k | 8k | 16k |
| --- | --- | --: | --: | --: | --: | --: | --: | --: | --: | --: | --: |
| **Footsteps** | CS2, Valorant, Rainbow Six Siege | -5 | -4 | -3 | -1 | 0 | +1 | +4 | +6 | +3 | 0 |
| **Competitive** | Long ranked sessions | -3 | -2 | -1 | 0 | 0 | +1 | +3 | +4 | +2 | +1 |
| **Anti-explosion** | Warzone, Battlefield, PUBG | -9 | -7 | -4 | -1 | 0 | 0 | +1 | +2 | +1 | 0 |
| **Clarity** | Detail and positioning | -2 | -1 | -1 | 0 | 0 | 0 | +1 | +2 | +4 | +3 |
| **Voice** | Team comms, Discord | -4 | -3 | -1 | 0 | +1 | +3 | +3 | +1 | 0 | -1 |
| **Immersive** | Single-player, movies | +4 | +3 | +1 | 0 | -1 | -1 | 0 | +2 | +3 | +2 |

Values are in dB. Footsteps, reloads and armor sounds sit mostly between 2 and 5 kHz; cutting the low end stops explosions and gunfire from masking them.

## How it works

- **Tests**: audio is synthesized in real time with [`cpal`](https://github.com/RustAudio/cpal) (WASAPI) and the UI is drawn with [`egui`](https://github.com/emilk/egui) over OpenGL.
- **Swap and EQ**: Fone FPS writes a small config file, `fone-fps.txt`, into the Equalizer APO config folder and adds one line, `Include: fone-fps.txt`, to `config.txt` (backed up first as `config-backup-fonefps.txt`). Swapping and the per-side volume use a single `Copy` line (for example `Copy: L=R R=1.41*L`), the EQ uses `GraphicEQ`, and a `Preamp` lowers the EQ by its largest boost so it never clips. All of it is applied by Equalizer APO inside the Windows audio engine with no added latency. The settings keep working after you close Fone FPS; keep it open (minimized) only if you want the hotkey.
- **Setup**: Equalizer APO only processes the devices it is enabled on. Fone FPS picks the output in use plus your headphones (Windows form factor *Headphones* or *Headset*) that don't have it yet, opens Equalizer APO's own Device Selector, ticks them, confirms and restarts Windows audio. Devices that already have it are never touched. If anything doesn't match, the window stays open so you can tick your headset by hand.
- Fone FPS never touches game files or game memory: it only changes the Windows audio output, the same way any system equalizer does.

## FAQ

<details>
<summary><b>How do I test if my headphones are left/right reversed?</b></summary>

Open Fone FPS and click **LEFT**. If you hear the sound in your right ear, your headphones or audio settings are reversed. Click the headset under **Swap left / right** (or press F8) and run the test again.
</details>

<details>
<summary><b>How do I swap left and right audio channels in Windows 10 or Windows 11?</b></summary>

Windows has no built-in option for it. Install Equalizer APO, let Fone FPS set it up, then click **Swap left / right** or press **F8**. The swap applies to every app and game until you switch it back.
</details>

<details>
<summary><b>What is the best EQ to hear footsteps in Valorant, CS2 or Apex Legends?</b></summary>

Start with **Footsteps**. If it sounds too sharp after a few matches, switch to **Competitive**. In games full of explosions (Warzone, Battlefield), use **Anti-explosion**.
</details>

<details>
<summary><b>Why is it harder to tell front from back than left from right?</b></summary>

With stereo headphones, your brain locates front and back mostly from the shape of your own ears, which headphones bypass. Left and right are easy; front and back are always harder, even in games with HRTF. Use the 360° test to learn how your headset presents sounds behind you.
</details>

<details>
<summary><b>Does it work with wireless and USB headsets (Astro, HyperX, Logitech, SteelSeries, Razer)?</b></summary>

The tests work with any output device. Swap and EQ work on any device that Equalizer APO supports, which includes most USB and wireless gaming headsets. Headsets with separate *Game* and *Voice* outputs get both enabled, so game audio and team chat are swapped together.
</details>

<details>
<summary><b>Can I make only one side of my headset louder?</b></summary>

Yes. Use **Left / right volume** at the bottom of the app: the change is applied while you drag. Boosting a side really makes it louder; if it distorts at full Windows volume, lower the other side instead.
</details>

<details>
<summary><b>Will it slow down my game?</b></summary>

No. In the background Fone FPS uses about 0% CPU and roughly 10–25 MB of RAM, and the EQ itself runs inside Windows audio, not in the app.
</details>

<details>
<summary><b>The swap or the EQ does nothing. What now?</b></summary>

Equalizer APO is either not installed or not enabled on the output you are using. When it is working, the top of the app says *Equalizer APO active on ...*. If not, click **Set up**, or **Pick headset in Equalizer APO** to choose by hand, then restart your PC if nothing changes.
</details>

## Build from source

Requires [Rust](https://rustup.rs) (stable, MSVC toolchain) on Windows.

```powershell
git clone https://github.com/unkdevv/fone-fps.git
cd fone-fps
cargo build --release
.\target\release\fone-fps.exe
```

## License

[MIT](LICENSE). Equalizer APO is a separate project with its own license.
