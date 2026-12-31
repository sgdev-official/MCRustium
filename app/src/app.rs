//! Application state, background work and the top-level frame.

use crate::art::{self, ACCENT, WALLPAPER_H, WALLPAPER_W};
use crate::launch::{self, LaunchRequest, PrepareEvent, PrepareRequest};
use crate::model::{self, Account, Config, Page};
use crate::oauth;
use rust_glass::prelude::*;
use rust_glass::widgets::scroll::set_scroll_offset;
use std::path::PathBuf;
use std::process::Child;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

pub struct Mcrustium {
    pub(crate) config: Config,
    pub(crate) page: Page,
    /// 0 = singleplayer world, 1 = multiplayer server.
    pub(crate) mode: usize,
    pub(crate) wallpaper: Option<ImageId>,
    pub(crate) logo: Option<ImageId>,
    pub(crate) dirty: bool,
    pub(crate) scroll_reset: bool,
    pub(crate) oauth: Option<Receiver<Result<Account, String>>>,
    pub(crate) refresh: Option<Receiver<Result<Account, String>>>,
    pub(crate) launch_after_refresh: bool,
    pub(crate) prepare: Option<Receiver<PrepareEvent>>,
    pub(crate) prepare_fraction: Option<f32>,
    pub(crate) prepare_message: String,
    pub(crate) child: Option<Child>,
    pub(crate) engine_started: Option<Instant>,
    pub(crate) launch_error: Option<String>,
    pub(crate) detected_key: Option<String>,
    pub(crate) detected: Option<PathBuf>,
}

impl Mcrustium {
    pub fn new() -> Self {
        let config = Config::load();
        let page = match std::env::var("MCRUSTIUM_PAGE").ok().as_deref() {
            Some("play") => Page::Play,
            Some("account") => Page::Account,
            Some("settings") => Page::Settings,
            Some("about") => Page::About,
            _ => Page::Home,
        };
        Self {
            config,
            page,
            mode: 0,
            wallpaper: None,
            logo: None,
            dirty: false,
            scroll_reset: false,
            oauth: None,
            refresh: None,
            launch_after_refresh: false,
            prepare: None,
            prepare_fraction: None,
            prepare_message: String::new(),
            child: None,
            engine_started: None,
            launch_error: None,
            detected_key: None,
            detected: None,
        }
    }

    /// Changes the visible page and brings its scroll view back to the top.
    pub(crate) fn go(&mut self, page: Page) {
        if self.page != page {
            self.page = page;
            self.scroll_reset = true;
        }
    }

    /// The prepared resources folder, cached per configured value.
    pub(crate) fn resources(&mut self) -> Option<PathBuf> {
        let key = self.config.settings.resources_dir.clone();
        if self.detected_key.as_deref() != Some(key.as_str()) {
            self.detected = model::detect_resources(&key);
            self.detected_key = Some(key);
        }
        self.detected.clone()
    }

    pub(crate) fn invalidate_resources(&mut self) {
        self.detected_key = None;
    }

    fn load_images(&mut self, ctx: &mut Context) {
        let pixels = art::wallpaper_rgba(WALLPAPER_W, WALLPAPER_H);
        self.wallpaper = Some(ctx.add_image(WALLPAPER_W, WALLPAPER_H, pixels));
        if let Some((w, h, rgba)) = art::decode_png(include_bytes!("../assets/icon-256.png")) {
            self.logo = Some(ctx.add_image(w, h, rgba));
        }
    }

    fn apply_theme(&mut self, ctx: &mut Context) {
        let s = &self.config.settings;
        ctx.theme.dark = true;
        ctx.theme.accent = ACCENT;
        ctx.theme.glass_tint = s.glass_tint;
        ctx.theme.reduce_transparency = s.reduce_transparency;
        ctx.theme.reduce_motion = s.reduce_motion;
        ctx.theme.increase_contrast = s.increase_contrast;
    }

