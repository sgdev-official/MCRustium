<p align="center">
  <img src="icon.png" alt="MCRustium icon" width="160">
</p>

<h1 align="center">MCRustium</h1>

<p align="center">A liquid-glass launcher and dashboard for the <a href="https://github.com/horizon-rust/horizon">Horizon</a> Minecraft client, written in Rust.</p>

MCRustium pairs Horizon's native Rust Minecraft engine with a GPU-rendered **Liquid Glass** interface built on [`rust-glass`](https://github.com/MasterKPG/rust-glass). It signs in with **Ely.by** (OAuth 2.0 Authorization Code + PKCE), prepares Horizon's resources from your own copy of Minecraft, and launches the game in its own window.

No Microsoft account is required, no client secret ships in the app, no Java is needed to *play*, and no Mojang files are included in this repository.

## Features

- **Liquid Glass UI** — a dark aurora wallpaper bent through rust-glass panels, cards and controls: sidebar navigation, Home, Play, Account, Settings and About.
- **Ely.by sign-in** — public client `mcrustium`, PKCE S256, a loopback callback listener, refresh-token support, and an optional profile link. The engine talks to `authserver.ely.by` for joins, verification, profiles and textures.
- **Launch control** — singleplayer worlds with an optional seed, multiplayer servers, render distance (2–32 chunks), window size presets or custom size, and fullscreen.
- **Resource preparation** — `horizon-prepare` imports the pinned version from your own Minecraft: Java Edition (official launcher or Prism Launcher) and builds what Horizon needs; MCRustium streams its progress.
- **Offline mode** — you can launch without signing in; sign in when you want online-mode servers, your own skin and your Ely.by name.
- **Everything is built on GitHub Actions** — the UI, the engine binaries and the release zip.

## Download

Builds are produced by [`.github/workflows/build.yml`](.github/workflows/build.yml) on every push to `main`, on pull requests, and on `v*` tags (which also publish a GitHub Release).

