<p align="center">
  <img src="assets/banner.svg" alt="Rust Cop: an on-rails light-gun shooter written in Rust with Bevy. Version 1.0, from BlackFlagBytes." width="820">
</p>

<h3 align="center">Six rounds, three barrels, and a car that takes every bullet personally.</h3>

<p align="center">
  An on-rails light-gun shooter in the spirit of Virtua Cop 2, built in Rust with Bevy by the indie studio BlackFlagBytes.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/rust-edition%202021-orange.svg" alt="Rust, edition 2021">
  <img src="https://img.shields.io/badge/bevy-0.16-232326.svg" alt="Bevy 0.16">
  <img src="https://img.shields.io/badge/platform-Windows-lightgrey.svg" alt="Windows">
  <img src="https://img.shields.io/badge/status-1.0%20final-green.svg" alt="Status: 1.0, final release">
</p>

<p align="center">
  <b>English</b> · <a href="README.tr.md">Türkçe</a> · <a href="README.zh-CN.md">简体中文</a>
</p>

---

> **Project status: finished.** This project was an experiment for me: I wanted to find out what making a game in Rust is like. It was a lot of fun, and I learned a lot. With version 1.0, Rust Cop is complete as far as I am concerned, and I am not planning to develop it any further. The code is MIT-licensed, so anyone is welcome to fork it, pick up where I left off, change it, or turn it into a game of their own. The road is yours. Good luck!

<p align="center">
  <img src="assets/screens/gameplay.gif" alt="Area 1: enemies step out, a barrel blows two of them away and the score ticks up in the hazard-stripe HUD. Area 5: the blue sedan starts smoking, the revolver reloads, and the car catches fire" width="760">
</p>

## Why look at this?

- **A car that comes apart where you hit it.** Glass, lights, tyres, mirrors and doors each break on their own, then it smokes, burns and goes up with everyone behind it.
- **Barrels that reward crowds.** Three of them, and the more enemies stand around one, the better it pays.
- **A test bot that plays the whole level** through the same code path as you and writes down every frame. Latest run: cleared in 64.4 s, 37 of 39 shots on target, about 239 FPS.
- **A game built in Rust for real**, worked on in the open from the first commit to 1.0, including a straight answer to "should you make a game in Rust?" further down.

## Play it

**Build 1.0.0 from source** with stable Rust:

```sh
git clone https://github.com/hytztrk-ux/rust-cop
cd rust-cop
cargo run --release
```

The first build compiles Bevy and takes several minutes. Run it from the repository root, because the game loads its files from `assets/`. One level, tested on Windows only.