    fn draw_backdrop(&self, ctx: &mut Context) {
        let screen = ctx.screen.expand(64.0);
        if let Some(image) = self.wallpaper {
            let whole = rect(0.0, 0.0, 1.0, 1.0);
            ctx.background().image(screen, 0.0, image, whole, Color::WHITE);
        } else {
            ctx.background()
                .gradient(screen, 0.0, Color::hex(0x0A0820), Color::hex(0x1B0F3A), vec2(0.4, 0.8));
        }
        // A gentle dark veil keeps text comfortable on top of the bright blobs.
        ctx.background().gradient(
            screen,
            0.0,
            Color::black(0.04),
            Color::black(0.30),
            vec2(0.2, 1.0),
        );
    }

    fn page_view(&mut self, ctx: &mut Context, area: Rect) {
        region(ctx, "page", area, |ui| {
            if self.scroll_reset {
                set_scroll_offset(ui, "page-scroll", Vec2::ZERO);
                self.scroll_reset = false;
            }
            ScrollArea::new()
                .id("page-scroll")
                .content_width(840.0)
                .bar_inset(18.0)
                .fade(18.0, 34.0)
                .show(ui, |ui| {
                    ui.spacing = 12.0;
                    let page = self.page;
                    match page {
                        Page::Home => self.home_page(ui),
                        Page::Play => self.play_page(ui),
                        Page::Account => self.account_page(ui),
                        Page::Settings => self.settings_page(ui),
                        Page::About => self.about_page(ui),
                    }
                    ui.space(24.0);
                });
        });
    }

    // ----- actions ---------------------------------------------------------

    pub(crate) fn start_sign_in(&mut self, ctx: &mut Context) {
        if self.oauth.is_some() {
            return;
        }
        match oauth::spawn_flow(&self.config.settings.redirect_uri) {
            Ok(rx) => {
                self.oauth = Some(rx);
                ctx.toast(None, "Opening Ely.by in your browser…");
            }
            Err(error) => ctx.toast(Some(Icon::Warning), error),
        }
    }

    pub(crate) fn sign_out(&mut self, ctx: &mut Context) {
        self.config.account = None;
        self.dirty = true;
        ctx.toast(Some(Icon::Check), "Signed out of Ely.by");
    }

    pub(crate) fn refresh_session(&mut self, ctx: &mut Context, launch_after: bool) {
        if self.refresh.is_some() {
            if launch_after {
                self.launch_after_refresh = true;
            }
            return;
        }
        let Some(account) = self.config.account.clone() else {
            ctx.toast(Some(Icon::Warning), "Sign in with Ely.by first.");
            return;
        };
        if account
            .refresh_token
            .as_deref()
            .map_or(true, |t| t.is_empty())
        {
            ctx.toast(
                Some(Icon::Warning),
                "This session cannot be refreshed; please sign in again.",
            );
            if launch_after {
                self.go(Page::Account);
                ctx.request_relayout();
            }
            return;
        }
        let wake = ctx.waker();
        let (tx, rx) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("Ely refresh".into())
            .spawn(move || {
                let result = oauth::refresh(&account);
                let _ = tx.send(result);
                if let Some(w) = wake {
                    w.wake();
                }
            });
        match spawned {
            Ok(_) => {
                self.refresh = Some(rx);
                self.launch_after_refresh = launch_after;
            }
            Err(error) => ctx.toast(
                Some(Icon::Warning),
                format!("Could not start the session refresh: {error}"),
            ),
        }
    }

    pub(crate) fn launch(&mut self, ctx: &mut Context) {
        if self.child.is_some() {
            ctx.toast(None, "The game is already running.");
            return;
        }
        let Some(resources) = self.resources() else {
            ctx.toast(
                Some(Icon::Warning),
                "Resources are not ready yet. Prepare them from your Minecraft installation in Settings.",
            );
            self.go(Page::Settings);
            ctx.request_relayout();
            return;
        };
        let Some(engine) = model::engine_exe("horizon-client") else {
            self.launch_error =
                Some("horizon-client.exe was not found beside MCRustium.exe.".into());
            ctx.toast(Some(Icon::Warning), "horizon-client.exe is missing.");
            return;
        };
        if let Some(account) = self.config.account.clone() {
            if account.expired() {
                if account
                    .refresh_token
                    .as_deref()
                    .is_some_and(|t| !t.is_empty())
                {
                    ctx.toast(None, "Refreshing your Ely.by session…");
                    self.refresh_session(ctx, true);
                } else {
                    ctx.toast(
                        Some(Icon::Warning),
                        "Your Ely.by session expired. Sign in again to continue.",
                    );
                    self.go(Page::Account);
                    ctx.request_relayout();
                }
                return;
            }
        }
        self.launch_error = None;
        let result = launch::launch_game(&LaunchRequest {
            engine: &engine,
            resources: &resources,
            settings: &self.config.settings,
            account: self.config.account.as_ref(),
            mode: self.mode,
        });
        match result {
            Ok(child) => {
                self.child = Some(child);
                self.engine_started = Some(Instant::now());
                let message = if self.config.account.is_some() {
                    "Launching Minecraft with your Ely.by account"
                } else {
                    "Launching Minecraft in offline mode"
                };
                ctx.toast(None, message);
            }
            Err(error) => {
                ctx.toast(Some(Icon::Warning), "Could not launch the game.");
                self.launch_error = Some(error);
            }
        }
    }