**From a release (recommended):** open the [latest release](https://github.com/sgdev-official/MCRustium/releases/latest) and download `MCRustium-Setup-<version>-windows-x64.exe` — an Inno Setup installer that puts MCRustium in `%LOCALAPPDATA%\Programs\MCRustium` (no administrator prompt, because the engine writes prepared resources next to itself), adds Start-menu and desktop shortcuts, and registers an uninstaller. A portable `MCRustium-windows-x64.zip` is attached to every release as well.

**From a workflow run:** open the **Actions** tab, pick the latest successful `build` run, and download the **`MCRustium-installer`** (setup `.exe`) or **`MCRustium-windows-x64`** (portable zip, extract it and run `MCRustium.exe`).

Both packages contain the same files:

| File | Purpose |
| --- | --- |
| `MCRustium.exe` | The liquid-glass launcher (rust-glass 0.5.1) |
| `horizon-client.exe` | Horizon's Minecraft client (Ely.by session support included) |
| `horizon-prepare.exe` | Horizon's resource preparer |
| `research-lock.json`, `mods/`, `crates/` | Version pins and sources the preparer uses to compile Horizon's exporter classes |
| `LICENSE`, `Horizon-LICENSE`, `THIRD_PARTY_NOTICES.md` | MCRustium's MIT license and Horizon's license and notices |

## First run

1. **Resources.** If Horizon's launcher already prepared resources on this PC, MCRustium finds them automatically. Otherwise open **Settings → Prepare resources**:
   - leave *Minecraft folder* empty to auto-detect the official launcher, or point it at your `.minecraft` folder;
   - optionally give a Prism/MultiMC folder, the pinned server jar and a Java home;
   - press **Prepare resources**. Files land in `.local/horizon-client/<version>` beside the engine and are selected automatically when preparation finishes.
   > Preparation needs a **JDK** (not just a JRE) of the Java version pinned in `research-lock.json`, because `horizon-prepare` compiles Horizon's exporter classes from `mods/` on the first run and caches them in `.local/exporters/<key>`. Point *Java home* at the JDK if it is not found automatically. Playing the game afterwards needs no Java and no JDK.
2. **Account (optional).** Open **Account → Sign in with Ely.by**. Your browser opens Ely.by and returns to `http://127.0.0.1:39271/oauth/ely` by default.
   > The redirect URI must exactly match one registered for the public Ely.by application `mcrustium` at <https://account.ely.by/dev/applications>. If your registration uses a different port or path, change **Settings → Ely.by OAuth → Redirect URI** to match it.
3. **Play.** Choose Singleplayer or Multiplayer, adjust graphics if you like, and press **Launch game**.

Settings, the stored account and logs live in `%APPDATA%\MCRustium\` (`config.json`, `logs\horizon-client.log`, `logs\prepare.log`).

## How it works

```text
MCRustium.exe (app/, rust-glass + wgpu + winit 0.30)
  │  Ely.by OAuth 2.0 + PKCE, accounts, settings, resource detection
  │  writes a fresh session file right before spawning:
  │    { "name", "uuid", "access_token", "user_type": "elyby" }
  ▼
horizon-client.exe (engine/, Horizon workspace)
     horizon-client-render/src/auth.rs  → Ely.by branch:
       join      POST https://authserver.ely.by/session/join
       hasJoined https://authserver.ely.by/session/hasJoined
       profile   https://authserver.ely.by/session/profile/{profileId}
       by name   https://authserver.ely.by/api/users/profiles/minecraft/{name}
     skins.rs → accepts Ely.by texture hosts for Ely sessions
     reads and deletes the session file at startup
```

- `engine/` is an unmodified Horizon workspace layout (MIT) with small, focused patches to accept `user_type: "elyby"` and speak Ely.by's session protocol: `crates/horizon-client-render/src/auth.rs` and `skins.rs` (provider-aware discovery, textures and texture hosts) and the four skin-unpack call sites in `crates/horizon-client/src/game/remote.rs` and `block_entity_anims.rs`. It builds with the upstream release command and `--locked`.
- `app/` is a separate Cargo project so the launcher's dependencies never collide with the engine's patched wgpu. It spawns the bundled engine and never links against it.
- Microsoft-only services (account status, chat key certificates) are skipped for Ely.by sessions. Ely.by's session services do not provide them.

## Project layout

```text
app/                  MCRustium UI crate (rust-glass 0.5.1)
  src/main.rs         window options, icon, run()
  src/app.rs          state, background workers, actions, frame loop
  src/pages.rs        sidebar, Home, Play
  src/pages_more.rs   Account, Settings, About
  src/model.rs        config, account, resource discovery
  src/oauth.rs        Ely.by OAuth 2.0 + PKCE on a loopback redirect
  src/launch.rs       session file, engine launch, horizon-prepare runner
  src/art.rs          procedural aurora wallpaper, icon decoding, colours
engine/               Horizon workspace (MIT) with Ely.by session support
installer/            Inno Setup script for MCRustium-Setup-<version>-windows-x64.exe
.github/workflows/    CI: engine + app on windows-latest, packaging, installer, releases
icon.png / icon.ico   MCRustium icon
```

## Building

Nothing is compiled locally by the maintainers; GitHub Actions does everything:

- **Engine job**: `cargo build --release --locked -p horizon-client -p horizon-client-lib --bin horizon-client -p horizon-prepare --bin horizon-prepare` in `engine/` with `RUSTFLAGS="-C target-feature=+crt-static"`.
- **UI job**: `cargo build --release` in `app/` (no lockfile is committed for the app yet; CI resolves it).
- **Package job**: assembles `MCRustium-windows-x64.zip`, compiles `installer/MCRustium.iss` with Inno Setup into `MCRustium-Setup-<version>-windows-x64.exe` (installing/upgrading Inno Setup with Chocolatey if the runner's copy is missing or older than 6.3), and on `v*` tags publishes both files to a GitHub Release (or uploads them to the existing release when re-run on a tag).

To reproduce locally on Windows you need Rust stable (Horizon pins `rust-version = 1.95`) and the MSVC toolchain; run the same commands from `engine/` and `app/`.

## Credits & legal

- Engine: [Horizon](https://github.com/horizon-rust/horizon), MIT licensed. See `engine/LICENSE` and `engine/THIRD_PARTY_NOTICES.md` for the full notices of Horizon and its dependencies.
- UI: [`rust-glass`](https://github.com/MasterKPG/rust-glass) 0.5.1, MIT licensed.
- Accounts: [Ely.by](https://ely.by) OAuth 2.0 / OpenID Connect, public client `mcrustium`.
- MCRustium is an independent project and is **not affiliated with Mojang Studios, Microsoft or Ely.by**. Minecraft is a trademark of Mojang Synergies AB. Prepared resources are built locally from a copy of Minecraft that you own.