**Or download the beta:** the only packaged build on the [Releases page](https://github.com/hytztrk-ux/rust-cop/releases) is still the Windows zip of **Rust Cop 0.1.0 Open Beta** (`v0.1.0-beta.1`, marked pre-release). Unzip it and run `rust_cop.exe`. It does not have the 1.0 changes listed below; no 1.0.0 zip has been uploaded.

| Action | Input |
|---|---|
| Aim | Mouse |
| Shoot | Left mouse button |
| Reload | Right mouse button, `R`, or shoot at the edge of the screen (an empty gun only clicks; there is no automatic reload) |
| Pause | `Esc` (the game also pauses itself when its window loses focus) |
| Restart after results / game over | Left mouse button |

## What's new in 1.0

Everything here was checked with a build and a full test-bot run; the audio was judged by ear.

- **Music and new sounds.** An original, synthesized track loops while you play, and there are new sounds: a proper explosion, a distinct "you just shot a civilian" sound, and an "AREA CLEAR" sting.
- **A breather between stops.** After you clear a stop you get one second, and a yellow "AREA CLEAR" banner, before the rail moves on.
- **Restart means a fresh run.** The barrels and the car come back.
- **Alt-Tab pauses the game.** Losing focus pauses it, and the click that brings the window back no longer fires a shot.
- **Lives stop at zero.** They can no longer go negative, and a run with no lives left can no longer reach the results screen.
- **Fast body shots pay 400.** The top band of body-shot scoring is now actually reachable.
- **Settings save when they should.** They are written when you release a slider instead of every frame, and `settings.cfg` is found next to the game whatever folder you start it from.
- **Small performance clean-ups.** No per-frame UI re-layout for the crosshair, no aim test in the menus, score popups get their font when they spawn, and the ground plane no longer casts shadows.
- **"CLICK TO RESTART".** The game-over screen now says what the click does; it used to say "CLICK TO CONTINUE".

<details>
<summary><b>What came in 0.1.0-beta.1</b></summary>
<br>

- **A brand-new car.** The sedan at area 5 falls apart stage by stage: bonnet, boot, doors, bumpers, tyres and roof, until all that is left is a burnt wreck.
- **Characters with a wardrobe.** Coloured clothes, faces and accessories. Civilians turn up in a hard hat and hi-vis, or a cap and a bag, which makes "do not shoot that one" a lot easier.
- **Reloading is your job.** An empty gun just dry-fires with a sad little click. Reload with the right mouse button, `R`, or a shot at the edge of the screen.
- **A whole new look.** HUD, title, pause and settings screens in hazard stripes and rust-orange frames, with cartridges for ammo and badges for lives.

</details>

## Screenshots

<p align="center">
  <img src="assets/screens/title.png" alt="Title screen: badge logo, RUST COP in rust orange and yellow, hazard stripes" width="49%">
  <img src="assets/screens/hud.png" alt="In-game HUD: score, area counter, badge lives and six cartridges" width="49%">
</p>

<p align="center">
  <img src="assets/screens/characters_closeup.png" alt="Close-up: a civilian in a cap with a bag next to an enemy in a fedora and sunglasses" width="49%">
  <img src="assets/screens/characters_civilian.png" alt="A civilian in a hard hat and hi-vis with his hands up, between enemies near a barrel" width="49%">
</p>

<p align="center">
  <img src="assets/screens/car.png" alt="The sedan at area 5, still in one piece" width="49%">
  <img src="assets/screens/car_damaged.png" alt="The same sedan a few hits later: smoking, panels torn off, the revolver mid-reload" width="49%">
</p>

---

<details>
<summary><b>What's in 1.0</b></summary>
<br>

Rust Cop takes its reference and inspiration from Sega's *Virtua Cop 2*: the game carries you along a fixed path, stops at each area, and you shoot the armed men before they shoot you, without hitting the civilians among them. It is a fan-made homage. All code is original and nothing is taken from the Sega games; the project is not affiliated with or endorsed by Sega.

- **Five areas, one harbour level.** The camera rides a rail through a flat-shaded, low-poly harbour. Once every enemy in an area is down you get a one-second "AREA CLEAR" breather, and then it moves on.
- **Revolver, six rounds.** Reloading takes a moment, and you have to ask for it: pulling the trigger on an empty gun only clicks.
- **Hit zones.** Head, body, limbs and the gun are separate targets. A head shot is worth 500 points. A body or limb hit on an enemy who is aiming at you is worth 100 to 400, more the faster you fire; on an enemy who is not aiming yet, it is 200.
- **Justice Shot.** Shoot the gun out of an enemy's hand for 1,000 points and a clear conscience.
- **Civilians.** Hitting one costs 500 points and a life.
- **Visibility rule.** An enemy you cannot see cannot fire. Enemies behind cover have to step out before they become a threat.
- **Exploding barrels.** Three of them, with a 3 m blast. Each enemy caught is worth 1,000, and every enemy after the first adds 1,500 more, so two at once pay 3,500. A civilian in the blast counts as a civilian hit.
- **The car at area 5.** The enemies use it as cover; you use it as a target. Glass shatters on the first hit, lights go out, a shot tyre drops its corner, mirrors fall off, and the bonnet, boot and doors dent before they tear loose and bounce across the ground. Enough hits and it starts to smoke, then burn, and the next bullet blows it up, with the same scoring as a barrel. Enemy bullets break its glass too.
- **Music and sound.** A looping original soundtrack during play (quiet on the title, game-over and results screens), plus gunshots, explosions, a civilian-hit sound and an "AREA CLEAR" sting.
- **Title screen, pause and results.** Start, settings or quit from the title screen; `Esc` pauses the game, and so does switching away from its window. The results screen adds bonuses for accuracy, Justice Shots and remaining lives. Restarting gives you a fresh run, barrels and car included.
- **In-game settings.** Mouse sensitivity, master volume, crosshair size, window mode, FPS cap and screen shake.
- **Saved settings.** Changes are written to `settings.cfg` when you release a slider and loaded at the next start. The file sits in the project folder when you start the game with `cargo run`, and next to `rust_cop.exe` otherwise.

The in-game HUD is in English; the menus are in Turkish.

</details>

<details>
<summary><b>How it is built</b></summary>
<br>

```mermaid
flowchart LR
    IN[mouse or test bot] --> MN[menu<br/>title, pause, aim]
    ST[settings<br/>settings.cfg] --> MN
    MN --> W[weapon<br/>shoot, reload, hit zones]
    L[level<br/>five stops, spawns] --> WD[world + characters<br/>build the scene]
    WD --> R[rail<br/>camera between stops]
    R --> E[enemy<br/>actor AI]
    V[visibility<br/>line of sight] --> E
    W --> BC[barrel + car<br/>blasts, breakable parts]
    W --> S[state<br/>score, ammo, lives]
    BC --> S
    E --> S
    W --> FX[fx + audio]
    S --> H[hud]
```

The game is about 7,600 lines of Rust in about twenty modules under `src/`. Each module holds a few Bevy systems that work on shared components and resources, so the visibility rule, the hit zones, the car and the test bot are each a small piece of code that knows little about the rest. `config` holds the constants and the frame cap, `textures` makes the textures, and `prelude` lets the modules see each other.

The game's models are built in code: the harbour, the props, the barrels, the car and the gun in your hand are meshes assembled at startup. The characters use a CC0 mannequin and animation set by [Quaternius](https://quaternius.com).

The music and the 1.0 sound effects are made in code too. `tools/synth_music.py` and `tools/synth_sounds.py` use only the Python standard library, produce the same bytes on every run, and encode to Ogg Vorbis with an ffmpeg that has libvorbis; they look for it in `RUSTCOP_FFMPEG`, then `FFMPEG`, then your `PATH`.

Two decisions came from testing. The window uses the Mailbox present mode with a 240 FPS cap, because the default vsync mode caused visible stutter on a 60 Hz external monitor. And `Cargo.toml` builds dependencies with full optimisation even in debug builds, so Bevy runs fast while the game's own code still compiles quickly.

</details>

<details>
<summary><b>The test bot and measured numbers</b></summary>
<br>

`RUSTCOP_BOT=1` replaces the mouse with a bot that aims, shoots and reloads through the same code path as a player. It plays the whole level, writes `test_log.txt` with the result, score, accuracy and frame times, and closes the game. It runs muted and ignores your saved settings.

```powershell
$env:RUSTCOP_BOT = "1"; cargo run --release
```

Latest run, 1.0 code, debug build (dependencies fully optimised):

| | |
|---|---|
| Result | level cleared in 64.4 s, all 5 lives left |
| Score | 42,800 |
| Accuracy | 37 of 39 shots on target (94%), 2 Justice Shots |
| Frame rate | about 239 FPS average, 240 FPS cap, no frame over 33 ms |
| Hardware | NVIDIA GeForce RTX 4060 Laptop GPU, Vulkan, Windows 11 |

Environment variables, all optional:

| Variable | Effect |
|---|---|
| `RUSTCOP_BOT=1` | The test bot plays the level and writes `test_log.txt` |
| `RUSTCOP_MUTE` | Any value silences the game, music included |
| `RUSTCOP_VOLUME` | Master volume `0`–`100`; overrides the two above |
| `RUSTCOP_FPS_CAP` | Frame cap, default `240`; `0` turns it off; overrides the setting |
| `RUSTCOP_PRESENT` | Present mode: `mailbox` (default), `fifo`, `immediate`, `relaxed`, `auto` |
| `RUSTCOP_NOVSYNC=1` | No vsync and no frame cap, for measurements |
| `RUSTCOP_FFMPEG` | Not for the game: path to an ffmpeg with libvorbis for the sound scripts in `tools/` |

</details>

<details>
<summary><b>Should you make a game in Rust?</b></summary>
<br>

This project exists partly to answer that, so here is where the answer ended up.

**What worked.** Bevy's ECS keeps features apart. The visibility rule, the hit zones, the barrels, the car and the test bot each became a few independent systems instead of edits scattered through one game loop. When the original single 4,000-line file was split into modules in one pass, the compiler pointed out every broken reference, and the game then behaved exactly as before. Performance has needed only small clean-ups: about 239 FPS on a laptop GPU. `cargo build` produces a single executable with no runtime to install. And because the whole game is code, an automated bot test fit in naturally.

**What did not.** There is no editor. Every position in the level is a number in a source file, and every visual check means a rebuild; you get very good at mental arithmetic in metres. Compile times shape how you work, which is why the manifest optimises dependencies separately. Bevy's API still changes between releases, so tutorials and answers go stale quickly, and there are fewer ready-made answers in general. The art, animation and audio pipeline is thin compared with Unity, Unreal or Godot; the music in 1.0 is literally a Python script.

**Verdict.** For a code-driven game with simple art, for learning Rust, or for a small team that thinks in code: yes, and it is enjoyable. For a content-heavy game with artists and designers on the team, or a game with a hard deadline, an engine with an editor is still the pragmatic choice. That is the answer as of 1.0, the last stop for this project.

</details>

<details>
<summary><b>Limitations</b></summary>
<br>

- **One level.** The harbour with five areas; the test bot clears it in just over a minute.
- **Faces are for close-ups.** Eyes and brows only read up close; from across the harbour a face is a couple of pixels.
- **Windows only, as far as testing goes.** Bevy supports Linux and macOS, but nobody has tried this game there yet.
- **Menus in Turkish only.** The HUD is in English.
- **Mouse only.** No gamepad and no light-gun support.
- **One volume slider.** The music follows the master volume; there is no separate music setting.

</details>

<details>
<summary><b>Ideas for whoever picks this up</b></summary>
<br>

I am not continuing, but if you fork it, here is what was never done:

- Smoother character animation: strafing, and aiming up and down
- A language option for the menus, starting with English
- Combo scoring
- More enemy types and more levels
- More varied encounter shapes at each stop, and a real finale
- Testing on Linux and macOS
- A separate music-volume setting
- A graphics quality setting: the shadow maps (4096² × 4 cascades) and the post-processing (SSAO, TAA, motion blur, bloom) are the likely GPU hot spot
- Proper bounds for the mannequins, whose meshes currently have frustum culling turned off
- Automated tests beyond the bot run, and a first pass of `cargo clippy`, which has never been run on this code

</details>

---

Rust Cop is released under the [MIT](LICENSE) licence. The project is finished, so issues and pull requests may go unanswered; a fork is the surest way to take it further.

<p align="center"><sub>Made at <a href="https://www.blackflagbytes.com">BlackFlagBytes</a>, a small indie game studio under a black flag.</sub></p>