    pub(crate) fn start_prepare(&mut self, ctx: &mut Context) {
        if self.prepare.is_some() {
            return;
        }
        let Some(prepare) = model::engine_exe("horizon-prepare") else {
            self.prepare_message =
                "horizon-prepare.exe was not found beside MCRustium.exe.".into();
            ctx.toast(Some(Icon::Warning), "horizon-prepare.exe is missing.");
            return;
        };
        let Some(root) = model::prepare_root() else {
            self.prepare_message =
                "research-lock.json was not found beside MCRustium.exe, so the preparer cannot run."
                    .into();
            ctx.toast(Some(Icon::Warning), "research-lock.json is missing.");
            return;
        };
        match launch::spawn_prepare(
            PrepareRequest {
                prepare: &prepare,
                root: &root,
                settings: &self.config.settings,
            },
            ctx.waker(),
        ) {
            Ok(rx) => {
                self.prepare = Some(rx);
                self.prepare_fraction = Some(0.0);
                self.prepare_message = "Starting horizon-prepare…".into();
                ctx.toast(None, "Preparing resources from your Minecraft installation");
            }
            Err(error) => {
                self.prepare_message = error.clone();
                ctx.toast(Some(Icon::Warning), error);
            }
        }
    }

    pub(crate) fn auto_detect_resources(&mut self, ctx: &mut Context) {
        match model::detect_resources("") {
            Some(path) => {
                self.config.settings.resources_dir = path.to_string_lossy().into_owned();
                self.invalidate_resources();
                self.dirty = true;
                ctx.toast(Some(Icon::Check), "Resources found and selected");
            }
            None => ctx.toast(
                Some(Icon::Warning),
                "No prepared resources found. Run Prepare resources below.",
            ),
        }
    }

    fn finish_prepare(&mut self, ctx: &mut Context, result: Result<PathBuf, String>) {
        self.prepare = None;
        self.prepare_fraction = None;
        match result {
            Ok(path) => {
                self.config.settings.resources_dir = path.to_string_lossy().into_owned();
                self.invalidate_resources();
                self.dirty = true;
                self.prepare_message = format!("Ready: {}", path.display());
                ctx.toast(Some(Icon::Check), "Resources are ready");
            }
            Err(error) => {
                self.prepare_message = error;
                ctx.toast(
                    Some(Icon::Warning),
                    "Preparation failed. Details are shown in Settings.",
                );
            }
        }
    }

    // ----- background work -------------------------------------------------

