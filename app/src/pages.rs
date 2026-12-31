//! Sidebar and the Home and Play pages.

use crate::app::Mcrustium;
use crate::art::{ACCENT, AMBER, BLUE, CYAN, GREEN, PINK};
use crate::model::{self, Page};
use rust_glass::prelude::*;

pub(crate) fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.space(6.0);
    ui.heading(title);
    ui.secondary(subtitle);
    ui.space(4.0);
}

pub(crate) fn truncate(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}

impl Mcrustium {
    pub(crate) fn sidebar(&mut self, ctx: &mut Context, rect: Rect) {
        Panel::new("sidebar", rect)
            .corner(26.0)
            .padding(12.0)
            .show(ctx, |ui| {
                // Brand row.
                ui.horizontal_centered(|ui| {
                    if let Some(logo) = self.logo {
                        ui.image(logo, vec2(36.0, 36.0), 10.0);
                    } else {
                        ui.space(36.0);
                    }
                    ui.vertical(150.0, |ui| {
                        ui.spacing = 0.0;
                        ui.strong("MCRustium");
                        ui.caption("Horizon engine");
                    });
                });
                ui.space(8.0);
                ui.separator();
                ui.space(2.0);

                // Account summary and status pinned to the bottom.
                ui.bottom(|ui| {
                    ui.spacing = 6.0;
                    ui.separator();
                    let account = self.config.account.clone();
                    match &account {
                        Some(acc) => {
                            ui.caption("ELY.BY ACCOUNT");
                            ui.strong(&acc.username);
                            ui.caption(&acc.remaining_label());
                        }
                        None => {
                            ui.caption("ACCOUNT");
                            ui.strong("Not signed in");
                            ui.caption("Offline mode. Sign in with Ely.by for online servers.");
                        }
                    }
                    let label = if account.is_some() {
                        "Manage account"
                    } else {
                        "Sign in with Ely.by"
                    };
                    if ui
                        .add(Button::new(label).icon(Icon::User).small())
                        .clicked()
                    {
                        self.go(Page::Account);
                        ui.ctx.request_relayout();
                    }
                    let resources_line = match self.resources() {
                        Some(path) => format!(
                            "Resources: {}",
                            path.file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "ready".into())
                        ),
                        None => "Resources: not prepared".into(),
                    };
                    ui.caption(&resources_line);
                    ui.caption(&format!("MCRustium v{}", model::VERSION));
                });

                // Navigation above the footer.
                let mut index = self.page as usize;
                let pressed = ScrollArea::new().id("nav").fade(0.0, 14.0).show(ui, |ui| {
                    nav_list(ui, &mut index, &model::NAV)
                });
                if pressed {
                    self.go(Page::from_index(index));
                    ui.ctx.request_relayout();
                }
            });
    }

    pub(crate) fn home_page(&mut self, ui: &mut Ui) {
        let account = self.config.account.clone();
        let resources = self.resources();
        let running = self.child.is_some();
        let title = match &account {
            Some(acc) => format!("Welcome back, {}", acc.username),
            None => "Welcome to MCRustium".into(),
        };
        page_header(
            ui,
            &title,
            "A liquid-glass home for the Horizon Minecraft client. Jump straight in, or tune everything first.",
        );

        ui.card(|ui| {
            ui.spacing = 10.0;
            if running {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.strong("Minecraft is running");
                });
                ui.secondary(
                    "Close the game window to come back here. Launching is available again once it exits.",
                );
            } else {
                ui.strong("Ready when you are");
                ui.secondary(
                    "Start a world or a server, or open Play to choose what the engine should load.",
                );
            }
            ui.space(2.0);
            ui.horizontal(|ui| {
                let mut launch = false;
                ui.add_enabled(!running, |ui| {
                    if ui
                        .add(
                            Button::new("Launch Minecraft")
                                .prominent()
                                .large()
                                .icon(Icon::Play),
                        )
                        .clicked()
                    {
                        launch = true;
                    }
                });
                if ui
                    .add(Button::new("Configure launch").icon(Icon::Sliders))
                    .clicked()
                {
                    self.go(Page::Play);
                    ui.ctx.request_relayout();
                }
                if launch {
                    self.launch(ui.ctx);
                }
            });
        });

        ui.grid(2, 12.0, |ui, col| {
            if col == 0 {
                ui.card(|ui| {
                    ui.spacing = 6.0;
                    ui.caption("ACCOUNT");
                    match &account {
                        Some(acc) => {
                            SettingsRow::new("Ely.by connected")
                                .icon(Icon::User, CYAN)
                                .show(ui, |_| {});
                            ui.strong(&acc.username);
                            ui.caption(&acc.remaining_label());
                            if acc.expired()
                                && ui
                                    .add(Button::new("Refresh session").icon(Icon::Forward).small())
                                    .clicked()
                            {
                                self.refresh_session(ui.ctx, false);
                            }
                        }
                        None => {
                            SettingsRow::new("Offline mode")
                                .icon(Icon::User, Color::gray(0.5))
                                .show(ui, |_| {});
                            ui.secondary(
                                "Sign in with Ely.by to play on online-mode servers with your own name and skin.",
                            );
                            if ui
                                .add(Button::new("Sign in with Ely.by").icon(Icon::User).small())
                                .clicked()
                            {
                                self.go(Page::Account);
                                ui.ctx.request_relayout();
                            }
                        }
                    }
                });
            } else {
                ui.card(|ui| {
                    ui.spacing = 6.0;
                    ui.caption("ENGINE & RESOURCES");
                    match &resources {
                        Some(path) => {
                            SettingsRow::new("Resources ready")
                                .icon(Icon::Check, GREEN)
                                .show(ui, |_| {});
                            ui.secondary(&path.to_string_lossy());
                        }
                        None => {
                            SettingsRow::new("Not prepared yet")
                                .icon(Icon::Warning, AMBER)
                                .show(ui, |_| {});
                            ui.secondary(
                                "Horizon needs assets prepared from your own Minecraft installation. MCRustium never ships game files.",
                            );
                            if ui
                                .add(Button::new("Prepare in Settings").icon(Icon::Download).small())
                                .clicked()
                            {
                                self.go(Page::Settings);
                                ui.ctx.request_relayout();
                            }
                        }
                    }
                });
            }
        });

        ui.space(2.0);
        ui.subheading("What makes it different");
        for pair in crate::art::FEATURES.chunks(2) {
            ui.grid(2, 12.0, |ui, col| {
                if let Some(feature) = pair.get(col) {
                    ui.card(|ui| {
                        ui.spacing = 6.0;
                        SettingsRow::new(feature.title)
                            .icon(feature.icon, feature.color)
                            .show(ui, |_| {});
                        ui.secondary(feature.text);
                    });
                }
            });
        }
    }

    pub(crate) fn play_page(&mut self, ui: &mut Ui) {
        page_header(
            ui,
            "Play",
            "Choose what to load and how the engine should render it. Horizon opens in its own window.",
        );
        let running = self.child.is_some();
        let account = self.config.account.clone();
        let resources = self.resources();

        // Game mode.
        ui.card(|ui| {
            ui.spacing = 10.0;
            ui.strong("Game mode");
            let mode_changed = ui.segmented(&mut self.mode, &["Singleplayer", "Multiplayer"]).changed();
            if self.mode == 0 {
                SettingsRow::new("World folder")
                    .icon(Icon::Layers, CYAN)
                    .show(ui, |ui| {
                        let r = ui.add(
                            TextEdit::new(&mut self.config.settings.world_name)
                                .hint("New World")
                                .width(230.0),
                        );
                        if r.changed() {
                            self.dirty = true;
                        }
                    });
                SettingsRow::new("World seed")
                    .icon(Icon::Star, AMBER)
                    .show(ui, |ui| {
                        let r = ui.add(
                            TextEdit::new(&mut self.config.settings.seed)
                                .hint("Random (leave empty)")
                                .width(230.0),
                        );
                        if r.changed() {
                            self.dirty = true;
                        }
                    });
                ui.caption("The world lives in saves/<name> inside your game folder. An existing world is loaded as is; a new one is generated with the seed.");
            } else {
                SettingsRow::new("Server address")
                    .icon(Icon::Wifi, GREEN)
                    .show(ui, |ui| {
                        let r = ui.add(
                            TextEdit::new(&mut self.config.settings.server_addr)
                                .hint("play.example.com")
                                .width(230.0),
                        );
                        if r.changed() {
                            self.dirty = true;
                        }
                    });
                ui.caption("Online-mode servers authenticate through your Ely.by session when you are signed in. Offline servers accept the name the engine picks.");
            }
            let _ = mode_changed;
        });

        // Graphics and window.
        ui.card(|ui| {
            ui.spacing = 12.0;
            ui.strong("Graphics & window");
            SettingsRow::new("Render distance")
                .icon(Icon::Eye, ACCENT)
                .show(ui, |ui| {
                    let r = ui.add(
                        Slider::new(&mut self.config.settings.render_distance, 2.0..=32.0)
                            .step(1.0)
                            .width(190.0)
                            .ticks(4)
                            .tint(ACCENT),
                    );
                    if r.changed() {
                        self.dirty = true;
                    }
                    ui.label(&format!("{:.0} chunks", self.config.settings.render_distance));
                });
            SettingsRow::new("Window size")
                .icon(Icon::Window, BLUE)
                .show(ui, |ui| {
                    let r = ui.segmented(
                        &mut self.config.settings.window_preset,
                        &["1280x720", "1600x900", "1920x1080", "Custom"],
                    );
                    if r.changed() {
                        self.dirty = true;
                        match self.config.settings.window_preset {
                            0 => {
                                self.config.settings.width = 1280.0;
                                self.config.settings.height = 720.0;
                            }
                            1 => {
                                self.config.settings.width = 1600.0;
                                self.config.settings.height = 900.0;
                            }
                            2 => {
                                self.config.settings.width = 1920.0;
                                self.config.settings.height = 1080.0;
                            }
                            _ => {}
                        }
                    }
                });
            if self.config.settings.window_preset == 3 {
                SettingsRow::new("Custom size")
                    .icon(Icon::Grid, Color::gray(0.5))
                    .show(ui, |ui| {
                        let w = ui.add(
                            DragValue::new(&mut self.config.settings.width)
                                .range(640.0..=3840.0)
                                .speed(8.0)
                                .decimals(0)
                                .suffix(" px"),
                        );
                        if w.changed() {
                            self.dirty = true;
                        }
                        ui.caption("x");
                        let h = ui.add(
                            DragValue::new(&mut self.config.settings.height)
                                .range(360.0..=2160.0)
                                .speed(8.0)
                                .decimals(0)
                                .suffix(" px"),
                        );
                        if h.changed() {
                            self.dirty = true;
                        }
                    });
            }
            SettingsRow::new("Fullscreen")
                .icon(Icon::Window, PINK)
                .show(ui, |ui| {
                    if ui
                        .add(Toggle::new(&mut self.config.settings.fullscreen))
                        .changed()
                    {
                        self.dirty = true;
                    }
                    ui.caption("Uses your desktop resolution");
                });
        });

        // Launch.
        ui.card(|ui| {
            ui.spacing = 10.0;
            ui.strong("Launch");
            let s = &self.config.settings;
            let mode_line = if self.mode == 0 {
                let world = match s.world_name.trim() {
                    "" => "New World",
                    name => name,
                };
                let seed = match s.seed.trim() {
                    "" => String::new(),
                    seed => format!(" · seed {seed}"),
                };
                format!(
                    "Singleplayer · \"{world}\"{seed} · {:.0} chunks · {}x{}",
                    s.render_distance,
                    s.width.round() as u32,
                    s.height.round() as u32
                )
            } else {
                let server = match s.server_addr.trim() {
                    "" => "(no server set)".to_owned(),
                    address => format!("\"{address}\""),
                };
                format!("Multiplayer · {server} · {:.0} chunks", s.render_distance)
            };
            ui.secondary(&mode_line);
            match &account {
                Some(acc) => {
                    ui.caption(&format!(
                        "Account: {} · {} · Ely.by session",
                        acc.username,
                        acc.remaining_label()
                    ));
                }
                None => {
                    ui.caption(
                        "Account: offline mode. Sign in with Ely.by on the Account page for online servers and your skin.",
                    );
                }
            }
            match &resources {
                Some(path) => {
                    ui.caption(&format!("Resources: {}", path.display()));
                }
                None => {
                    ui.caption(
                        "Resources: not prepared yet — open Settings to prepare them.",
                    );
                }
            }
            if running {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Minecraft is running in its own window.");
                });
            } else {
                let refreshing = self.refresh.is_some();
                if refreshing {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Refreshing your Ely.by session…");
                    });
                }
                let mut launch = false;
                ui.add_enabled(!refreshing, |ui| {
                    if ui
                        .add(
                            Button::new("Launch game")
                                .prominent()
                                .large()
                                .icon(Icon::Play),
                        )
                        .clicked()
                    {
                        launch = true;
                    }
                });
                if launch {
                    self.launch(ui.ctx);
                }
            }
            if let Some(error) = &self.launch_error {
                ui.styled_text(error, TextStyle::new(13.0), PINK);
            }
        });
    }
}
