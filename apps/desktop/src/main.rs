use std::convert::Infallible;
use std::env;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use iced::alignment::{Horizontal, Vertical};
use iced::executor;
use iced::futures::{future, SinkExt};
use iced::time;
use iced::widget::{
    button, checkbox, column, container, horizontal_space, pick_list, row, scrollable, text,
    Column, Container,
};
use iced::window;
use iced::Color;
use iced::{Alignment, Application, Command, Element, Length, Settings, Subscription, Theme};
use iced_runtime::command::Action as RuntimeAction;
use opener::open;
use std::path::PathBuf;

use wakfocus_audio::AudioEngine;
use wakfocus_core::config::{ConfigStore, NotificationPosition, Theme as NotifyTheme, UserConfig};
use wakfocus_core::events::{TurnEvent, WindowSnapshot};
use wakfocus_core::platform::{PermissionState, Platform};
use wakfocus_core::runtime::{FocusRuntime, FocusRuntimeHandle};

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
    wakfocus_platform_mac::ensure_screen_capture_permission();

    let args: Vec<String> = env::args().collect();
    let check_permission = args.iter().any(|arg| arg == "--check-permission");

    let platform: SharedPlatform = Arc::new(PlatformImpl::new());

    if check_permission {
        println!("Permission state: {:?}", platform.permission_state());
        return Ok(());
    }

    let config = Arc::new(ConfigStore::load()?);
    let runtime = Arc::new(FocusRuntime::spawn(Arc::clone(&platform)));
    let bundle_path = macos_bundle_path();
    let audio = Arc::new(AudioEngine::new()?);

    let flags = AppFlags {
        config,
        platform,
        runtime,
        audio,
        macos_bundle: bundle_path,
    };

    let mut settings = Settings::with_flags(flags);
    settings.window.size = (500, 620);
    settings.window.resizable = false;
    settings.window.decorations = false;
    settings.window.transparent = true;

    DesktopApp::run(settings).map_err(Into::into)
}

