use std::convert::Infallible;
use std::env;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use iced::alignment::Alignment;
use iced::executor;
use iced::futures::{future, SinkExt};
use iced::time;
use iced::widget::{button, checkbox, column, container, pick_list, row, scrollable, text, Column};
use iced::{Application, Command, Element, Length, Settings, Subscription, Theme};
use opener::open;

use wakfocus_audio::AudioEngine;
use wakfocus_core::config::{ConfigStore, NotificationPosition, Theme as NotifyTheme, UserConfig};
use wakfocus_core::events::{TurnEvent, WindowSnapshot};
use wakfocus_core::platform::{PermissionState, Platform, WindowHandle};
use wakfocus_core::runtime::{FocusRuntime, FocusRuntimeHandle};
use wakfocus_core::telemetry;

#[cfg(windows)]
type PlatformImpl = wakfocus_platform_win::WindowsPlatform;

#[cfg(target_os = "macos")]
type PlatformImpl = wakfocus_platform_mac::MacPlatform;

type SharedPlatform = Arc<dyn Platform>;

pub fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    #[cfg(target_os = "macos")]
    {
        wakfocus_platform_mac::ensure_screen_capture_permission();
        wakfocus_platform_mac::ensure_accessibility_permission();
    }

    let args: Vec<String> = env::args().collect();
    let check_permission = args.iter().any(|arg| arg == "--check-permission");

    let platform: SharedPlatform = Arc::new(PlatformImpl::new());

    if check_permission {
        println!("Permission state: {:?}", platform.permission_state());
        return Ok(());
    }

    let config = Arc::new(ConfigStore::load()?);
    let runtime = Arc::new(FocusRuntime::spawn(Arc::clone(&platform)));
    let audio = Arc::new(AudioEngine::new()?);

    let flags = AppFlags {
        config,
        platform,
        runtime,
        audio,
    };

    let mut settings = Settings::with_flags(flags);
    settings.window.size = (500, 620);
    settings.window.resizable = false;
    settings.window.decorations = true;
    settings.window.transparent = false;

    DesktopApp::run(settings).map_err(Into::into)
}

struct AppFlags {
    config: Arc<ConfigStore>,
    platform: SharedPlatform,
    runtime: Arc<FocusRuntimeHandle>,
    audio: Arc<AudioEngine>,
}

struct DesktopApp {
    config: Arc<ConfigStore>,
    config_snapshot: UserConfig,
    platform: SharedPlatform,
    runtime: Arc<FocusRuntimeHandle>,
    audio: Arc<AudioEngine>,
    permission_state: PermissionState,
    windows: Vec<WindowSnapshot>,
    notifications: Vec<ActiveNotification>,
    status_message: Option<String>,
    logs: Vec<String>,
    active_tab: ActiveTab,
}

#[derive(Debug, Clone)]
enum Message {
    ToggleFocus,
    ToggleNotify,
    ToggleNotifyEnd,
    ToggleSound,
    PositionChanged(NotificationPosition),
    ThemeChanged(NotifyTheme),
    ChooseSound,
    GearfuLink,
    TurnEvent(TurnEvent),
    SnapshotTick,
    SelectTab(ActiveTab),
    FocusWindow(WindowHandle),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Settings,
    Logs,
}

impl Application for DesktopApp {
    type Executor = executor::Default;
    type Message = Message;
    type Theme = Theme;
    type Flags = AppFlags;

    fn new(flags: Self::Flags) -> (Self, Command<Message>) {
        let snapshot = flags.config.snapshot();
        let runtime_snapshot = flags.runtime.snapshot();
        (
            Self {
                config: flags.config,
                config_snapshot: snapshot,
                platform: flags.platform,
                runtime: flags.runtime,
                audio: flags.audio,
                permission_state: runtime_snapshot.permission,
                windows: runtime_snapshot.windows,
                notifications: Vec::new(),
                status_message: None,
                logs: Vec::new(),
                active_tab: ActiveTab::Settings,
            },
            Command::none(),
        )
    }

    fn title(&self) -> String {
        "WakFocus".to_string()
    }

    fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::ToggleFocus => {
                let value = self.config.toggle_focus_application();
                self.config_snapshot.focus_application = value;
            }
            Message::ToggleNotify => {
                let value = self.config.toggle_notify_user();
                self.config_snapshot.notify_user = value;
            }
            Message::ToggleNotifyEnd => {
                let value = self.config.toggle_notify_user_end_turn();
                self.config_snapshot.notify_user_end_turn = value;
            }
            Message::ToggleSound => {
                let value = self.config.toggle_enable_song();
                self.config_snapshot.enable_song = value;
            }
            Message::PositionChanged(position) => {
                self.config.set_notification_position(position);
                self.config_snapshot.notification_position = position;
            }
            Message::ThemeChanged(theme) => {
                self.config.set_theme(theme);
                self.config_snapshot.theme = theme;
            }
            Message::ChooseSound => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Wave", &["wav"])
                    .pick_file()
                {
                    let target = self.config.paths().custom_sound.clone();
                    let result = std::fs::copy(&path, &target);
                    self.status_message = Some(match result {
                        Ok(_) => format!("Son copié vers {}", target.display()),
                        Err(err) => format!("Erreur copie du son: {err}"),
                    });
                }
            }
            Message::GearfuLink => {
                if let Err(err) = open("https://naquos.github.io/Gearfu") {
                    self.status_message = Some(format!("Impossible d'ouvrir la page: {err}"));
                }
            }
            Message::TurnEvent(event) => {
                self.handle_turn_event(event);
            }
            Message::SnapshotTick => {
                self.notifications
                    .retain(|notif| notif.expires_at > Instant::now());
                let snapshot = self.runtime.snapshot();
                self.permission_state = snapshot.permission;
                self.windows = snapshot.windows;
                // Refresh recent telemetry lines for the Logs tab.
                self.logs = telemetry::read_recent(200);
            }
            Message::SelectTab(tab) => {
                self.active_tab = tab;
            }
            Message::FocusWindow(handle) => {
                tracing::info!(?handle, source = "manual", "focusing window");
                if let Err(err) = self.platform.focus_window(handle) {
                    self.status_message = Some(format!("Impossible de focus la fenêtre: {err}"));
                    tracing::warn!(?handle, %err, source = "manual", "focus failed");
                } else {
                    tracing::info!(?handle, source = "manual", "focus request completed");
                }
            }
        }
        Command::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch(vec![
            turn_event_subscription(Arc::clone(&self.runtime)),
            time::every(Duration::from_millis(1000)).map(|_| Message::SnapshotTick),
        ])
    }

    fn view(&self) -> Element<'_, Message> {
        let header = text("WakFocus").size(32);

        let tabs = row![
            button("Paramètres").on_press(Message::SelectTab(ActiveTab::Settings)),
            button("Journal").on_press(Message::SelectTab(ActiveTab::Logs)),
        ]
        .spacing(8);

        let toggles = column![
            checkbox(
                "Activer le focus automatique sur Wakfu",
                self.config_snapshot.focus_application,
                |_| Message::ToggleFocus,
            ),
            checkbox(
                "Activer les notifications de début de tour",
                self.config_snapshot.notify_user,
                |_| Message::ToggleNotify,
            ),
            checkbox(
                "Activer les notifications de fin de tour",
                self.config_snapshot.notify_user_end_turn,
                |_| Message::ToggleNotifyEnd,
            ),
            checkbox(
                "Activer le son pour les notifications",
                self.config_snapshot.enable_song,
                |_| Message::ToggleSound,
            ),
        ]
        .spacing(12);

        let position_picker_row = row![
            text("Position des notifications :"),
            pick_list(
                &NotificationPosition::ALL,
                Some(self.config_snapshot.notification_position),
                Message::PositionChanged,
            )
            .placeholder("Choisir"),
        ]
        .spacing(12)
        .align_items(Alignment::Center);

        let theme_picker_row = row![
            text("Thême des notifications :"),
            pick_list(
                &NotifyTheme::ALL,
                Some(self.config_snapshot.theme),
                Message::ThemeChanged,
            )
            .placeholder("Choisir"),
        ]
        .spacing(12)
        .align_items(Alignment::Center);

        let settings_section = {
            let mut section = column![
                toggles,
                position_picker_row,
                theme_picker_row,
                row![
                    button("Changer le son (*.wav)").on_press(Message::ChooseSound),
                    button("Gearfu - Trieur d'items").on_press(Message::GearfuLink)
                ]
                .spacing(12),
                text("Sessions détectées").size(20),
                self.windows_view(),
            ]
            .spacing(20)
            .align_items(Alignment::Start);

            if let Some(message) = permission_message(self.permission_state) {
                section = section.push(container(text(message).size(16)).padding(12));
            }

            if let Some(message) = &self.status_message {
                section = section.push(text(message).size(14));
            }

            if !self.notifications.is_empty() {
                let cards = self
                    .notifications
                    .iter()
                    .fold(Column::new().spacing(8), |col, notif| {
                        col.push(container(text(&notif.text)).padding(8))
                    });
                section = section.push(text("Notifications").size(20)).push(cards);
            }

            section
        };

        let logs_section = {
            let mut col = Column::new().spacing(4);
            if self.logs.is_empty() {
                col = col.push(text("Aucune entrée de journal pour l'instant."));
            } else {
                for line in &self.logs {
                    col = col.push(text(line));
                }
            }
            column![
                text("Journal de détection").size(20),
                scrollable(col).height(Length::Fill),
            ]
            .spacing(12)
        };

        let content = match self.active_tab {
            ActiveTab::Settings => settings_section,
            ActiveTab::Logs => logs_section,
        };

        let body = scrollable(column![header, tabs, content].spacing(16));

        container(body)
            .padding(20)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn turn_event_subscription(handle: Arc<FocusRuntimeHandle>) -> Subscription<Message> {
    iced::subscription::channel("turn-events", 100, move |mut sender| {
        let mut receiver = handle.subscribe();
        async move {
            while let Ok(event) = receiver.recv().await {
                if sender.send(Message::TurnEvent(event)).await.is_err() {
                    break;
                }
            }
            future::pending::<Infallible>().await
        }
    })
}

