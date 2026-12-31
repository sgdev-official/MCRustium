//! Account, Settings and About pages.

use crate::app::Mcrustium;
use crate::art::{ACCENT, AMBER, CYAN, GREEN, PINK};
use crate::model;
use crate::oauth;
use crate::pages::{page_header, truncate};
use rust_glass::prelude::*;
use std::path::PathBuf;

impl Mcrustium {
    pub(crate) fn account_page(&mut self, ui: &mut Ui) {
        page_header(
            ui,
            "Account",
            "MCRustium signs in with Ely.by using OAuth 2.0 Authorization Code + PKCE. No Microsoft account and no client secret are involved.",
        );
        let account = self.config.account.clone();
        let busy = self.oauth.is_some();

        match account {
            Some(acc) => {
                ui.card(|ui| {
                    ui.spacing = 8.0;
                    SettingsRow::new("Ely.by account")
                        .icon(Icon::User, CYAN)
                        .show(ui, |_| {});
                    ui.heading(&acc.username);
                    ui.caption(&format!("UUID: {}", acc.uuid));
                    ui.secondary(&acc.remaining_label());
                    if acc.refresh_token.is_some() {
                        ui.secondary(
                            "A refresh token is stored, so an expired session can be renewed without signing in again.",
                        );
                    } else {
                        ui.secondary(
                            "No refresh token was returned; this session lasts until it expires.",
                        );
                    }
                    ui.space(4.0);
                    let refreshing = self.refresh.is_some();
                    let mut refresh = false;
                    let mut sign_out = false;
                    ui.horizontal(|ui| {
                        ui.add_enabled(!refreshing, |ui| {
                            if ui.add(Button::new("Refresh session").icon(Icon::Forward)).clicked() {
                                refresh = true;
                            }
                        });
                        if let Some(link) = acc.profile_link.clone() {
                            ui.hyperlink("Open Ely.by profile", &link);
                        }
                        if ui
                            .add(Button::new("Sign out").icon(Icon::Trash).tinted(Color::RED))
                            .clicked()
                        {
                            sign_out = true;
                        }
                    });
                    if refreshing {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.caption("Refreshing session…");
                        });
                    }
                    if refresh {
                        self.refresh_session(ui.ctx, false);
                    }
                    if sign_out {
                        self.sign_out(ui.ctx);
                    }
                });
            }
            None => {
                ui.card(|ui| {
                    ui.spacing = 8.0;
                    SettingsRow::new("Sign in with Ely.by")
                        .icon(Icon::User, CYAN)
                        .show(ui, |_| {});
                    ui.secondary("Your browser opens Ely.by's own sign-in page. Once you approve access, Ely.by redirects to a local loopback address with an authorization code. MCRustium verifies the state parameter and exchanges the code together with its PKCE verifier — no client secret is involved.");
                    if busy {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Waiting for your browser to finish sign-in…");
                        });
                        ui.caption("Complete the sign-in in the tab that opened. This window updates on its own.");
                    } else {
                        let mut start = false;
                        if ui
                            .add(
                                Button::new("Sign in with Ely.by")
                                    .prominent()
                                    .large()
                                    .icon(Icon::User),
                            )
                            .clicked()
                        {
                            start = true;
                        }
                        if start {
                            self.start_sign_in(ui.ctx);
                        }
                        ui.caption("Requested scopes: openid, profile, email, account_info, minecraft_server_session, offline_access.");
                    }
                });
            }
        }

        ui.card(|ui| {
            ui.spacing = 6.0;
            ui.strong("How the session is used");
            ui.secondary("Tokens are stored in config.json inside your MCRustium data folder. When you launch, MCRustium writes a short-lived session file that horizon-client reads once and immediately deletes. The engine then authenticates to online-mode servers through Ely.by's session services at authserver.ely.by.");
            ui.secondary("Ely.by's minecraft_server_session scope lets the access token act as a Minecraft session. Your password never touches MCRustium.");
        });

        ui.card(|ui| {
            ui.spacing = 6.0;
            ui.strong("Authorization callback");
            ui.caption(&format!(
                "Client ID: {} · Redirect URI: {}",
                oauth::CLIENT_ID, self.config.settings.redirect_uri
            ));
            ui.secondary("The redirect URI must exactly match one registered for the Ely.by application. Change it in Settings if your registration uses a different port or path.");
            if ui
                .add(Button::new("Open config folder").icon(Icon::Folder).small())
                .clicked()
            {
                model::open_folder(&model::data_dir());
            }
        });
    }

    pub(crate) fn settings_page(&mut self, ui: &mut Ui) {
        page_header(
            ui,
            "Settings",
            "Engine paths, resource preparation and glass appearance. Every change is saved automatically.",
        );

        // Engine and folders.
        ui.card(|ui| {
            ui.spacing = 8.0;
            ui.strong("Engine & folders");
            ui.caption("Prepared resources");
            let r = ui.add(
                TextEdit::new(&mut self.config.settings.resources_dir)
                    .hint("Auto-detect (leave empty)"),
            );
            if r.changed() {
                self.dirty = true;
                self.invalidate_resources();
            }
            let detected = self.resources();
            match &detected {
                Some(path) => {
                    ui.styled_text(
                        &format!("Ready · {}", path.display()),
                        TextStyle::new(13.0),
                        GREEN,
                    );
                }
                None => {
                    ui.styled_text(
                        "Not found — run Prepare resources below, or point to a folder containing horizon-resources.json.",
                        TextStyle::new(13.0),
                        AMBER,
                    );
                }
            }
            let mut detect = false;
            let mut open_resources = None;
            let mut open_game = false;
            let mut open_data = false;
            ui.horizontal(|ui| {
                if ui.add(Button::new("Auto-detect").icon(Icon::Search)).clicked() {
                    detect = true;
                }
                if let Some(path) = &detected {
                    if ui
                        .add(Button::new("Open resources").icon(Icon::Folder))
                        .clicked()
                    {
                        open_resources = Some(path.clone());
                    }
                }
                if ui.add(Button::new("Open game folder").icon(Icon::Folder)).clicked() {
                    open_game = true;
                }
                if ui.add(Button::new("Open data folder").icon(Icon::Folder)).clicked() {
                    open_data = true;
                }
            });
            ui.separator();
            ui.caption("Game folder");
            let r = ui.add(
                TextEdit::new(&mut self.config.settings.game_dir)
                    .hint("Folder for saves, options, packs and screenshots"),
            );
            if r.changed() {
                self.dirty = true;
            }
            ui.caption(&format!("Config and logs: {}", model::data_dir().display()));

            if detect {
                self.auto_detect_resources(ui.ctx);
            }
            if let Some(path) = open_resources {
                model::open_folder(&path);
            }
            if open_game {
                let path = PathBuf::from(self.config.settings.game_dir.trim());
                if path.as_os_str().is_empty() {
                    ui.ctx.toast(Some(Icon::Warning), "Set a game folder first.");
                } else {
                    model::open_folder(&path);
                }
            }
            if open_data {
                model::open_folder(&model::data_dir());
            }
        });

        // Resource preparation.
        ui.card(|ui| {
            ui.spacing = 8.0;
            SettingsRow::new("Prepare resources")
                .icon(Icon::Download, ACCENT)
                .show(ui, |_| {});
            ui.secondary("MCRustium never ships Minecraft files. horizon-prepare imports the pinned version from your own Minecraft: Java Edition installation (official launcher or Prism Launcher) using research-lock.json, then builds the data Horizon needs. A Java runtime matching research-lock.json is required.");
            let busy = self.prepare.is_some();
            ui.add_enabled(!busy, |ui| {
                ui.spacing = 6.0;
                ui.caption("Minecraft folder (official launcher)");
                let r = ui.add(
                    TextEdit::new(&mut self.config.settings.prepare_minecraft_dir)
                        .hint("Auto-detect (leave empty)"),
                );
                if r.changed() {
                    self.dirty = true;
                }
                ui.caption("Server jar (optional)");
                let r = ui.add(
                    TextEdit::new(&mut self.config.settings.prepare_server_jar)
                        .hint("Path to the pinned server jar"),
                );
                if r.changed() {
                    self.dirty = true;
                }
                ui.caption("Prism / MultiMC folder (optional)");
                let r = ui.add(
                    TextEdit::new(&mut self.config.settings.prepare_prism_dir)
                        .hint("Prism root or instance folder"),
                );
                if r.changed() {
                    self.dirty = true;
                }
                ui.caption("Java home (optional)");
                let r = ui.add(
                    TextEdit::new(&mut self.config.settings.prepare_java_home)
                        .hint("Folder containing bin\\java.exe (or bin/java)"),
                );
                if r.changed() {
                    self.dirty = true;
                }
            });
            if busy {
                if let Some(fraction) = self.prepare_fraction {
                    ui.add(
                        ProgressBar::new(fraction)
                            .height(8.0)
                            .tint(ACCENT)
                            .track(Color::white(0.12)),
                    );
                    ui.caption(&format!(
                        "{:.0}% · {}",
                        fraction * 100.0,
                        truncate(&self.prepare_message, 150)
                    ));
                } else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.caption(&truncate(&self.prepare_message, 150));
                    });
                }
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.secondary("Preparing… this can take several minutes. Keep this window open.");
                });
            } else {
                let mut start = false;
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            Button::new("Prepare resources")
                                .prominent()
                                .icon(Icon::Download),
                        )
                        .clicked()
                    {
                        start = true;
                    }
                });
                if start {
                    self.start_prepare(ui.ctx);
                }
                if !self.prepare_message.is_empty() {
                    ui.secondary(&self.prepare_message);
                }
                ui.caption("Progress is also written to logs/prepare.log in the data folder. Prepared files go to .local/horizon-client/<version> beside the engine.");
            }
        });

        // Glass and motion.
        ui.card(|ui| {
            ui.spacing = 10.0;
            SettingsRow::new("Glass & motion")
                .icon(Icon::Drop, PINK)
                .show(ui, |_| {});
            SettingsRow::new("Glass tint").show(ui, |ui| {
                let r = ui.add(
                    Slider::new(&mut self.config.settings.glass_tint, 0.0..=1.0)
                        .step(0.02)
                        .width(180.0)
                        .tint(ACCENT),
                );
                if r.changed() {
                    self.dirty = true;
                }
                ui.caption(&format!("{:.0}%", self.config.settings.glass_tint * 100.0));
            });
            SettingsRow::new("Reduce transparency").show(ui, |ui| {
                if ui
                    .add(Toggle::new(&mut self.config.settings.reduce_transparency))
                    .changed()
                {
                    self.dirty = true;
                }
            });
            SettingsRow::new("Reduce motion").show(ui, |ui| {
                if ui
                    .add(Toggle::new(&mut self.config.settings.reduce_motion))
                    .changed()
                {
                    self.dirty = true;
                }
            });
            SettingsRow::new("Increase contrast").show(ui, |ui| {
                if ui
                    .add(Toggle::new(&mut self.config.settings.increase_contrast))
                    .changed()
                {
                    self.dirty = true;
                }
            });
        });

        // OAuth redirect.
        ui.card(|ui| {
            ui.spacing = 8.0;
            ui.strong("Ely.by OAuth");
            ui.caption("Redirect URI");
            let r = ui.add(
                TextEdit::new(&mut self.config.settings.redirect_uri)
                    .hint(model::DEFAULT_REDIRECT_URI),
            );
            if r.changed() {
                self.dirty = true;
            }
            ui.secondary("Register this exact URI (http://127.0.0.1:<port>/<path>) for the public Ely.by application \"mcrustium\". MCRustium listens on that local port only while you are signing in.");
            let mut reset = false;
            if ui
                .add(Button::new("Reset to default").icon(Icon::Forward).small())
                .clicked()
            {
                reset = true;
            }
            if reset {
                self.config.settings.redirect_uri = model::DEFAULT_REDIRECT_URI.into();
                self.dirty = true;
            }
            ui.caption(&format!("Default: {}", model::DEFAULT_REDIRECT_URI));
        });
    }

    pub(crate) fn about_page(&mut self, ui: &mut Ui) {
        page_header(
            ui,
            "About",
            "MCRustium is a liquid-glass launcher and dashboard for the Horizon Minecraft client, written in Rust.",
        );
        ui.card(|ui| {
            ui.spacing = 10.0;
            ui.horizontal_centered(|ui| {
                if let Some(logo) = self.logo {
                    ui.image(logo, vec2(84.0, 84.0), 20.0);
                } else {
                    ui.space(84.0);
                }
                ui.vertical(300.0, |ui| {
                    ui.spacing = 4.0;
                    ui.heading("MCRustium");
                    ui.secondary(&format!("Version {} · Windows x64", model::VERSION));
                    ui.caption("Liquid glass · rust-glass 0.5.1 · Horizon engine");
                });
            });
            ui.secondary("MCRustium pairs Horizon's native Rust Minecraft engine with a GPU-rendered liquid glass interface. Every piece of glass bends the aurora backdrop behind it, while the launcher stays out of the way: pick a world, sign in with Ely.by if you want online play, and launch. No Microsoft account, no Java at play time, and no game files bundled.");
        });

        ui.grid(2, 12.0, |ui, col| {
            if col == 0 {
                ui.card(|ui| {
                    ui.spacing = 6.0;
                    SettingsRow::new("Links")
                        .icon(Icon::Link, CYAN)
                        .show(ui, |_| {});
                    ui.hyperlink(
                        "MCRustium on GitHub",
                        "https://github.com/sgdev-official/MCRustium",
                    );
                    ui.hyperlink("Horizon engine (MIT)", "https://github.com/horizon-rust/horizon");
                    ui.hyperlink(
                        "rust-glass UI framework (MIT)",
                        "https://github.com/MasterKPG/rust-glass",
                    );
                    ui.hyperlink("Ely.by accounts", "https://ely.by");
                    ui.hyperlink(
                        "Ely.by OAuth applications",
                        "https://account.ely.by/dev/applications",
                    );
                });
            } else {
                ui.card(|ui| {
                    ui.spacing = 6.0;
                    SettingsRow::new("Credits & legal")
                        .icon(Icon::Info, AMBER)
                        .show(ui, |_| {});
                    ui.secondary("Minecraft is a trademark of Mojang Synergies AB. MCRustium is an independent project and is not affiliated with Mojang Studios, Microsoft or Ely.by.");
                    ui.secondary("Engine: Horizon, MIT licensed. Interface: rust-glass 0.5.1, MIT licensed. Account protocol: Ely.by OAuth 2.0 / OpenID Connect.");
                    ui.caption("MCRustium does not include or download Mojang assets. Prepared resources are built locally from a copy of Minecraft that you own.");
                });
            }
        });

        ui.card(|ui| {
            ui.spacing = 6.0;
            ui.strong("Troubleshooting");
            ui.secondary("Game output goes to logs/horizon-client.log and preparation output to logs/prepare.log inside the data folder. On Windows the engine starts without a console window, so these logs are the place to look when a launch fails.");
            let mut open_logs = false;
            if ui.add(Button::new("Open logs folder").icon(Icon::Folder).small()).clicked() {
                open_logs = true;
            }
            if open_logs {
                let dir = model::data_dir().join("logs");
                let _ = std::fs::create_dir_all(&dir);
                model::open_folder(&dir);
            }
        });
    }
}