    fn poll_background(&mut self, ctx: &mut Context) {
        if let Some(rx) = self.oauth.take() {
            match rx.try_recv() {
                Ok(result) => match result {
                    Ok(account) => {
                        self.config.account = Some(account);
                        self.dirty = true;
                        ctx.toast(Some(Icon::Check), "Signed in to Ely.by");
                    }
                    Err(error) => ctx.toast(Some(Icon::Warning), error),
                },
                Err(TryRecvError::Empty) => {
                    self.oauth = Some(rx);
                    ctx.request_repaint_after(Duration::from_millis(120));
                }
                Err(TryRecvError::Disconnected) => {
                    ctx.toast(Some(Icon::Warning), "Sign-in stopped unexpectedly.");
                }
            }
        }

        if let Some(rx) = self.refresh.take() {
            match rx.try_recv() {
                Ok(result) => {
                    let launch_after = std::mem::take(&mut self.launch_after_refresh);
                    match result {
                        Ok(account) => {
                            self.config.account = Some(account);
                            self.dirty = true;
                            ctx.toast(Some(Icon::Check), "Ely.by session refreshed");
                            if launch_after {
                                self.launch(ctx);
                            }
                        }
                        Err(error) => {
                            ctx.toast(
                                Some(Icon::Warning),
                                format!("Session refresh failed: {error}"),
                            );
                            if launch_after {
                                self.go(Page::Account);
                                ctx.request_relayout();
                            }
                        }
                    }
                }
                Err(TryRecvError::Empty) => {
                    self.refresh = Some(rx);
                    ctx.request_repaint_after(Duration::from_millis(120));
                }
                Err(TryRecvError::Disconnected) => {
                    self.launch_after_refresh = false;
                    ctx.toast(Some(Icon::Warning), "Session refresh stopped unexpectedly.");
                }
            }
        }

        if let Some(rx) = self.prepare.take() {
            let mut done: Option<Result<PathBuf, String>> = None;
            let mut disconnected = false;
            loop {
                match rx.try_recv() {
                    Ok(PrepareEvent::Message(message)) => self.prepare_message = message,
                    Ok(PrepareEvent::Fraction(fraction)) => {
                        self.prepare_fraction = Some(fraction.clamp(0.0, 1.0));
                    }
                    Ok(PrepareEvent::Done(result)) => {
                        done = Some(result);
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
            if let Some(result) = done {
                self.finish_prepare(ctx, result);
            } else if disconnected {
                self.prepare_fraction = None;
                self.prepare_message = "The preparer stopped unexpectedly.".into();
                ctx.toast(Some(Icon::Warning), "The preparer stopped unexpectedly.");
            } else {
                self.prepare = Some(rx);
                ctx.request_repaint_after(Duration::from_millis(120));
            }
        }

        if self.child.is_some() {
            let status = match &mut self.child {
                Some(child) => Some(child.try_wait()),
                None => None,
            };
            match status {
                Some(Ok(Some(status))) => {
                    self.child = None;
                    let seconds = self
                        .engine_started
                        .take()
                        .map_or(0, |started| started.elapsed().as_secs());
                    let message = match status.code() {
                        Some(0) => format!("Minecraft closed after {seconds}s"),
                        Some(code) => format!(
                            "Minecraft exited with code {code} — see logs/horizon-client.log"
                        ),
                        None => "Minecraft closed".into(),
                    };
                    let icon = if status.success() {
                        Some(Icon::Check)
                    } else {
                        Some(Icon::Warning)
                    };
                    ctx.toast(icon, message);
                }
                Some(Ok(None)) => {
                    ctx.request_repaint_after(Duration::from_millis(250));
                }
                Some(Err(error)) => {
                    self.child = None;
                    self.engine_started = None;
                    ctx.toast(
                        Some(Icon::Warning),
                        format!("Could not check the game process: {error}"),
                    );
                }
                None => {}
            }
        }

        if self.dirty {
            self.dirty = false;
            if let Err(error) = self.config.save() {
                ctx.toast(
                    Some(Icon::Warning),
                    format!("Could not save settings: {error}"),
                );
            }
        }
    }
}

impl App for Mcrustium {
    fn setup(&mut self, ctx: &mut Context) {
        self.apply_theme(ctx);
        self.load_images(ctx);
        self.dirty = false;
    }

    fn images_lost(&mut self, ctx: &mut Context) {
        self.load_images(ctx);
    }

    fn update(&mut self, ctx: &mut Context, _info: &FrameInfo) {
        self.poll_background(ctx);
        self.apply_theme(ctx);
        self.draw_backdrop(ctx);

        let screen = ctx.screen;
        let side = rect(14.0, 14.0, 244.0, screen.height() - 28.0);
        let area = Rect {
            min: vec2(side.max.x + 8.0, 0.0),
            max: screen.max,
        };
        self.page_view(ctx, area);
        self.sidebar(ctx, side);
    }
}