impl DesktopApp {
    fn windows_view(&self) -> Element<'_, Message> {
        let mut column = Column::new().spacing(12);
        for window in &self.windows {
            let label = format!(
                "{} — {}",
                window.character_name,
                if window.is_player_turn {
                    "Votre tour"
                } else {
                    "En attente"
                }
            );
            let focus_btn = button("Focus").on_press(Message::FocusWindow(window.handle));
            let detection = detection_summary(&window.detection);
            column = column.push(
                column![
                    row![text(label), focus_btn]
                        .spacing(12)
                        .align_items(Alignment::Center),
                    text(detection).size(14),
                ]
                .spacing(4)
                .padding(4),
            );
        }
        if self.windows.is_empty() {
            column = column.push(text("Aucune fenêtre Wakfu détectée."));
        }
        column.into()
    }

    fn handle_turn_event(&mut self, event: TurnEvent) {
        match event {
            TurnEvent::PlayerTurn {
                window,
                character_name,
                ..
            } => {
                if self.config_snapshot.focus_application {
                    tracing::info!(handle = ?window.handle, character = %character_name, source = "auto", "focusing window");
                    if let Err(err) = self.platform.focus_window(window.handle) {
                        self.status_message =
                            Some(format!("Impossible de focus la fenêtre: {err}"));
                        tracing::warn!(handle = ?window.handle, %err, source = "auto", "focus failed");
                    } else {
                        tracing::info!(handle = ?window.handle, character = %character_name, source = "auto", "focus request completed");
                    }
                }
                if self.config_snapshot.enable_song {
                    if let Err(err) = self.audio.play_notification(self.config.paths()) {
                        tracing::warn!(%err, "audio playback failed");
                    }
                }
                if self.config_snapshot.notify_user {
                    let message = format!("C'est au tour de {character_name}");
                    self.notifications.push(ActiveNotification::new(message));
                }
            }
            TurnEvent::EndTurn { character_name, .. } => {
                if self.config_snapshot.notify_user_end_turn {
                    let message = format!("C'est la fin du tour de {character_name}");
                    self.notifications.push(ActiveNotification::new(message));
                }
            }
            TurnEvent::PermissionRequired(state) => {
                self.permission_state = state;
                let msg = permission_message(state)
                    .unwrap_or("Autorisez WakFocus dans les paramètres système.");
                self.status_message = Some(msg.into());
            }
            TurnEvent::PermissionRestored => {
                self.permission_state = PermissionState::Granted;
                self.status_message = Some("Permissions restaurées.".into());
            }
        }
    }
}

struct ActiveNotification {
    text: String,
    expires_at: Instant,
}

impl ActiveNotification {
    fn new(text: String) -> Self {
        Self {
            text,
            expires_at: Instant::now() + Duration::from_secs(5),
        }
    }
}

fn detection_summary(d: &wakfocus_core::events::DetectionSnapshot) -> String {
    format!(
        "Combat: {combat} | Boutique: {boutique} | PA/PM: {pa_pm} | Pass: {pass} | Alliés: {allies} | Adversaires: {opponents}",
        combat = bool_label(d.in_fight),
        boutique = bool_label(d.boutique_match),
        pa_pm = bool_label(d.pa_pm_match),
        pass = bool_label(d.timeline_pass),
        allies = bool_label(d.timeline_allies),
        opponents = bool_label(d.timeline_opponents),
    )
}

fn bool_label(value: bool) -> &'static str {
    if value {
        "Oui"
    } else {
        "Non"
    }
}

fn permission_message(state: PermissionState) -> Option<&'static str> {
    match state {
        PermissionState::ScreenRecordingRequired => Some(
            "Autorisez WakFocus dans Confidentialité > Enregistrement de l'écran.",
        ),
        PermissionState::AccessibilityRequired => Some(
            "Autorisez WakFocus dans Confidentialité > Accessibilité pour activer le focus automatique.",
        ),
        _ => None,
    }
}