struct AppFlags {
    config: Arc<ConfigStore>,
    platform: SharedPlatform,
    runtime: Arc<FocusRuntimeHandle>,
    audio: Arc<AudioEngine>,
    macos_bundle: Option<PathBuf>,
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
    MinimizeWindow,
    CloseWindow,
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
            }
            Message::MinimizeWindow => {
                return Command::single(RuntimeAction::Window(window::Action::Minimize(true)));
            }
            Message::CloseWindow => {
                return Command::single(RuntimeAction::Window(window::Action::Close));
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

        let position_picker = pick_list(
            &NotificationPosition::ALL,
            Some(self.config_snapshot.notification_position),
            Message::PositionChanged,
        )
        .placeholder("Position de la pop up");

        let theme_picker = pick_list(
            &NotifyTheme::ALL,
            Some(self.config_snapshot.theme),
            Message::ThemeChanged,
        )
        .placeholder("Thême des notifications");

        let dropdowns = column![
            row![
                text("Position de la pop up de notification :"),
                position_picker
            ]
            .spacing(16),
            row![text("Thême à appliquer aux notifications :"), theme_picker].spacing(16),
        ]
        .spacing(16);

        let choose_sound_btn = button("Changer le son (*.wav)").on_press(Message::ChooseSound);
        let gearfu_btn = button("Gearfu - Trieur d'items").on_press(Message::GearfuLink);

        let mut content = column![
            toggles,
            dropdowns,
            row![choose_sound_btn, gearfu_btn].spacing(16),
            text("Sessions détectées").size(20),
            self.windows_view(),
        ]
        .spacing(20)
        .align_items(Alignment::Start);

        if let Some(message) = &self.status_message {
            content = content.push(text(message).size(14));
        }

        if self.permission_state != PermissionState::Granted {
            content = content.push(
                container(
                    text("Permissions requises : activez l'accès à l'écran pour WakFocus.")
                        .size(16)
                        .style(iced::theme::Text::Color(Color::from_rgb(1.0, 0.3, 0.3))),
                )
                .padding(12)
                .style(iced::theme::Container::Custom(Box::new(
                    style::WarningContainer,
                ))),
            );
        }

        let panel = column![self.header_view(), scrollable(content)]
            .spacing(16)
            .padding(24);

        let mut main = container(panel)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(iced::theme::Container::Custom(Box::new(
                style::ShellContainer,
            )));

        if !self.notifications.is_empty() {
            let (h_align, v_align) =
                notification_alignment(self.config_snapshot.notification_position);
            let cards = self
                .notifications
                .iter()
                .fold(Column::new().spacing(10), |col, notif| {
                    col.push(notification_card(notif))
                });
            let overlay = container(cards)
                .padding(12)
                .align_x(h_align)
                .align_y(v_align)
                .width(Length::Fill)
                .height(Length::Fill);
            main = container(column![main, overlay,])
                .width(Length::Fill)
                .height(Length::Fill);
        }

        main.into()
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
        let mut column = Column::new().spacing(8);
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
            column = column.push(container(text(label)));
        }
        if self.windows.is_empty() {
            column = column.push(text("Aucune fenêtre Wakfu détectée."));
        }
        column.into()
    }

    fn header_view(&self) -> Container<'_, Message> {
        let title = text("WakFocus")
            .size(28)
            .style(iced::theme::Text::Color(Color::from_rgb(0.9, 0.75, 0.55)));

        let actions = row![
            button("_")
                .style(iced::theme::Button::Text)
                .on_press(Message::MinimizeWindow),
            button("×")
                .style(iced::theme::Button::Text)
                .on_press(Message::CloseWindow),
        ]
        .spacing(8);

        container(
            row![title, horizontal_space(Length::Fill), actions]
                .align_items(Alignment::Center)
                .spacing(12),
        )
        .width(Length::Fill)
        .style(iced::theme::Container::Custom(Box::new(
            style::HeaderContainer,
        )))
    }

    fn handle_turn_event(&mut self, event: TurnEvent) {
        match event {
            TurnEvent::PlayerTurn {
                window,
                character_name,
                ..
            } => {
                if self.config_snapshot.focus_application {
                    if let Err(err) = self.platform.focus_window(window.handle) {
                        self.status_message =
                            Some(format!("Impossible de focus la fenêtre: {err}"));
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
                self.status_message =
                    Some("Autorisez WakFocus dans les paramètres système.".into());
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

fn notification_card(notification: &ActiveNotification) -> Container<'_, Message> {
    container(text(&notification.text).size(16))
        .padding(12)
        .style(iced::theme::Container::Custom(Box::new(
            style::NotificationCard,
        )))
}

fn notification_alignment(position: NotificationPosition) -> (Horizontal, Vertical) {
    match position {
        NotificationPosition::TopLeft => (Horizontal::Left, Vertical::Top),
        NotificationPosition::Top => (Horizontal::Center, Vertical::Top),
        NotificationPosition::TopRight => (Horizontal::Right, Vertical::Top),
        NotificationPosition::Center => (Horizontal::Center, Vertical::Center),
        NotificationPosition::BottomLeft => (Horizontal::Left, Vertical::Bottom),
        NotificationPosition::Bottom => (Horizontal::Center, Vertical::Bottom),
        NotificationPosition::BottomRight => (Horizontal::Right, Vertical::Bottom),
    }
}

mod style {
    use iced::widget::container;
    use iced::{Color, Theme};

    pub struct ShellContainer;
    pub struct HeaderContainer;
    pub struct WarningContainer;
    pub struct NotificationCard;

    impl container::StyleSheet for ShellContainer {
        type Style = Theme;

        fn appearance(&self, _style: &Theme) -> container::Appearance {
            container::Appearance {
                background: Some(Color::from_rgba8(12, 12, 18, 0.92).into()),
                border_radius: 28.0.into(),
                border_width: 1.0,
                border_color: Color::from_rgba8(230, 189, 139, 0.5),
                ..Default::default()
            }
        }
    }

    impl container::StyleSheet for HeaderContainer {
        type Style = Theme;

        fn appearance(&self, _style: &Theme) -> container::Appearance {
            container::Appearance {
                background: Some(Color::from_rgba8(30, 28, 38, 0.95).into()),
                border_radius: 24.0.into(),
                ..Default::default()
            }
        }
    }

    impl container::StyleSheet for WarningContainer {
        type Style = Theme;

        fn appearance(&self, _style: &Theme) -> container::Appearance {
            container::Appearance {
                background: Some(Color::from_rgba8(255, 210, 210, 0.12).into()),
                border_radius: 12.0.into(),
                border_width: 1.0,
                border_color: Color::from_rgba8(255, 77, 77, 0.6),
                ..Default::default()
            }
        }
    }

    impl container::StyleSheet for NotificationCard {
        type Style = Theme;

        fn appearance(&self, _style: &Theme) -> container::Appearance {
            container::Appearance {
                background: Some(Color::from_rgba8(43, 37, 54, 0.95).into()),
                border_radius: 16.0.into(),
                border_width: 1.0,
                border_color: Color::from_rgba8(230, 189, 139, 0.4),
                ..Default::default()
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn macos_bundle_path() -> Option<PathBuf> {
    dirs::home_dir().map(|home| home.join("Library/Application Support/WakFocus"))
}

#[cfg(not(target_os = "macos"))]
fn macos_bundle_path() -> Option<PathBuf> {
    None
}
