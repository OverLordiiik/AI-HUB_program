// AI Hub 0.9 — все ИИ-сайты в одном окне.
// Дизайн «Графит»: вкладки ИИ сверху и своя рамка окна. Можно вернуть классический вид: панель слева.
// В классическом виде слева панель с сайтами. В центре один сайт или два рядом (с общим вопросом снизу).
// Справа (по кнопке) переводчик или «Мои промты».
// Входы в аккаунты хранятся в %LOCALAPPDATA%\AI Hub (как в обычном браузере),
// пароли от сайтов программа не видит и не хранит.
//
// Внешний вид всех своих страниц (панель, настройки, PIN-экран...) лежит в pages.rs.
// Подсчёт статистики и проверок сервисов — в stats.rs, расписание сообщений — в sched.rs.
// Значок в трее (возле часов), автозапуск через реестр Windows.

#![windows_subsystem = "windows"]

mod catalog;
mod dialog;
mod fav;
mod pages;
mod sched;
mod stats;
mod translate;
mod update;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use sha2::{Digest, Sha256};
use tao::{
    dpi::LogicalSize as WinSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Icon, ResizeDirection, Theme as WinTheme, UserAttentionType, Window, WindowBuilder},
};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use chrono::{Datelike, Timelike};
use wry::{
    dpi::{LogicalPosition, LogicalSize},
    Rect, Theme as WebTheme, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    WebViewExtWindows,
};

use pages::*;
use sched::{Answer, Due, Task};
use stats::{Stats, StatusLog};

pub const APP_NAME: &str = "AI Hub";
pub const APP_VERSION: &str = "0.12.5";
pub const CUSTOM_GROUP: &str = "Мои сайты";
pub const SETTINGS: &str = "settings";
pub const STATS: &str = "stats";
pub const SCHEDULE: &str = "schedule";
pub const LIBRARY: &str = "library";
pub const CATALOG: &str = "catalog";
pub const GITHUB: &str = "github";
/// Репозиторий программы по умолчанию: через него идёт автообновление.
pub const DEFAULT_REPO: &str = "OverLordiiik/AI-HUB_program";

/// Свои страницы, которые открываются вместо сайта.
fn is_page(id: &str) -> bool {
    id == SETTINGS || id == STATS || id == SCHEDULE || id == LIBRARY || id == CATALOG || id == GITHUB
}

/// Порт, по которому вторая копия программы находит первую (только внутри компьютера).
const INSTANCE_PORT: u16 = 47811;

/// Официальные страницы статуса (там, где они есть).
const STATUS_PAGES: &[(&str, &str)] = &[
    ("chatgpt", "https://status.openai.com/api/v2/summary.json"),
    ("claude", "https://status.claude.com/api/v2/summary.json"),
    ("deepseek", "https://status.deepseek.com/api/v2/summary.json"),
    ("elevenlabs", "https://status.elevenlabs.io/api/v2/summary.json"),
];

/// Высота нижней строки «Спросить оба ИИ».
const ASK_BAR_H: f64 = 60.0;
/// Дизайн «Графит»: высота верхней полосы с вкладками и толщина рамки, за которую окно растягивают.
const TOP_H: f64 = 44.0;
const EDGE: f64 = 5.0;
/// Сколько неверных PIN-кодов можно ввести до паузы и сколько длится пауза.
const MAX_TRIES: u32 = 5;
const WAIT_SECS: u64 = 30;

// Иконка окна: картинка 64x64 в виде готовых пикселей.
const ICON_RGBA: &[u8] = include_bytes!("../assets/icon64.rgba");

// (id, название, адрес, группа)
pub const BUILTIN: &[(&str, &str, &str, &str)] = &[
    ("chatgpt",    "ChatGPT",    "https://chatgpt.com",       "Чаты"),
    ("claude",     "Claude",     "https://claude.ai",         "Чаты"),
    ("gemini",     "Gemini",     "https://gemini.google.com", "Чаты"),
    ("deepseek",   "DeepSeek",   "https://chat.deepseek.com", "Чаты"),
    ("grok",       "Grok",       "https://grok.com",          "Чаты"),
    ("qwen",       "Qwen",       "https://chat.qwen.ai",      "Чаты"),
    ("lechat",     "Le Chat",    "https://chat.mistral.ai",   "Чаты"),
    ("perplexity", "Perplexity", "https://www.perplexity.ai", "Поиск"),
    ("elevenlabs", "ElevenLabs", "https://elevenlabs.io/app", "Голос"),
    ("suno",       "Suno",       "https://suno.com",          "Музыка"),
    ("leonardo",   "Leonardo",   "https://app.leonardo.ai",   "Картинки"),
    ("ideogram",   "Ideogram",   "https://ideogram.ai",       "Картинки"),
];

pub const GROUPS: &[&str] = &["Чаты", "Поиск", "Голос", "Музыка", "Картинки", CUSTOM_GROUP];

// (id, цвет, название)
pub const ACCENTS: &[(&str, &str, &str)] = &[
    ("blue",   "#4c8dff", "Синий"),
    ("violet", "#8b5cf6", "Фиолетовый"),
    ("green",  "#22c55e", "Зелёный"),
    ("orange", "#f59e0b", "Оранжевый"),
    ("pink",   "#ec4899", "Розовый"),
    ("red",    "#ef4444", "Красный"),
];

// (id, название, адрес)
pub const TRANSLATORS: &[(&str, &str, &str)] = &[
    ("google", "Google Переводчик", "https://translate.google.com/?sl=auto&tl=ru"),
    ("deepl",  "DeepL",             "https://www.deepl.com/translator"),
    ("yandex", "Яндекс Переводчик", "https://translate.yandex.ru/"),
];

pub const THEMES: &[(&str, &str)] = &[("dark", "Тёмная"), ("light", "Светлая"), ("auto", "Как в Windows")];

// Промты, которые появятся при первом запуске.
const DEFAULT_PROMPTS: &[(&str, &str)] = &[
    ("Объясни просто", "Объясни простыми словами, как человеку, который не разбирается в теме:\n"),
    ("Переведи на английский", "Переведи этот текст на английский язык, сохрани смысл и стиль:\n"),
    ("Проверь текст", "Проверь этот текст на ошибки и опечатки и покажи исправленный вариант:\n"),
    ("Оцени ответ другого ИИ", "Вот ответ другого ИИ. Что в нём верно, а что нет? Дополни, если что-то упущено:\n\n"),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Builtin, // встроенный сайт
    Account, // второй аккаунт встроенного сайта
    Custom,  // свой сайт
}

pub struct Site {
    pub id: String,
    pub name: String,
    pub url: String,
    pub group: String,
    pub kind: Kind,
    pub base: String,    // для второго аккаунта — id исходного сайта
    pub profile: String, // папка входа: "" — общая, иначе своя у второго аккаунта
    pub badge: String,   // цифра на иконке второго аккаунта
}

pub struct Account {
    pub id: String,
    pub base: String,
    pub name: String,
}

pub struct Prompt {
    pub title: String,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Panel {
    None,
    Translator,
    Prompts,
    Timers,
}

enum UserEvent {
    Msg(String),        // от своих страниц
    Site(String, bool), // от сайта ИИ: пользователь активен (false) или отправил сообщение (true)
    Show,               // показать окно (значок в трее или вторая копия программы)
    Menu(String),       // пункт меню в трее
    Run(u64, String),   // от скрытого окна, которое выполняет задание из расписания
    Dlg(u32, String),   // ответ страницы в «Диалоге ИИ»: номер реплики и то, что прочитали
}

// ======================= Настройки =======================

pub struct Settings {
    pub theme: String,
    pub accent: String,
    pub labels: bool,
    pub zoom: u32,
    pub translator: String,
    pub hidden: Vec<String>,
    pub last: String,
    pub autosend: bool,
    pub tray: bool,      // крестик прячет в трей
    pub tray_told: bool, // уже рассказали, что программа ушла в трей
    pub ans_seen: u64,   // ответы расписания новее этого времени считаются непрочитанными
    pub design: String,  // "graphite" — вкладки сверху и своя рамка, "classic" — панель слева
    pub repo: String,     // репозиторий на GitHub «владелец/название» для проверки обновлений
    pub upd_told: String, // версия, о которой уже сообщили окном
    pub autoupd: bool,    // скачивать обновления сами
    pub autotr: bool,     // переводить описания в каталоге сами
    pub sleep_min: u32,   // через сколько минут закрывать неоткрываемые сайты (0 — не закрывать)
    // Ниже — временное (в файл не сохраняется), нужно только для отрисовки страниц.
    pub upd_dot: bool,
    pub upd_status: String,
    pub upd_ver: String,
    pub upd_url: String,
    pub upd_asset: String, // ссылка на exe из релиза (если приложен)
    pub upd_ready: bool,   // обновление скачано и ждёт установки
    pub upd_dl: bool,      // сейчас скачивается
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "dark".into(),
            accent: "blue".into(),
            labels: true,
            zoom: 100,
            translator: "google".into(),
            hidden: Vec::new(),
            last: "chatgpt".into(),
            autosend: true,
            tray: true,
            tray_told: false,
            ans_seen: 0,
            design: "graphite".into(),
            repo: DEFAULT_REPO.into(),
            upd_told: String::new(),
            upd_dot: false,
            upd_status: String::new(),
            upd_ver: String::new(),
            upd_url: String::new(),
            upd_asset: String::new(),
            upd_ready: false,
            upd_dl: false,
            autoupd: true,
            autotr: true,
            sleep_min: 0,
        }
    }
}

impl Settings {
    fn load() -> Self {
        let mut s = Settings::default();
        if let Ok(text) = std::fs::read_to_string(data_dir().join("settings.txt")) {
            for line in text.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    s.apply(k.trim(), v.trim());
                }
            }
        }
        s
    }

    fn save(&self) {
        let text = format!(
            "theme={}\naccent={}\nlabels={}\nzoom={}\ntranslator={}\nhidden={}\nlast={}\nautosend={}\ntray={}\ntray_told={}\nans_seen={}\ndesign={}\nrepo={}\nupd_told={}\nautoupd={}\nautotr={}\nsleep={}\n",
            self.theme,
            self.accent,
            self.labels as u8,
            self.zoom,
            self.translator,
            self.hidden.join(","),
            self.last,
            self.autosend as u8,
            self.tray as u8,
            self.tray_told as u8,
            self.ans_seen,
            self.design,
            self.repo,
            self.upd_told,
            self.autoupd as u8,
            self.autotr as u8,
            self.sleep_min,
        );
        let _ = std::fs::write(data_dir().join("settings.txt"), text);
    }

    /// Меняет одну настройку. Возвращает false, если значение неправильное.
    fn apply(&mut self, key: &str, val: &str) -> bool {
        match key {
            "theme" if THEMES.iter().any(|t| t.0 == val) => self.theme = val.into(),
            "accent" if ACCENTS.iter().any(|a| a.0 == val) => self.accent = val.into(),
            "translator" if TRANSLATORS.iter().any(|t| t.0 == val) => self.translator = val.into(),
            "labels" => self.labels = val == "1",
            "autosend" => self.autosend = val == "1",
            "tray" => self.tray = val == "1",
            "tray_told" => self.tray_told = val == "1",
            "ans_seen" => self.ans_seen = val.parse().unwrap_or(0),
            "design" if val == "graphite" || val == "classic" => self.design = val.into(),
            "zoom" => match val.parse::<u32>() {
                Ok(z) => self.zoom = z.clamp(50, 200),
                Err(_) => return false,
            },
            "hidden" => {
                self.hidden = val
                    .split(',')
                    .map(|x| x.trim().to_string())
                    .filter(|x| !x.is_empty())
                    .collect()
            }
            "last" => self.last = val.into(),
            "repo" if val.is_empty() || update::repo_ok(val) => self.repo = val.into(),
            "autoupd" => self.autoupd = val == "1",
            "autotr" => self.autotr = val == "1",
            "sleep" if matches!(val, "0" | "30" | "60" | "180") => self.sleep_min = val.parse().unwrap_or(0),
            "upd_told" => self.upd_told = val.chars().take(40).collect(),
            _ => return false,
        }
        true
    }

    pub fn accent_hex(&self) -> &'static str {
        ACCENTS.iter().find(|a| a.0 == self.accent).map(|a| a.1).unwrap_or("#4c8dff")
    }

    fn translator_url(&self) -> &'static str {
        TRANSLATORS
            .iter()
            .find(|t| t.0 == self.translator)
            .map(|t| t.2)
            .unwrap_or(TRANSLATORS[0].2)
    }

    fn sidebar_width(&self) -> f64 {
        if self.labels { 80.0 } else { 60.0 }
    }

    pub fn graphite(&self) -> bool {
        self.design == "graphite"
    }

    fn win_theme(&self) -> Option<WinTheme> {
        match self.theme.as_str() {
            "dark" => Some(WinTheme::Dark),
            "light" => Some(WinTheme::Light),
            _ => None,
        }
    }

    fn web_theme(&self) -> WebTheme {
        match self.theme.as_str() {
            "dark" => WebTheme::Dark,
            "light" => WebTheme::Light,
            _ => WebTheme::Auto,
        }
    }
}

// ======================= PIN-код =======================
// Хранится не сам PIN, а его «отпечаток» (хеш с солью) в файле pin.txt.

struct Pin {
    salt: String,
    hash: String,
    len: usize,
}

impl Pin {
    fn new(code: &str) -> Pin {
        let salt = new_salt();
        Pin { hash: hash_pin(&salt, code), salt, len: code.len() }
    }

    fn check(&self, code: &str) -> bool {
        code.len() == self.len && hash_pin(&self.salt, code) == self.hash
    }

    fn load() -> Option<Pin> {
        let text = std::fs::read_to_string(data_dir().join("pin.txt")).ok()?;
        let mut parts = text.trim().split(':');
        let salt = parts.next()?.to_string();
        let hash = parts.next()?.to_string();
        let len = parts.next()?.parse::<usize>().ok()?;
        if salt.is_empty() || hash.len() != 64 || !(4..=8).contains(&len) {
            return None;
        }
        Some(Pin { salt, hash, len })
    }

    fn save(pin: Option<&Pin>) {
        let path = data_dir().join("pin.txt");
        match pin {
            Some(p) => {
                let _ = std::fs::write(path, format!("{}:{}:{}", p.salt, p.hash, p.len));
            }
            None => {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

fn valid_pin(code: &str) -> bool {
    (4..=8).contains(&code.len()) && code.chars().all(|c| c.is_ascii_digit())
}

fn hash_pin(salt: &str, code: &str) -> String {
    let mut d = Sha256::digest(format!("{salt}:{code}").as_bytes()).to_vec();
    for _ in 0..20_000 {
        let mut h = Sha256::new();
        h.update(&d);
        h.update(salt.as_bytes());
        d = h.finalize().to_vec();
    }
    hex(&d)
}

fn new_salt() -> String {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let d = Sha256::digest(format!("{t}:{}:{:p}", std::process::id(), &t).as_bytes());
    hex(&d[..16])
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// ======================= Программа =======================

struct App {
    window: Window,
    proxy: EventLoopProxy<UserEvent>,
    contexts: HashMap<String, WebContext>, // папки входов: "" — общая, иначе вторые аккаунты
    sidebar: WebView,
    views: HashMap<String, WebView>,
    settings_view: Option<WebView>,
    settings_section: String,
    translator: Option<WebView>,
    prompts_view: Option<WebView>,
    timers_view: Option<WebView>,
    timers: HashMap<String, u64>, // id сайта -> когда снимется лимит (мс с 1970 года)
    next_tick: Instant,
    ask_view: Option<WebView>,
    lock_view: Option<WebView>,
    panel: Panel,
    start: String,         // сайт, который откроется после ввода PIN-кода
    current: String,       // сайт в левой (или единственной) половине, либо "settings"
    split: Option<String>, // сайт в правой половине
    sites: Vec<Site>,
    accounts: Vec<Account>,
    next_custom: usize,
    prompts: Vec<Prompt>,
    pin: Option<Pin>,
    pin_flash: String,
    locked: bool,
    failed: u32,
    wait_until: Option<Instant>,
    cfg: Settings,
    stats_view: Option<WebView>,
    worker: Option<WebView>, // невидимая страница, которая проверяет сервисы
    stats: Stats,
    status: StatusLog,
    pushed: u64, // какую версию статистики уже показали на странице
    next_status: Instant,
    last_manual: Option<Instant>,
    tray: Option<TrayIcon>,
    lock_item: Option<MenuItem>,
    hidden: bool, // окно спрятано в трей
    schedule_view: Option<WebView>,
    library_view: Option<WebView>,
    catalog_view: Option<WebView>,
    github_view: Option<WebView>,
    catalog: Option<String>,   // сохранённый каталог (JSON-текст)
    catalog_busy: bool,
    catalog_err: String,
    catalog_since: Option<Instant>,
    next_catalog: Instant,
    upd_busy: bool,
    upd_since: Option<Instant>,
    next_upd: Instant,
    upd_install_after: bool,
    exit_now: bool,
    tr_cache: Vec<translate::Tr>,
    tr_busy: bool,
    tr_pending: Vec<(String, String)>,
    last_used: HashMap<String, Instant>, // когда сайт последний раз был на виду
    tray_tip: RefCell<String>,
    favs: Vec<fav::Fav>,
    tasks: Vec<Task>,
    answers: Vec<Answer>,
    runs: Vec<Run>,
    next_run_id: u64,
    last_start: Option<Instant>,
    next_step: Instant,
    seen_view: u64, // до какого времени ответы на открытой странице считаются прочитанными
    frame: Option<WebView>,  // рамка окна (дизайн «Графит»): за неё окно растягивают
    topbar: Option<WebView>, // верхняя полоса с вкладками (дизайн «Графит»)
    last_max: Cell<Option<bool>>, // что последний раз сообщили полосе: окно развёрнуто или нет
    dialog: Option<Dialog>,       // идущий сейчас «Диалог ИИ»
}

/// «Диалог ИИ»: два ИИ из двух половин окна по очереди отвечают друг другу.
struct Dialog {
    left: String,
    right: String,
    topic: String,
    total: u32,   // сколько реплик нужно всего
    turn: u32,    // сколько реплик уже получено (чётные говорит левый ИИ, нечётные правый)
    stage: DStage,
    text: String, // что сейчас отправляем
    stage_at: Instant,
    poll_at: Instant,
    first_sig: Option<String>,
    last_sig: String,
    stable: u32,
    answer: String,
    log: Vec<(String, String)>, // (кто, что сказал)
}

#[derive(PartialEq, Clone, Copy)]
enum DStage {
    Send, // отправляем текст
    Wait, // ждём ответ
}

/// Задание, которое выполняется прямо сейчас в скрытом окне.
struct Run {
    id: u64,
    task: String,
    site: String,
    title: String,
    text: String,
    view: WebView,
    stage: Stage,
    stage_at: Instant, // когда началась текущая стадия
    waiting_at: Instant,
    tries: u32,
    polling: bool,
    first_sig: Option<String>,
    last_sig: String,
    stable: u32,
    answer: String,
}

#[derive(PartialEq, Clone, Copy)]
enum Stage {
    Loading, // сайт загружается
    Sending, // текст вставлен, ждём подтверждения
    Waiting, // ждём ответ ИИ
}

enum Content<'a> {
    Url(&'a str),
    Html(String),
}

/// Кто может слать сообщения программе из окна браузера.
enum Ipc<'a> {
    No,             // никто (переводчик)
    Page,           // своя страница: любые команды
    Site(&'a str),  // сайт ИИ: только «пользователь активен» и «отправил сообщение»
    Run(u64),       // скрытое окно задания: только ответы о ходе выполнения
}

/// Создаёт одно встроенное окно браузера.
fn make_view(
    window: &Window,
    ctx: &mut WebContext,
    content: Content,
    bounds: Rect,
    theme: WebTheme,
    ipc: Ipc,
    proxy: &EventLoopProxy<UserEvent>,
    visible: bool,
) -> Option<WebView> {
    let mut b = WebViewBuilder::new_with_web_context(ctx)
        .with_bounds(bounds)
        .with_visible(visible)
        .with_theme(theme);
    b = match content {
        Content::Url(u) => b.with_url(u),
        Content::Html(h) => b.with_html(h),
    };
    match ipc {
        Ipc::No => {}
        Ipc::Page => {
            let proxy = proxy.clone();
            b = b.with_ipc_handler(move |req: wry::http::Request<String>| {
                let _ = proxy.send_event(UserEvent::Msg(req.body().to_string()));
            });
        }
        Ipc::Run(run) => {
            let proxy = proxy.clone();
            b = b.with_ipc_handler(move |req: wry::http::Request<String>| {
                let body: String = req.body().chars().take(40_000).collect();
                let _ = proxy.send_event(UserEvent::Run(run, body));
            });
        }
        Ipc::Site(id) => {
            let proxy = proxy.clone();
            let id = id.to_string();
            b = b
                .with_initialization_script(SITE_JS)
                .with_ipc_handler(move |req: wry::http::Request<String>| {
                    let sent = req.body().as_str() == "s";
                    let _ = proxy.send_event(UserEvent::Site(id.clone(), sent));
                });
        }
    }
    b.build_as_child(window).ok()
}

fn main() {
    // Программа уже запущена? Тогда просто показываем её окно и выходим.
    if already_running() {
        return;
    }
    let start_hidden = std::env::args().any(|a| a == "--tray");

    // Скачанное обновление ставим сразу при запуске: подменяем программу и запускаем новую.
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("old"));
        if update::staged_version(&data_dir(), APP_VERSION).is_some()
            && update::swap(&exe, &update::staged_exe(&data_dir())).is_ok()
        {
            let _ = std::fs::remove_file(update::staged_note(&data_dir()));
            let _ = std::fs::remove_file(update::staged_exe(&data_dir()));
            relaunch(&exe, start_hidden);
            return;
        }
    }

    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    // Если программу перенесли в другую папку, автозапуск должен смотреть на новое место.
    if autostart_get() {
        autostart_set(true);
    }

    let cfg = Settings::load();
    let accounts = load_accounts();
    cleanup_profiles(&accounts);
    let (sites, next_custom) = build_sites(&accounts);
    let pin = Pin::load();
    let locked = pin.is_some();

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title(APP_NAME)
        .with_inner_size(WinSize::new(1280.0, 820.0))
        .with_min_inner_size(WinSize::new(760.0, 560.0))
        .with_theme(cfg.win_theme())
        .with_window_icon(Icon::from_rgba(ICON_RGBA.to_vec(), 64, 64).ok())
        .with_decorations(!cfg.graphite())
        .with_visible(false)
        .build(&event_loop)
        .expect("Не удалось создать окно");

    let (tray, lock_item) = match make_tray(&proxy, locked) {
        Some((t, l)) => (Some(t), Some(l)),
        None => (None, None),
    };
    // Без значка в трее прятать окно нельзя: его потом не найти.
    let hidden = start_hidden && tray.is_some();
    if !hidden {
        window.set_visible(true);
    }
    listen_instance(proxy.clone());

    // С какого сайта начать: последний открытый, если он не скрыт.
    let is_visible = |id: &str| sites.iter().any(|s| s.id == id && !cfg.hidden.contains(&s.id));
    let start = if is_visible(&cfg.last) {
        cfg.last.clone()
    } else {
        sites
            .iter()
            .find(|s| !cfg.hidden.contains(&s.id))
            .map(|s| s.id.clone())
            .unwrap_or_else(|| SETTINGS.into())
    };

    let timers = load_timers();
    let mut contexts = HashMap::new();
    contexts.insert(String::new(), WebContext::new(Some(dir.clone())));

    let dark = is_dark(&cfg, &window);
    let (fw, h) = window_size(&window);
    // Рамка создаётся первой, чтобы лежать под всеми остальными окнами и быть видной только по краям.
    let frame = make_view(
        &window,
        contexts.get_mut("").expect("context"),
        Content::Html(frame_html(dark)),
        rect(0.0, 0.0, fw, h),
        cfg.web_theme(),
        Ipc::Page,
        &proxy,
        cfg.graphite(),
    );
    let sidebar = make_view(
        &window,
        contexts.get_mut("").expect("context"),
        Content::Html(sidebar_html(&sites, &cfg, dark, &start, None, Panel::None, locked, &timers)),
        rect(0.0, 0.0, cfg.sidebar_width(), h),
        cfg.web_theme(),
        Ipc::Page,
        &proxy,
        !locked,
    )
    .expect("Не удалось создать панель. Проверьте, что установлен Microsoft Edge WebView2.");

    let mut app = App {
        window,
        proxy,
        contexts,
        sidebar,
        views: HashMap::new(),
        settings_view: None,
        settings_section: String::new(),
        translator: None,
        prompts_view: None,
        timers_view: None,
        timers,
        next_tick: Instant::now() + Duration::from_secs(5),
        ask_view: None,
        lock_view: None,
        panel: Panel::None,
        start: start.clone(),
        current: String::new(),
        split: None,
        sites,
        accounts,
        next_custom,
        prompts: load_prompts(),
        pin,
        pin_flash: String::new(),
        locked: false,
        failed: 0,
        wait_until: None,
        cfg,
        stats_view: None,
        worker: None,
        stats: Stats::load(&dir.join("stats.txt"), &days_ago(stats::KEEP_DAYS)),
        status: StatusLog::load(&dir.join("status_history.txt"), now_ms()),
        pushed: 0,
        next_status: Instant::now() + Duration::from_secs(8),
        last_manual: None,
        tray,
        lock_item,
        hidden,
        schedule_view: None,
        library_view: None,
        catalog_view: None,
        github_view: None,
        catalog: catalog::load(&dir.join("catalog.json")),
        catalog_busy: false,
        catalog_err: String::new(),
        catalog_since: None,
        next_catalog: Instant::now() + Duration::from_secs(90),
        upd_busy: false,
        upd_since: None,
        next_upd: Instant::now() + Duration::from_secs(120),
        upd_install_after: false,
        exit_now: false,
        tr_cache: translate::load(&dir.join("catalog_tr.txt")),
        tr_busy: false,
        tr_pending: Vec::new(),
        last_used: HashMap::new(),
        tray_tip: RefCell::new(String::new()),
        favs: fav::load(&data_dir().join("favorites.txt")),
        tasks: sched::load_tasks(&dir.join("schedule.txt")),
        answers: sched::load_answers(&dir.join("answers.txt")),
        runs: Vec::new(),
        next_run_id: 1,
        last_start: None,
        next_step: Instant::now(),
        seen_view: 0,
        frame,
        topbar: None,
        last_max: Cell::new(None),
        dialog: None,
    };
    app.ensure_topbar();
    app.worker = app.view("", Content::Html(WORKER_HTML.to_string()), rect(0.0, 0.0, 1.0, 1.0), Ipc::Page, false);
    if locked {
        app.lock();
    } else {
        app.show(&start);
    }

    event_loop.run(move |event, _, control_flow| {
        // Раз в полминуты: таймеры, статистика, проверка сервисов.
        if Instant::now() >= app.next_tick {
            app.tick();
        }
        if (!app.runs.is_empty() || app.dialog.is_some()) && Instant::now() >= app.next_step {
            app.step_runs();
            app.step_dialog();
        }
        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    if app.cfg.tray && app.tray.is_some() {
                        app.hide_to_tray();
                    } else {
                        app.quit();
                        *control_flow = ControlFlow::Exit;
                    }
                }
                WindowEvent::Resized(_) => app.update_views(),
                WindowEvent::ThemeChanged(_) => {
                    if app.cfg.theme == "auto" {
                        app.apply_theme();
                    }
                }
                _ => {}
            },
            Event::UserEvent(UserEvent::Msg(msg)) => app.handle(&msg),
            Event::UserEvent(UserEvent::Site(id, sent)) => app.site_event(&id, sent),
            Event::UserEvent(UserEvent::Run(id, body)) => app.run_event(id, &body),
            Event::UserEvent(UserEvent::Dlg(turn, json)) => app.dialog_poll(turn, &json),
            Event::UserEvent(UserEvent::Show) => app.show_window(),
            Event::UserEvent(UserEvent::Menu(id)) => {
                if id == "quit" {
                    app.quit();
                    *control_flow = ControlFlow::Exit;
                } else {
                    app.menu(&id);
                }
            }
            _ => {}
        }
        if app.exit_now {
            app.quit();
            *control_flow = ControlFlow::Exit;
        }
        // Просыпаемся раз в полминуты, чтобы проверить таймеры лимитов.
        if !matches!(*control_flow, ControlFlow::Exit) {
            let mut wake = app.next_tick;
            if !app.runs.is_empty() || app.dialog.is_some() {
                wake = wake.min(app.next_step);
            }
            *control_flow = ControlFlow::WaitUntil(wake);
        }
    });
}

impl App {
    // ---------- Сообщения от своих страниц ----------

    fn handle(&mut self, msg: &str) {
        // Результат проверки сервисов приходит и во время блокировки.
        if let Some(rest) = msg.strip_prefix("checked:") {
            self.status_result(rest);
            return;
        }
        if let Some(rest) = msg.strip_prefix("upd:") {
            match rest {
                "check" => self.upd_check(true),
                "dl:ok" => self.upd_downloaded(true),
                "dl:fail" => self.upd_downloaded(false),
                "install" => self.install_update(),
                "getnow" => self.upd_download(true),
                _ => self.upd_result(rest),
            }
            return;
        }
        if let Some(rest) = msg.strip_prefix("tr:done\n") {
            self.tr_done(rest);
            return;
        }
        if let Some(rest) = msg.strip_prefix("catalog:ok:") {
            self.catalog_ok(rest);
            return;
        }
        if let Some(rest) = msg.strip_prefix("catalog:err:") {
            self.catalog_fail(rest);
            return;
        }
        // Кнопки своей рамки окна работают и при блокировке.
        if let Some(cmd) = msg.strip_prefix("win:") {
            self.win_msg(cmd);
            return;
        }
        // Пока программа заблокирована, принимается только ввод PIN-кода.
        if self.locked {
            if let Some(code) = msg.strip_prefix("unlock:") {
                self.try_unlock(code);
            }
            return;
        }

        if msg == "reload" {
            for id in [Some(&self.current), self.split.as_ref()].into_iter().flatten() {
                if let Some(v) = self.views.get(id) {
                    let _ = v.reload();
                }
            }
        } else if msg == "lock" {
            self.lock();
        } else if msg == "stats" {
            self.show(STATS);
        } else if msg == "schedule" {
            self.show(SCHEDULE);
        } else if msg == "library" {
            self.show(LIBRARY);
        } else if msg == "catalog" {
            self.show(CATALOG);
        } else if let Some(rest) = msg.strip_prefix("tr:req\n") {
            self.tr_request(rest);
        } else if msg == "github" {
            self.github_button();
        } else if msg == "catalog:refresh" {
            self.catalog_refresh();
        } else if let Some(url) = msg.strip_prefix("gh:") {
            self.github_open(url);
        } else if let Some(url) = msg.strip_prefix("ext:") {
            open_ext(url);
        } else if msg == "favadd" {
            self.fav_add();
        } else if let Some(rest) = msg.strip_prefix("favtext:") {
            self.fav_save(rest);
        } else if let Some(rest) = msg.strip_prefix("fav:") {
            self.fav_msg(rest);
        } else if let Some(rest) = msg.strip_prefix("sched:") {
            self.sched_msg(rest);
        } else if let Some(rest) = msg.strip_prefix("ans:") {
            self.ans_msg(rest);
        } else if msg == "status:check" {
            // Не чаще раза в 20 секунд, даже если нажимать кнопку много раз.
            if self.last_manual.map_or(true, |t| t.elapsed() > Duration::from_secs(20)) {
                self.last_manual = Some(Instant::now());
                self.run_checks();
            } else {
                self.push_stats(true);
            }
        } else if let Some(rest) = msg.strip_prefix("dlg:start\n") {
            self.dialog_start(rest);
        } else if msg == "dlg:stop" {
            self.dialog_end("Диалог остановлен.", true);
        } else if let Some(rest) = msg.strip_prefix("carry:") {
            if let Some((target, json)) = rest.split_once('\n') {
                if json.trim().len() > 2 && json.trim().starts_with('"') {
                    self.insert_json(target, json, false);
                }
            }
        } else if msg == "split:off" {
            self.set_split(None);
        } else if msg == "panel:translator" {
            self.toggle_panel(Panel::Translator);
        } else if msg == "panel:prompts" {
            self.toggle_panel(Panel::Prompts);
        } else if msg == "panel:timers" {
            self.toggle_panel(Panel::Timers);
        } else if let Some(rest) = msg.strip_prefix("timer:") {
            self.timer_msg(rest);
        } else if let Some(rest) = msg.strip_prefix("detected:") {
            if let Some((id, json)) = rest.split_once('\n') {
                self.timer_detected(id, json);
            }
        } else if let Some(sec) = msg.strip_prefix("settings:") {
            self.settings_section = clean_section(sec);
            self.show(SETTINGS);
        } else if let Some(id) = msg.strip_prefix("open:") {
            self.show(id);
        } else if let Some(id) = msg.strip_prefix("right:") {
            self.set_split(Some(id.to_string()));
        } else if let Some(dir) = msg.strip_prefix("bridge:") {
            self.bridge(dir);
        } else if let Some(rest) = msg.strip_prefix("insert:") {
            if let Some((target, json)) = rest.split_once('\n') {
                self.insert_json(target, json, false);
            }
        } else if let Some(rest) = msg.strip_prefix("ask:") {
            if let Some((go, text)) = rest.split_once('\n') {
                self.ask_both(text, go == "1");
            }
        } else if let Some(kv) = msg.strip_prefix("set:") {
            if let Some((k, v)) = kv.split_once('=') {
                self.set(k, v);
            }
        } else if let Some(id) = msg.strip_prefix("toggle:") {
            self.toggle_site(id);
        } else if let Some(rest) = msg.strip_prefix("add:") {
            if let Some((n, u)) = rest.split_once('\n') {
                self.add_site(n.trim(), u.trim());
            }
        } else if let Some(base) = msg.strip_prefix("acc:ask\n") {
            let name = BUILTIN.iter().find(|b| b.0 == base).map(|b| b.1).unwrap_or("");
            if !name.is_empty()
                && self.confirm(&format!(
                    "Добавить второй аккаунт «{name}»?\n\nОн появится отдельной иконкой со своим входом. Ваш аккаунт останется как есть."
                ))
            {
                self.add_account(base, "");
            }
        } else if let Some(rest) = msg.strip_prefix("acc:add\n") {
            let (base, name) = rest.split_once('\n').unwrap_or((rest, ""));
            self.add_account(base.trim(), name.trim());
        } else if let Some(id) = msg.strip_prefix("remove:") {
            self.remove(id);
        } else if let Some(rest) = msg.strip_prefix("pin:set\n") {
            let (cur, new) = rest.split_once('\n').unwrap_or(("", rest));
            self.pin_set(cur.trim(), new.trim());
        } else if let Some(cur) = msg.strip_prefix("pin:off\n") {
            self.pin_off(cur.trim());
        } else if let Some(rest) = msg.strip_prefix("pset:") {
            self.save_prompt(rest);
        } else if let Some(i) = msg.strip_prefix("pdel:") {
            if let Ok(i) = i.parse::<usize>() {
                let title = self.prompts.get(i).map(|p| p.title.clone());
                if title.is_some_and(|t| self.confirm(&format!("Удалить промт «{t}»?"))) {
                    self.prompts.remove(i);
                    save_prompts(&self.prompts);
                    self.refresh_prompts();
                }
            }
        } else if let Some(rest) = msg.strip_prefix("pins:") {
            self.insert_prompt(rest);
        }
    }

    /// Создаёт окно браузера с нужной папкой входа.
    fn view(&mut self, profile: &str, content: Content, bounds: Rect, ipc: Ipc, visible: bool) -> Option<WebView> {
        let theme = self.cfg.web_theme();
        let ctx = self
            .contexts
            .entry(profile.to_string())
            .or_insert_with(|| WebContext::new(Some(profile_dir(profile))));
        make_view(&self.window, ctx, content, bounds, theme, ipc, &self.proxy, visible)
    }

    // ---------- Окна-вопросы Windows (поверх всей программы) ----------

    fn confirm(&self, text: &str) -> bool {
        let answer = MessageDialog::new()
            .set_level(MessageLevel::Info)
            .set_title(APP_NAME)
            .set_description(text)
            .set_buttons(MessageButtons::YesNo)
            .set_parent(&self.window)
            .show();
        matches!(answer, MessageDialogResult::Yes)
    }

    fn info(&self, text: &str) {
        let _ = MessageDialog::new()
            .set_level(MessageLevel::Warning)
            .set_title(APP_NAME)
            .set_description(text)
            .set_buttons(MessageButtons::Ok)
            .set_parent(&self.window)
            .show();
    }

    // ---------- Показ сайта или настроек ----------

    fn show(&mut self, id: &str) {
        if id == SETTINGS {
            if let Some(v) = &self.settings_view {
                let _ = v.evaluate_script(&format!("goTo('{}')", self.settings_section));
            } else {
                let html = self.settings_page();
                let r = self.main_rect();
                self.settings_view = self.view("", Content::Html(html), r, Ipc::Page, false);
            }
            self.current = SETTINGS.into();
            self.update_views();
            self.update_title();
            return;
        }
        if id == SCHEDULE {
            self.seen_view = self.cfg.ans_seen;
            if let Some(v) = &self.schedule_view {
                let _ = v.evaluate_script(&format!("update({})", self.sched_json()));
            } else {
                let dark = is_dark(&self.cfg, &self.window);
                let html = schedule_html(&self.sched_json(), dark, self.cfg.accent_hex());
                let r = self.main_rect();
                self.schedule_view = self.view("", Content::Html(html), r, Ipc::Page, false);
            }
            self.mark_seen();
            self.current = SCHEDULE.into();
            self.update_views();
            self.update_title();
            return;
        }
        if id == LIBRARY {
            if let Some(v) = &self.library_view {
                let _ = v.evaluate_script(&format!("update({})", self.lib_json()));
            } else {
                let dark = is_dark(&self.cfg, &self.window);
                let html = library_html(&self.lib_json(), dark, self.cfg.accent_hex());
                let r = self.main_rect();
                self.library_view = self.view("", Content::Html(html), r, Ipc::Page, false);
            }
            self.current = LIBRARY.into();
            self.update_views();
            self.update_title();
            return;
        }
        if id == GITHUB {
            if self.github_view.is_none() {
                let url = if update::repo_ok(&self.cfg.repo) {
                    update::repo_url(&self.cfg.repo)
                } else {
                    "https://github.com".to_string()
                };
                let r = self.main_rect();
                self.github_view = self.view("github", Content::Url(&url), r, Ipc::No, false);
                if let Some(v) = &self.github_view {
                    let _ = v.zoom(self.cfg.zoom as f64 / 100.0);
                }
            }
            self.current = GITHUB.into();
            self.update_views();
            self.update_title();
            self.refresh_sidebar();
            return;
        }
        if id == CATALOG {
            if let Some(v) = &self.catalog_view {
                let _ = v.evaluate_script(&format!("update({})", self.catalog_json()));
            } else {
                let dark = is_dark(&self.cfg, &self.window);
                let html = catalog_html(&self.catalog_json(), dark, self.cfg.accent_hex());
                let r = self.main_rect();
                self.catalog_view = self.view("", Content::Html(html), r, Ipc::Page, false);
            }
            self.current = CATALOG.into();
            self.update_views();
            self.update_title();
            if catalog::stale(self.catalog.as_deref(), now_ms()) {
                self.catalog_refresh();
            }
            return;
        }
        if id == STATS {
            if self.stats_view.is_some() {
                self.push_stats(true);
            } else {
                let dark = is_dark(&self.cfg, &self.window);
                let html = stats_html(&self.stats_json(), dark, self.cfg.accent_hex());
                let r = self.main_rect();
                self.stats_view = self.view("", Content::Html(html), r, Ipc::Page, false);
                self.pushed = self.stats.version;
            }
            self.current = STATS.into();
            self.update_views();
            self.update_title();
            return;
        }

        if !self.ensure_view(id) {
            return;
        }
        // Если сайт уже открыт справа — половины меняются местами.
        let mut swapped = false;
        if self.split.as_deref() == Some(id) {
            self.split = if !is_page(&self.current) && !self.current.is_empty() {
                Some(self.current.clone())
            } else {
                None
            };
            swapped = true;
        }
        self.current = id.to_string();
        if self.cfg.last != id {
            self.cfg.last = id.to_string();
            self.cfg.save();
        }
        self.update_views();
        self.update_title();
        if swapped || self.split.is_some() {
            self.refresh_sidebar();
        }
        if swapped {
            self.refresh_prompts();
        }
    }

    /// Создаёт окно сайта, если его ещё нет. Сайт дальше живёт,
    /// поэтому переписка не пропадает при переключении.
    fn ensure_view(&mut self, id: &str) -> bool {
        if self.views.contains_key(id) {
            return true;
        }
        let Some((url, profile)) = self
            .sites
            .iter()
            .find(|s| s.id == id)
            .map(|s| (s.url.clone(), s.profile.clone()))
        else {
            return false;
        };
        let r = self.main_rect();
        match self.view(&profile, Content::Url(&url), r, Ipc::Site(id), false) {
            Some(v) => {
                let _ = v.zoom(self.cfg.zoom as f64 / 100.0);
                self.views.insert(id.to_string(), v);
                self.last_used.insert(id.to_string(), Instant::now());
                true
            }
            None => false,
        }
    }

    fn site_name(&self, id: &str) -> String {
        self.sites
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.name.clone())
            .unwrap_or_default()
    }

    fn update_title(&self) {
        let title = if self.locked {
            format!("{APP_NAME} — заблокировано")
        } else if self.current == SETTINGS {
            format!("{APP_NAME} — Настройки")
        } else if self.current == STATS {
            format!("{APP_NAME} — Статистика")
        } else if self.current == SCHEDULE {
            format!("{APP_NAME} — Расписание")
        } else if self.current == LIBRARY {
            format!("{APP_NAME} — Избранное")
        } else if self.current == CATALOG {
            format!("{APP_NAME} — Каталог")
        } else if self.current == GITHUB {
            format!("{APP_NAME} — GitHub")
        } else if let Some(r) = &self.split {
            format!("{APP_NAME} — {} | {}", self.site_name(&self.current), self.site_name(r))
        } else {
            format!("{APP_NAME} — {}", self.site_name(&self.current))
        };
        self.window.set_title(&title);
    }

    // ---------- Блокировка PIN-кодом ----------

    fn lock(&mut self) {
        let Some(len) = self.pin.as_ref().map(|p| p.len) else {
            return;
        };
        self.dialog_end("Диалог остановлен: программа заблокирована.", true);
        self.locked = true;
        self.stats.pause();
        let dark = is_dark(&self.cfg, &self.window);
        let html = lock_html(len, dark, self.cfg.accent_hex(), self.graphite(), self.maximized());
        let (ix, iy, iw, ih) = self.inner();
        if self.lock_view.is_none() {
            self.lock_view = self.view("", Content::Html(html), rect(ix, iy, iw, ih), Ipc::Page, true);
        } else if let Some(v) = &self.lock_view {
            let _ = v.load_html(&html);
        }
        self.update_views();
        self.update_title();
        if let Some(v) = &self.lock_view {
            let _ = v.focus();
        }
    }

    fn try_unlock(&mut self, code: &str) {
        if let Some(until) = self.wait_until {
            let now = Instant::now();
            if now < until {
                let secs = (until - now).as_secs() + 1;
                self.lock_eval(&format!("wrong({secs})"));
                return;
            }
            self.wait_until = None;
        }
        let ok = self.pin.as_ref().map(|p| p.check(code)).unwrap_or(true);
        if !ok {
            self.failed += 1;
            let mut wait = 0;
            if self.failed >= MAX_TRIES {
                self.failed = 0;
                wait = WAIT_SECS;
                self.wait_until = Some(Instant::now() + Duration::from_secs(WAIT_SECS));
            }
            self.lock_eval(&format!("wrong({wait})"));
            return;
        }
        self.locked = false;
        self.failed = 0;
        self.lock_view = None; // закрывает экран блокировки
        if self.current.is_empty() {
            let start = self.start.clone();
            self.show(&start);
        } else {
            self.update_views();
            self.update_title();
        }
    }

    /// Перерисовывает экран блокировки (например, после смены дизайна).
    fn lock_refresh(&self) {
        if let (Some(v), Some(p)) = (&self.lock_view, &self.pin) {
            let dark = is_dark(&self.cfg, &self.window);
            let _ = v.load_html(&lock_html(p.len, dark, self.cfg.accent_hex(), self.graphite(), self.maximized()));
        }
    }

    fn lock_eval(&self, js: &str) {
        if let Some(v) = &self.lock_view {
            let _ = v.evaluate_script(js);
        }
    }

    fn pin_set(&mut self, cur: &str, new: &str) {
        if let Some(p) = &self.pin {
            if !p.check(cur) {
                return self.pin_msg("Текущий PIN-код неверный.");
            }
        }
        if !valid_pin(new) {
            return self.pin_msg("PIN-код должен состоять из 4–8 цифр.");
        }
        let p = Pin::new(new);
        Pin::save(Some(&p));
        self.pin = Some(p);
        self.pin_saved("PIN-код сохранён. Теперь он будет спрашиваться при запуске.");
    }

    fn pin_off(&mut self, cur: &str) {
        let Some(p) = &self.pin else { return };
        if !p.check(cur) {
            return self.pin_msg("Текущий PIN-код неверный.");
        }
        Pin::save(None);
        self.pin = None;
        self.pin_saved("PIN-код убран.");
    }

    fn pin_msg(&self, text: &str) {
        if let Some(v) = &self.settings_view {
            let _ = v.evaluate_script(&format!("pinResult(false,{})", js_str(text)));
        }
    }

    fn pin_saved(&mut self, text: &str) {
        self.pin_flash = text.to_string();
        self.settings_section = "security".into();
        self.refresh_settings();
        self.pin_flash.clear();
        self.refresh_sidebar();
        if let Some(item) = &self.lock_item {
            item.set_enabled(self.pin.is_some());
        }
    }

    // ---------- Два ИИ рядом ----------

    fn set_split(&mut self, id: Option<String>) {
        if self.dialog.is_some() && id.as_deref() != self.dialog.as_ref().map(|d| d.right.as_str()) {
            self.dialog_end("Диалог остановлен: второй ИИ закрыт.", true);
        }
        if let Some(r) = &id {
            if *r == self.current || !self.ensure_view(r) {
                return;
            }
            if self.ask_view.is_none() {
                let html = self.ask_page();
                let r = self.ask_rect();
                self.ask_view = self.view("", Content::Html(html), r, Ipc::Page, false);
            }
        }
        self.split = id;
        self.update_views();
        self.update_title();
        self.refresh_sidebar();
        self.refresh_prompts();
    }

    /// Мост: берёт выделенный текст (или последний ответ) в одной половине
    /// и вставляет его в поле ввода другой половины.
    fn bridge(&self, dir: &str) {
        let Some(right) = self.split.clone() else { return };
        if is_page(&self.current) {
            return;
        }
        let (from, to) = match dir {
            "LR" => (self.current.clone(), right),
            "RL" => (right, self.current.clone()),
            _ => return,
        };
        let Some(src) = self.views.get(&from) else { return };
        let proxy = self.proxy.clone();
        let _ = src.evaluate_script_with_callback(GET_TEXT_JS, move |json| {
            let _ = proxy.send_event(UserEvent::Msg(format!("insert:{to}\n{json}")));
        });
    }

    /// Один вопрос сразу в обе половины.
    fn ask_both(&self, text: &str, go: bool) {
        if text.trim().is_empty() || is_page(&self.current) {
            return;
        }
        let json = js_str(text);
        for id in [Some(&self.current), self.split.as_ref()].into_iter().flatten() {
            self.insert_json(id, &json, go);
        }
    }

    /// Вставляет текст (уже в виде строки JavaScript) в поле ввода сайта.
    /// Если go = true, ещё и пробует нажать «Отправить».
    fn insert_json(&self, target: &str, json: &str, go: bool) {
        let json = json.trim();
        if !json.starts_with('"') || json == "\"\"" {
            self.info("Не нашёл текст. Выделите мышкой ответ, который нужно переслать, и нажмите стрелку ещё раз.");
            return;
        }
        if let Some(v) = self.views.get(target) {
            let _ = v.focus();
            let js = INSERT_JS
                .replace("__GO__", if go { "true" } else { "false" })
                .replace("__TEXT__", json);
            let _ = v.evaluate_script(&js);
        }
    }

    // ---------- Боковая панель справа: переводчик или промты ----------

    fn toggle_panel(&mut self, p: Panel) {
        self.panel = if self.panel == p { Panel::None } else { p };
        let r = self.panel_rect();
        match self.panel {
            Panel::Translator if self.translator.is_none() => {
                let url = self.cfg.translator_url();
                self.translator = self.view("", Content::Url(url), r, Ipc::No, false);
                if let Some(t) = &self.translator {
                    let _ = t.zoom(self.cfg.zoom as f64 / 100.0);
                }
            }
            Panel::Timers if self.timers_view.is_none() => {
                let html = self.timers_page();
                self.timers_view = self.view("", Content::Html(html), r, Ipc::Page, false);
            }
            Panel::Prompts if self.prompts_view.is_none() => {
                let html = self.prompts_page();
                self.prompts_view = self.view("", Content::Html(html), r, Ipc::Page, false);
            }
            _ => {}
        }
        self.update_views();
        self.refresh_sidebar();
    }

    fn save_prompt(&mut self, rest: &str) {
        let mut parts = rest.splitn(3, '\n');
        let (Some(idx), Some(title), Some(text)) = (parts.next(), parts.next(), parts.next()) else {
            return;
        };
        if text.trim().is_empty() {
            return;
        }
        let mut title = title.trim().to_string();
        if title.is_empty() {
            title = text.trim().chars().take(30).collect();
        }
        let p = Prompt { title, text: text.to_string() };
        match idx.parse::<usize>() {
            Ok(i) if i < self.prompts.len() => self.prompts[i] = p,
            _ => self.prompts.push(p),
        }
        save_prompts(&self.prompts);
        self.refresh_prompts();
    }

    fn insert_prompt(&self, rest: &str) {
        let Some((i, side)) = rest.split_once(':') else { return };
        let Some(p) = i.parse::<usize>().ok().and_then(|i| self.prompts.get(i)) else {
            return;
        };
        let target = if side == "R" { self.split.clone() } else { Some(self.current.clone()) };
        match target.filter(|t| !is_page(t) && self.views.contains_key(t)) {
            Some(t) => self.insert_json(&t, &js_str(&p.text), false),
            None => {
                self.info("Сначала откройте сайт ИИ.");
            }
        }
    }

    // ---------- Размеры и видимость ----------

    fn size(&self) -> (f64, f64) {
        window_size(&self.window)
    }

    /// Дизайн «Графит» (вкладки сверху, своя рамка)?
    fn graphite(&self) -> bool {
        self.cfg.graphite()
    }

    /// Окно развёрнуто на весь экран?
    fn maximized(&self) -> bool {
        self.window.is_maximized()
    }

    /// Толщина рамки по краям. У развёрнутого окна рамки нет.
    fn edge(&self) -> f64 {
        if self.graphite() && !self.maximized() { EDGE } else { 0.0 }
    }

    /// Всё, что внутри рамки: (x, y, ширина, высота).
    fn inner(&self) -> (f64, f64, f64, f64) {
        let (w, h) = self.size();
        let e = self.edge();
        (e, e, w - 2.0 * e, h - 2.0 * e)
    }

    /// Ширина панели слева (в дизайне «Графит» её нет) и высота полосы сверху (в классическом нет).
    fn side_w(&self) -> f64 {
        if self.graphite() { 0.0 } else { self.cfg.sidebar_width() }
    }

    fn top_h(&self) -> f64 {
        if self.graphite() { TOP_H } else { 0.0 }
    }

    fn panel_width(&self) -> f64 {
        let (_, _, w, _) = self.inner();
        let free = w - self.side_w();
        match self.panel {
            Panel::None => 0.0,
            Panel::Translator => 420f64.min(free * 0.45),
            Panel::Prompts => 340f64.min(free * 0.4),
            Panel::Timers => 360f64.min(free * 0.42),
        }
    }

    /// Область для сайтов: между левой панелью и правой, под верхней полосой: (x, y, ширина, высота).
    fn main_area(&self) -> (f64, f64, f64, f64) {
        let (ix, iy, iw, ih) = self.inner();
        let top = self.top_h();
        (ix + self.side_w(), iy + top, iw - self.side_w() - self.panel_width(), ih - top)
    }

    fn main_rect(&self) -> Rect {
        let (x, y, w, h) = self.main_area();
        rect(x, y, w, h)
    }

    fn left_rect(&self) -> Rect {
        let (x, y, w, h) = self.main_area();
        if self.split.is_some() {
            rect(x, y, (w / 2.0).floor(), h - ASK_BAR_H)
        } else {
            rect(x, y, w, h)
        }
    }

    fn right_rect(&self) -> Rect {
        let (x, y, w, h) = self.main_area();
        let half = (w / 2.0).floor();
        rect(x + half, y, w - half, h - ASK_BAR_H)
    }

    fn ask_rect(&self) -> Rect {
        let (x, y, w, h) = self.main_area();
        rect(x, y + h - ASK_BAR_H, w, ASK_BAR_H)
    }

    fn panel_rect(&self) -> Rect {
        let (ix, iy, iw, ih) = self.inner();
        let pw = self.panel_width();
        let top = self.top_h();
        rect(ix + iw - pw, iy + top, pw, ih - top)
    }

    /// Расставляет все окна по местам и показывает только нужные.
    fn update_views(&self) {
        let (w, h) = self.size();
        let (ix, iy, iw, ih) = self.inner();

        // Рамка видна только по краям, и только в дизайне «Графит» у неразвёрнутого окна.
        if let Some(f) = &self.frame {
            place(f, (self.graphite() && !self.maximized()).then(|| rect(0.0, 0.0, w, h)));
        }
        // Полосе сообщаем, развёрнуто ли окно (значок кнопки меняется).
        let max = self.maximized();
        if self.last_max.get() != Some(max) {
            self.last_max.set(Some(max));
            for v in [&self.topbar, &self.lock_view].into_iter().flatten() {
                let _ = v.evaluate_script(&format!("setMax({max})"));
            }
        }

        if self.locked {
            let _ = self.sidebar.set_visible(false);
            if let Some(v) = &self.topbar {
                let _ = v.set_visible(false);
            }
            for v in self.views.values() {
                let _ = v.set_visible(false);
            }
            for v in [
                &self.settings_view,
                &self.stats_view,
                &self.schedule_view,
                &self.library_view,
                &self.catalog_view,
                &self.github_view,
                &self.translator,
                &self.prompts_view,
                &self.ask_view,
                &self.timers_view,
            ]
            .into_iter()
            .flatten()
            {
                let _ = v.set_visible(false);
            }
            if let Some(v) = &self.lock_view {
                place(v, Some(rect(ix, iy, iw, ih)));
            }
            return;
        }

        if self.graphite() {
            place(&self.sidebar, None);
            if let Some(v) = &self.topbar {
                place(v, Some(rect(ix, iy, iw, TOP_H)));
            }
        } else {
            if let Some(v) = &self.topbar {
                place(v, None);
            }
            place(&self.sidebar, Some(rect(0.0, 0.0, self.cfg.sidebar_width(), h)));
        }

        let in_page = is_page(&self.current);
        for (id, v) in &self.views {
            if !in_page && *id == self.current {
                place(v, Some(self.left_rect()));
            } else if !in_page && self.split.as_deref() == Some(id.as_str()) {
                place(v, Some(self.right_rect()));
            } else {
                place(v, None);
            }
        }
        if let Some(v) = &self.settings_view {
            place(v, (self.current == SETTINGS).then(|| self.main_rect()));
        }
        if let Some(v) = &self.stats_view {
            place(v, (self.current == STATS).then(|| self.main_rect()));
        }
        if let Some(v) = &self.schedule_view {
            place(v, (self.current == SCHEDULE).then(|| self.main_rect()));
        }
        if let Some(v) = &self.library_view {
            place(v, (self.current == LIBRARY).then(|| self.main_rect()));
        }
        if let Some(v) = &self.catalog_view {
            place(v, (self.current == CATALOG).then(|| self.main_rect()));
        }
        if let Some(v) = &self.github_view {
            place(v, (self.current == GITHUB).then(|| self.main_rect()));
        }
        if let Some(v) = &self.ask_view {
            place(v, (self.split.is_some() && !in_page).then(|| self.ask_rect()));
        }
        if let Some(v) = &self.translator {
            place(v, (self.panel == Panel::Translator).then(|| self.panel_rect()));
        }
        if let Some(v) = &self.prompts_view {
            place(v, (self.panel == Panel::Prompts).then(|| self.panel_rect()));
        }
        if let Some(v) = &self.timers_view {
            place(v, (self.panel == Panel::Timers).then(|| self.panel_rect()));
        }
    }

    // ---------- Своя рамка окна (дизайн «Графит») ----------

    /// Создаёт верхнюю полосу с вкладками, если она нужна и ещё не создана.
    fn ensure_topbar(&mut self) {
        if !self.graphite() || self.topbar.is_some() {
            return;
        }
        let html = self.topbar_page();
        let (ix, iy, iw, _) = self.inner();
        let visible = !self.locked;
        self.topbar = self.view("", Content::Html(html), rect(ix, iy, iw, TOP_H), Ipc::Page, visible);
        self.last_max.set(None);
    }

    fn topbar_page(&self) -> String {
        let dark = is_dark(&self.cfg, &self.window);
        topbar_html(
            &self.sites,
            &self.cfg,
            dark,
            &self.current,
            self.split.as_deref(),
            self.panel,
            self.pin.is_some(),
            &self.timers,
            self.maximized(),
        )
    }

    /// Команды от кнопок окна: свернуть, развернуть, закрыть, двигать и растягивать.
    fn win_msg(&mut self, cmd: &str) {
        match cmd {
            "min" => self.window.set_minimized(true),
            "max" => {
                if self.graphite() {
                    self.window.set_maximized(!self.window.is_maximized());
                }
            }
            "drag" => {
                if self.graphite() && !self.maximized() {
                    let _ = self.window.drag_window();
                }
            }
            "close" => {
                if self.cfg.tray && self.tray.is_some() {
                    self.hide_to_tray();
                } else {
                    let _ = self.proxy.send_event(UserEvent::Menu("quit".into()));
                }
            }
            _ => {
                if let Some(d) = cmd.strip_prefix("rz:") {
                    let dir = match d {
                        "N" => ResizeDirection::North,
                        "S" => ResizeDirection::South,
                        "E" => ResizeDirection::East,
                        "W" => ResizeDirection::West,
                        "NE" => ResizeDirection::NorthEast,
                        "NW" => ResizeDirection::NorthWest,
                        "SE" => ResizeDirection::SouthEast,
                        "SW" => ResizeDirection::SouthWest,
                        _ => return,
                    };
                    if self.graphite() && !self.maximized() {
                        let _ = self.window.drag_resize_window(dir);
                    }
                }
            }
        }
    }

    /// Переключение между дизайном «Графит» и классическим видом.
    fn apply_design(&mut self) {
        let g = self.graphite();
        self.window.set_decorations(!g);
        if g {
            self.ensure_topbar();
        }
        self.last_max.set(None);
        self.refresh_sidebar();
        if self.locked {
            self.lock_refresh();
        }
        self.update_views();
    }

    // ---------- Изменение настроек ----------

    fn set(&mut self, key: &str, val: &str) {
        if key == "autostart" {
            if !autostart_set(val == "1") {
                self.info("Не получилось изменить автозапуск Windows.");
                self.refresh_settings();
            }
            return;
        }
        if key == "repo" {
            let r = update::repo_norm(val);
            if !r.is_empty() && !update::repo_ok(&r) {
                self.cfg.upd_status = "Адрес должен быть вида владелец/название, например ivan/ai-hub.".into();
                return;
            }
            if r != self.cfg.repo {
                self.cfg.repo = r;
                self.cfg.upd_ver.clear();
                self.cfg.upd_url.clear();
                self.cfg.upd_dot = false;
                self.cfg.upd_status.clear();
                self.cfg.save();
                self.refresh_sidebar();
            }
            return;
        }
        if key == "hidden" || key == "last" || key == "tray_told" || key == "ans_seen" || key == "upd_told" || !self.cfg.apply(key, val) {
            return;
        }
        self.cfg.save();
        match key {
            "theme" => self.apply_theme(),
            "accent" => {
                self.refresh_sidebar();
                self.refresh_prompts();
                self.refresh_ask();
                self.refresh_timers();
                if let Some(v) = &self.schedule_view {
                    let _ = v.evaluate_script(&format!(
                        "document.documentElement.style.setProperty('--accent','{}')",
                        self.cfg.accent_hex()
                    ));
                }
                if let Some(v) = &self.stats_view {
                    let _ = v.evaluate_script(&format!(
                        "document.documentElement.style.setProperty('--accent','{}');update({})",
                        self.cfg.accent_hex(),
                        self.stats_json()
                    ));
                }
            }
            "labels" => {
                self.refresh_sidebar();
                self.update_views();
            }
            "design" => self.apply_design(),
            "zoom" => {
                let z = self.cfg.zoom as f64 / 100.0;
                for v in self.views.values() {
                    let _ = v.zoom(z);
                }
                if let Some(t) = &self.translator {
                    let _ = t.zoom(z);
                }
            }
            "translator" => {
                if let Some(t) = &self.translator {
                    let _ = t.load_url(self.cfg.translator_url());
                }
            }
            _ => {}
        }
    }

    fn apply_theme(&self) {
        self.window.set_theme(self.cfg.win_theme());
        for v in self.views.values() {
            let _ = v.set_theme(self.cfg.web_theme());
        }
        if let Some(t) = &self.translator {
            let _ = t.set_theme(self.cfg.web_theme());
        }
        if let Some(g) = &self.github_view {
            let _ = g.set_theme(self.cfg.web_theme());
        }
        self.refresh_sidebar();
        let t = if is_dark(&self.cfg, &self.window) { "dark" } else { "light" };
        for v in [
            &self.frame,
            &self.settings_view,
            &self.stats_view,
            &self.schedule_view,
            &self.library_view,
            &self.catalog_view,
            &self.prompts_view,
            &self.ask_view,
            &self.lock_view,
            &self.timers_view,
        ]
        .into_iter()
        .flatten()
        {
            let _ = v.evaluate_script(&format!("setTheme('{t}')"));
        }
    }

    fn toggle_site(&mut self, id: &str) {
        if !BUILTIN.iter().any(|b| b.0 == id) {
            return;
        }
        if let Some(pos) = self.cfg.hidden.iter().position(|h| h == id) {
            self.cfg.hidden.remove(pos);
        } else {
            self.cfg.hidden.push(id.to_string());
        }
        self.cfg.save();
        self.refresh_sidebar();
    }

    // ---------- Свои сайты и вторые аккаунты ----------

    fn add_site(&mut self, name: &str, url: &str) {
        let url = normalize_url(url);
        if name.is_empty() || url.is_empty() {
            return;
        }
        let name = clean_name(name);
        self.sites.push(custom_site(self.next_custom, name, url));
        self.next_custom += 1;
        save_custom(&self.sites);
        self.refresh_sidebar();
        self.settings_section = "custom".into();
        self.refresh_settings();
    }

    fn add_account(&mut self, base: &str, name: &str) {
        let Some(&(_, base_name, base_url, group)) = BUILTIN.iter().find(|b| b.0 == base) else {
            return;
        };
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let id = format!("acc-{millis}");
        let count = self.sites.iter().filter(|s| s.base == base).count(); // сам сайт + его аккаунты
        let name = if name.is_empty() {
            format!("{base_name} {}", count + 1)
        } else {
            clean_name(name)
        };

        let site = Site {
            id: id.clone(),
            name: name.clone(),
            url: base_url.to_string(),
            group: group.to_string(),
            kind: Kind::Account,
            base: base.to_string(),
            profile: id.clone(),
            badge: String::new(),
        };
        // Ставим сразу после исходного сайта и его других аккаунтов.
        let pos = self
            .sites
            .iter()
            .rposition(|s| s.base == base)
            .map(|p| p + 1)
            .unwrap_or(self.sites.len());
        self.sites.insert(pos, site);
        self.accounts.push(Account { id: id.clone(), base: base.to_string(), name });
        save_accounts(&self.accounts);
        renumber(&mut self.sites);

        self.settings_section = "accounts".into();
        self.refresh_settings();
        self.show(&id); // сразу открываем, чтобы можно было войти
        self.refresh_sidebar();
    }

    /// Убирает свой сайт или второй аккаунт.
    fn remove(&mut self, id: &str) {
        let Some((kind, name)) = self.sites.iter().find(|s| s.id == id).map(|s| (s.kind, s.name.clone())) else {
            return;
        };
        let question = match kind {
            Kind::Builtin => return,
            Kind::Account => format!("Убрать аккаунт «{name}»?\n\nВход в него будет стёрт с этого компьютера."),
            Kind::Custom => format!("Убрать сайт «{name}» из списка?"),
        };
        if !self.confirm(&question) {
            return;
        }
        self.sites.retain(|s| s.id != id);
        self.views.remove(id); // закрывает сайт
        if kind == Kind::Account {
            self.accounts.retain(|a| a.id != id);
            save_accounts(&self.accounts);
            self.contexts.remove(id);
            if self.timers.remove(id).is_some() {
                save_timers(&self.timers);
                self.refresh_timers();
            }
            // Стираем вход. Если файлы ещё заняты, они удалятся при следующем запуске.
            let _ = std::fs::remove_dir_all(profile_dir(id));
            renumber(&mut self.sites);
        } else {
            save_custom(&self.sites);
        }

        if self.split.as_deref() == Some(id) {
            self.split = None;
        }
        if self.current == id {
            let next = self
                .sites
                .iter()
                .find(|s| !self.cfg.hidden.contains(&s.id) && Some(&s.id) != self.split.as_ref())
                .map(|s| s.id.clone())
                .unwrap_or_else(|| SETTINGS.into());
            self.show(&next);
        }
        self.update_views();
        self.update_title();
        self.refresh_sidebar();
        self.refresh_prompts();
        self.settings_section = if kind == Kind::Account { "accounts" } else { "custom" }.into();
        self.refresh_settings();
    }

    // ---------- Перерисовка своих страниц ----------

    fn refresh_sidebar(&self) {
        if self.graphite() {
            if let Some(v) = &self.topbar {
                let _ = v.load_html(&self.topbar_page());
                self.last_max.set(None);
            }
            return;
        }
        let dark = is_dark(&self.cfg, &self.window);
        let html = sidebar_html(
            &self.sites,
            &self.cfg,
            dark,
            &self.current,
            self.split.as_deref(),
            self.panel,
            self.pin.is_some(),
            &self.timers,
        );
        let _ = self.sidebar.load_html(&html);
    }

    fn refresh_timers(&self) {
        if let Some(v) = &self.timers_view {
            let _ = v.load_html(&self.timers_page());
        }
    }

    fn timers_page(&self) -> String {
        let dark = is_dark(&self.cfg, &self.window);
        timers_html(&self.sites, &self.timers, &self.cfg, dark)
    }

    // ---------- Таймеры лимитов ----------

    /// Срабатывает раз в полминуты: проверяет, не закончились ли таймеры,
    /// и ищет на страницах Claude и ChatGPT надпись о лимите.
    fn tick(&mut self) {
        self.next_tick = Instant::now() + Duration::from_secs(30);
        if Instant::now() >= self.next_status {
            self.run_checks();
        }
        if Instant::now() >= self.next_upd {
            self.next_upd = Instant::now() + Duration::from_secs(12 * 3600);
            self.upd_check(false);
        }
        if Instant::now() >= self.next_catalog {
            // Раз в несколько часов смотрим, не устарел ли каталог; если да — обновляем.
            self.next_catalog = Instant::now() + Duration::from_secs(6 * 3600);
            if catalog::stale(self.catalog.as_deref(), now_ms()) {
                self.catalog_refresh();
            }
        }
        self.check_schedule();
        self.stats.save(&data_dir().join("stats.txt"));
        if self.current == STATS && !self.hidden && !self.locked {
            self.push_stats(false);
        }
        self.update_tray_tip();
        self.sleep_sites();
        if self.locked {
            return;
        }
        let now = now_ms();

        let done: Vec<String> = self
            .timers
            .iter()
            .filter(|(_, until)| **until <= now)
            .map(|(id, _)| id.clone())
            .collect();
        if !done.is_empty() {
            for id in &done {
                self.timers.remove(id);
            }
            save_timers(&self.timers);
            self.refresh_sidebar();
            self.refresh_timers();
            let names: Vec<String> = done.iter().map(|id| self.site_name(id)).filter(|n| !n.is_empty()).collect();
            if !names.is_empty() {
                self.window.request_user_attention(Some(UserAttentionType::Informational));
                self.info(&format!(
                    "Лимит должен был сняться: {}.\n\nМожно продолжать! Если сайт всё ещё пишет про лимит, нажмите «Обновить» (⟳).",
                    names.join(", ")
                ));
            }
        }

        // Автоматический поиск: только там, где таймера ещё нет.
        for s in self.sites.iter().filter(|s| s.base == "claude" || s.base == "chatgpt") {
            if self.timers.contains_key(&s.id) {
                continue;
            }
            if let Some(v) = self.views.get(&s.id) {
                let proxy = self.proxy.clone();
                let id = s.id.clone();
                let _ = v.evaluate_script_with_callback(DETECT_JS, move |json| {
                    let _ = proxy.send_event(UserEvent::Msg(format!("detected:{id}\n{json}")));
                });
            }
        }
    }

    fn set_timer(&mut self, id: &str, until: u64) {
        if !self.sites.iter().any(|s| s.id == id) {
            return;
        }
        if self.timers.insert(id.to_string(), until).is_none() {
            self.stats.limit(&today(), id); // для статистики: ещё раз упёрлись в лимит
        }
        save_timers(&self.timers);
        self.refresh_sidebar();
        self.refresh_timers();
    }

    /// Команды из панели таймеров: add:id:минуты, at:id:время, clear:id
    fn timer_msg(&mut self, rest: &str) {
        let mut p = rest.splitn(3, ':');
        let (Some(cmd), Some(id)) = (p.next(), p.next()) else { return };
        let arg = p.next().and_then(|a| a.parse::<u64>().ok());
        let now = now_ms();
        match (cmd, arg) {
            ("add", Some(min)) if min > 0 && min <= 7 * 24 * 60 => self.set_timer(id, now + min * 60_000),
            ("at", Some(ms)) if ms > now && ms < now + 8 * 86_400_000 => self.set_timer(id, ms),
            ("clear", _) => {
                if self.timers.remove(id).is_some() {
                    save_timers(&self.timers);
                    self.refresh_sidebar();
                    self.refresh_timers();
                }
            }
            _ => {}
        }
    }

    /// Ответ от страницы: время снятия лимита, которое нашлось в тексте.
    fn timer_detected(&mut self, id: &str, json: &str) {
        if self.timers.contains_key(id) {
            return;
        }
        let Ok(ms) = json.trim().trim_matches('"').parse::<u64>() else { return };
        let now = now_ms();
        if ms > now + 30_000 && ms < now + 8 * 86_400_000 {
            self.set_timer(id, ms);
            self.limit_hint(id);
        }
    }

    /// Сайт упёрся в лимит: предлагаем открыть другого ИИ и перенести туда последний вопрос.
    fn limit_hint(&mut self, id: &str) {
        if self.hidden || self.locked || !self.timers.contains_key(id) {
            return;
        }
        let Some((base, name)) = self.sites.iter().find(|s| s.id == id).map(|s| (s.base.clone(), s.name.clone())) else {
            return;
        };
        let alt = self
            .sites
            .iter()
            .find(|s| {
                s.group == "Чаты"
                    && s.id != id
                    && s.base != base
                    && !self.cfg.hidden.contains(&s.id)
                    && !self.cfg.hidden.contains(&s.base)
                    && !self.timers.contains_key(&s.id)
            })
            .map(|s| (s.id.clone(), s.name.clone()));
        let Some((alt_id, alt_name)) = alt else { return };
        self.window.request_user_attention(Some(UserAttentionType::Informational));
        if !self.confirm(&format!("«{name}» упёрся в лимит.\n\nОткрыть «{alt_name}» и продолжить там?")) {
            return;
        }
        // Если второй ИИ уже открыт, кладём в его поле ввода последний вопрос (без отправки).
        if self.views.contains_key(&alt_id) {
            if let Some(v) = self.views.get(id) {
                let proxy = self.proxy.clone();
                let target = alt_id.clone();
                let _ = v.evaluate_script_with_callback(LAST_Q_JS, move |json| {
                    let _ = proxy.send_event(UserEvent::Msg(format!("carry:{target}\n{json}")));
                });
            }
        }
        self.show(&alt_id);
        self.refresh_sidebar();
    }

    // ---------- Диалог ИИ ----------

    /// Показывает состояние диалога в строке снизу.
    fn dialog_status(&self, msg: &str, running: bool) {
        if let Some(v) = &self.ask_view {
            let _ = v.evaluate_script(&format!("dlgState({},{})", js_str(msg), running));
        }
    }

    fn dialog_start(&mut self, rest: &str) {
        if self.dialog.is_some() || self.locked {
            return;
        }
        let Some((n, topic)) = rest.split_once('\n') else { return };
        let total = n.trim().parse::<u32>().unwrap_or(6).clamp(dialog::MIN_TURNS, dialog::MAX_TURNS);
        let topic: String = topic.trim().chars().take(500).collect();
        if topic.is_empty() {
            return;
        }
        let Some(right) = self.split.clone() else {
            self.info("Сначала включите «Два ИИ рядом» (кнопка ◫) и выберите двух ИИ.");
            return;
        };
        let left = self.current.clone();
        if is_page(&left) || !self.views.contains_key(&left) || !self.views.contains_key(&right) {
            self.info("Откройте двух ИИ рядом, чтобы они могли разговаривать.");
            return;
        }
        self.dialog = Some(Dialog {
            left,
            right,
            text: dialog::opening(&topic),
            topic,
            total,
            turn: 0,
            stage: DStage::Send,
            stage_at: Instant::now(),
            poll_at: Instant::now(),
            first_sig: None,
            last_sig: String::new(),
            stable: 0,
            answer: String::new(),
            log: Vec::new(),
        });
        self.next_step = Instant::now();
        self.dlog("начало диалога");
        self.dialog_progress();
    }

    fn dialog_speaker(&self) -> Option<String> {
        let d = self.dialog.as_ref()?;
        Some(if d.turn % 2 == 0 { d.left.clone() } else { d.right.clone() })
    }

    fn dialog_progress(&self) {
        let Some(d) = &self.dialog else { return };
        let who = self.dialog_speaker().map(|id| self.site_name(&id)).unwrap_or_default();
        self.dialog_status(&format!("Диалог ИИ: реплика {} из {} · отвечает {}…", d.turn + 1, d.total, who), true);
    }

    /// Заканчивает диалог. Если что-то уже сказано, сохраняет переписку на страницу «Расписание».
    fn dialog_end(&mut self, msg: &str, save: bool) {
        let Some(d) = self.dialog.take() else { return };
        self.dlog(&format!("конец диалога: {msg} (реплик получено: {})", d.log.len()));
        let mut note = msg.to_string();
        if save && !d.log.is_empty() {
            let title: String = format!("Диалог: {}", d.topic).chars().take(60).collect();
            self.add_answer(&title, &d.left, "ok", &d.topic, &dialog::transcript(&d.log));
            note.push_str(" Переписка сохранена на странице «Расписание».");
        }
        self.dialog_status(&note, false);
        self.window.request_user_attention(Some(UserAttentionType::Informational));
    }

    /// Каждые 3 секунды, пока идёт диалог.
    fn step_dialog(&mut self) {
        let Some(d) = &self.dialog else { return };
        let (left, right, stage, turn) = (d.left.clone(), d.right.clone(), d.stage, d.turn);
        let Some(speaker) = self.dialog_speaker() else { return };
        if self.split.as_deref() != Some(right.as_str()) || self.current != left {
            return self.dialog_end("Диалог остановлен: вы переключили вкладки.", true);
        }
        if !self.views.contains_key(&left) || !self.views.contains_key(&right) {
            return self.dialog_end("Диалог остановлен: ИИ закрыт.", true);
        }
        let now = Instant::now();
        match stage {
            DStage::Send => {
                let text = self.dialog.as_ref().map(|d| d.text.clone()).unwrap_or_default();
                if let Some(v) = self.views.get(&speaker) {
                    let _ = v.evaluate_script(&dlg_base_js(&text));
                }
                self.dlog(&format!("реплика {} -> отправляю в {} ({} симв.)", turn + 1, speaker, text.chars().count()));
                self.insert_json(&speaker, &js_str(&text), true);
                if let Some(d) = self.dialog.as_mut() {
                    d.stage = DStage::Wait;
                    d.stage_at = now;
                    d.poll_at = now + Duration::from_secs(6);
                    d.first_sig = None;
                    d.last_sig.clear();
                    d.stable = 0;
                    d.answer.clear();
                }
            }
            DStage::Wait => {
                let (waited, poll_at) = match &self.dialog {
                    Some(d) => (now.duration_since(d.stage_at).as_secs(), d.poll_at),
                    None => return,
                };
                if waited >= 300 {
                    return self.dialog_end("Диалог остановлен: ответ не появился за 5 минут.", true);
                }
                if now >= poll_at {
                    if let Some(d) = self.dialog.as_mut() {
                        d.poll_at = now + Duration::from_secs(5);
                    }
                    if let Some(v) = self.views.get(&speaker) {
                        let proxy = self.proxy.clone();
                        let _ = v.evaluate_script_with_callback(&dlg_poll_js(), move |json| {
                            let _ = proxy.send_event(UserEvent::Dlg(turn, json));
                        });
                    }
                }
            }
        }
    }

    /// Страница ответила, что у неё сейчас на экране.
    fn dialog_poll(&mut self, turn: u32, json: &str) {
        let Some(speaker) = self.dialog_speaker() else { return };
        let name = self.site_name(&speaker);
        let Some(p) = dialog::parse_poll(json) else {
            self.dlog("страница вернула непонятный ответ на проверку");
            return;
        };
        // 0 — ждём дальше, 1 — ответ готов, 2 — ответа так и нет
        let (verdict, note) = {
            let Some(d) = self.dialog.as_mut() else { return };
            if d.turn != turn || d.stage != DStage::Wait {
                return;
            }
            let changed = match &d.first_sig {
                None => {
                    d.first_sig = Some(p.sig.clone());
                    false
                }
                Some(f) => *f != p.sig,
            };
            if !p.text.is_empty() {
                d.answer = p.text.clone();
            }
            if p.sig == d.last_sig && !p.busy {
                d.stable += 1;
            } else {
                d.stable = 0;
            }
            d.last_sig = p.sig.clone();
            let waited = Instant::now().duration_since(d.stage_at).as_secs();
            let note = format!(
                "{name}: идёт ответ={} способ={} текст={} симв. без изменений={} прошло={} с",
                p.busy,
                p.mode,
                d.answer.chars().count(),
                d.stable,
                waited
            );
            let v = if !d.answer.is_empty() && d.stable >= 2 && waited >= 10 && (changed || waited >= 60) {
                1
            } else if d.answer.is_empty() && d.stable >= 2 && waited >= 180 {
                2
            } else {
                0
            };
            (v, note)
        };
        self.dlog(&note);
        match verdict {
            0 => return,
            2 => {
                return self.dialog_end(
                    "Диалог остановлен: от этого сайта не удалось получить ответ. Файл dialog_log.txt в папке данных поможет разобраться.",
                    true,
                )
            }
            _ => {}
        }
        let Some(d) = self.dialog.as_mut() else { return };
        let answer = std::mem::take(&mut d.answer);
        d.log.push((name.clone(), answer.clone()));
        d.turn += 1;
        if d.turn >= d.total {
            return self.dialog_end("Диалог завершён.", true);
        }
        d.text = dialog::reply(&name, &answer);
        d.stage = DStage::Send;
        d.stage_at = Instant::now();
        self.next_step = Instant::now();
        self.dlog(&format!("{name}: ответ получен ({} симв.)", answer.chars().count()));
        self.dialog_progress();
    }

    /// Пишет строку в dialog_log.txt (папка данных программы), чтобы можно было понять, где диалог застрял.
    fn dlog(&self, line: &str) {
        use std::io::Write;
        let path = data_dir().join("dialog_log.txt");
        // Файл не растёт бесконечно: если он больше 200 КБ, начинаем заново.
        if std::fs::metadata(&path).map(|m| m.len() > 200_000).unwrap_or(false) {
            let _ = std::fs::remove_file(&path);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{} {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), line);
        }
    }

    // ---------- Трей ----------

    fn show_window(&mut self) {
        self.hidden = false;
        self.window.set_visible(true);
        self.window.set_minimized(false);
        self.window.set_focus();
        self.update_views();
        if self.locked {
            if let Some(v) = &self.lock_view {
                let _ = v.focus();
            }
        } else if self.current == STATS {
            self.push_stats(false);
        }
    }

    fn hide_to_tray(&mut self) {
        if !self.cfg.tray_told {
            self.cfg.tray_told = true;
            self.cfg.save();
            self.info(
                "AI Hub продолжает работать в трее — это значок возле часов (может прятаться под стрелкой ^).\n\n                 Нажмите на значок, чтобы вернуть окно. Выйти совсем: правый клик по значку → «Выход».\n                 Это можно выключить в Настройках → «Запуск и трей».",
            );
        }
        self.hidden = true;
        self.window.set_visible(false);
        self.stats.pause();
        self.stats.save(&data_dir().join("stats.txt"));
        if self.pin.is_some() && !self.locked {
            self.lock();
        }
    }

    fn menu(&mut self, id: &str) {
        match id {
            "open" => self.show_window(),
            "stats" => {
                self.show_window();
                if !self.locked {
                    self.show(STATS);
                    self.refresh_sidebar();
                }
            }
            "lock" => {
                if self.pin.is_some() {
                    self.lock();
                }
            }
            _ => {}
        }
    }

    fn quit(&mut self) {
        self.stats.save(&data_dir().join("stats.txt"));
        self.tray = None; // убирает значок из трея
    }

    /// Подсказка при наведении на значок в трее: сколько ждать лимитов.
    /// Закрывает окна сайтов, которые давно не были на виду (экономит память: каждый
    /// сайт — это отдельный браузерный процесс). При следующем открытии сайт загрузится заново.
    fn sleep_sites(&mut self) {
        let now = Instant::now();
        for id in [Some(self.current.clone()), self.split.clone()].into_iter().flatten() {
            if self.views.contains_key(&id) {
                self.last_used.insert(id, now);
            }
        }
        if self.cfg.sleep_min == 0 || self.dialog.is_some() {
            return;
        }
        let limit = Duration::from_secs(self.cfg.sleep_min as u64 * 60);
        let sleepy: Vec<String> = self
            .views
            .keys()
            .filter(|id| **id != self.current && Some(*id) != self.split.as_ref())
            .filter(|id| {
                // музыку и голос не трогаем: там может играть звук
                self.sites
                    .iter()
                    .find(|s| &s.id == *id)
                    .map_or(false, |s| s.group != "Музыка" && s.group != "Голос")
            })
            .filter(|id| self.last_used.get(*id).map_or(true, |t| now.duration_since(*t) >= limit))
            .cloned()
            .collect();
        for id in sleepy {
            self.views.remove(&id);
            self.last_used.remove(&id);
        }
    }

    fn update_tray_tip(&self) {
        let Some(tray) = &self.tray else { return };
        let now = now_ms();
        let mut list: Vec<(&String, &u64)> = self.timers.iter().collect();
        list.sort_by_key(|x| *x.1);
        let mut lines = vec![APP_NAME.to_string()];
        for (id, until) in list.into_iter().take(3) {
            let m = (until.saturating_sub(now) + 59_999) / 60_000;
            lines.push(format!("{}: лимит ещё {} ч {:02} мин", self.site_name(id), m / 60, m % 60));
        }
        let tip: String = lines.join("\n").chars().take(120).collect();
        if *self.tray_tip.borrow() == tip {
            return; // ничего не изменилось
        }
        *self.tray_tip.borrow_mut() = tip.clone();
        let _ = tray.set_tooltip(Some(tip));
    }

    // ---------- Расписание ----------

    fn sched_json(&self) -> String {
        let running: Vec<String> = self.runs.iter().map(|r| js_str(&r.task)).collect();
        format!(
            "{{\"sites\":{},\"tasks\":{},\"answers\":{},\"running\":[{}],\"seen\":{}}}",
            schedule_sites_json(&self.sites, &self.cfg.hidden),
            sched::tasks_json(&self.tasks),
            sched::answers_json(&self.answers),
            running.join(","),
            self.seen_view
        )
    }

    // ---------- Обновление через GitHub ----------

    /// Спрашивает у GitHub последний релиз. manual — нажали кнопку в настройках.
    fn upd_check(&mut self, manual: bool) {
        let repo = self.cfg.repo.clone();
        if repo.is_empty() || !update::repo_ok(&repo) {
            if manual {
                self.cfg.upd_status = "Сначала впишите адрес репозитория: владелец/название.".into();
                self.upd_refresh_pages();
            }
            return;
        }
        if self.upd_busy {
            if self.upd_since.map_or(false, |t| t.elapsed() < Duration::from_secs(60)) {
                return;
            }
        }
        if self.worker.is_none() {
            return;
        }
        self.upd_busy = true;
        self.upd_since = Some(Instant::now());
        if manual {
            self.cfg.upd_status = "Проверяю…".into();
            self.upd_refresh_pages();
        }
        if let Some(w) = &self.worker {
            let _ = w.evaluate_script(&format!("upd({})", js_str(&repo)));
        }
    }

    /// Ответ рабочей страницы: "none", "err:текст" или "ok:тег\nссылка на релиз\nссылка на exe".
    fn upd_result(&mut self, rest: &str) {
        self.upd_busy = false;
        let repo = self.cfg.repo.clone();
        let mut start_dl = false;
        let mut announce: Option<String> = None;
        if rest == "none" {
            self.cfg.upd_status = "На GitHub у этого репозитория пока нет опубликованных релизов (или он закрытый).".into();
            self.cfg.upd_dot = false;
            self.cfg.upd_ready = false;
            self.cfg.upd_url.clear();
            self.cfg.upd_ver.clear();
            self.cfg.upd_asset.clear();
        } else if let Some(e) = rest.strip_prefix("err:") {
            let e: String = e.chars().take(120).collect();
            self.cfg.upd_status = format!("Не удалось проверить ({e}). Проверьте интернет.");
        } else if let Some(ok) = rest.strip_prefix("ok:") {
            let mut it = ok.splitn(3, '\n');
            let tag = it.next().unwrap_or("").trim();
            let url = it.next().unwrap_or("").trim();
            let asset = it.next().unwrap_or("").trim();
            if update::newer(tag, APP_VERSION) {
                let ver = tag.trim_start_matches(['v', 'V']).to_string();
                let good = catalog::ext_ok(url) && url.starts_with(&format!("https://github.com/{repo}/"));
                self.cfg.upd_url = if good { url.to_string() } else { format!("{}/releases", update::repo_url(&repo)) };
                self.cfg.upd_asset = if update::asset_ok(&repo, asset) { asset.to_string() } else { String::new() };
                self.cfg.upd_dot = true;
                self.cfg.upd_ver = ver.clone();
                self.cfg.upd_ready = update::staged_version(&data_dir(), APP_VERSION).as_deref() == Some(ver.as_str());
                if self.cfg.upd_ready {
                    self.cfg.upd_status = format!("Версия {ver} уже скачана и ждёт установки.");
                } else if !self.cfg.upd_asset.is_empty() {
                    self.cfg.upd_status = format!("Доступна новая версия {ver} (у вас {APP_VERSION}).");
                    start_dl = self.cfg.autoupd && !self.cfg.upd_dl;
                } else {
                    self.cfg.upd_status = format!(
                        "Доступна новая версия {ver} (у вас {APP_VERSION}). К релизу пока не приложен файл .exe, поэтому автоустановка недоступна: откройте страницу релиза."
                    );
                    self.next_upd = Instant::now() + Duration::from_secs(1800);
                    if self.cfg.upd_told != ver && !self.hidden && !self.locked {
                        announce = Some(ver);
                    }
                }
            } else {
                self.cfg.upd_status = format!("У вас последняя версия ({APP_VERSION}). Последний релиз на GitHub: {}.", if tag.is_empty() { "—" } else { tag });
                self.cfg.upd_dot = false;
                self.cfg.upd_ready = false;
                self.cfg.upd_url.clear();
                self.cfg.upd_ver.clear();
                self.cfg.upd_asset.clear();
            }
        } else {
            return;
        }
        self.refresh_sidebar();
        self.upd_refresh_pages();
        if start_dl {
            self.upd_download(false);
        }
        if let Some(ver) = announce {
            self.cfg.upd_told = ver.clone();
            self.cfg.save();
            if self.confirm(&format!(
                "Вышла новая версия AI Hub: {ver} (у вас {APP_VERSION}).\n\nОткрыть страницу загрузки на GitHub?"
            )) {
                let url = self.cfg.upd_url.clone();
                open_ext(&url);
            }
        }
    }

    /// Скачивает exe из релиза в фоне (PowerShell). install_after — поставить сразу, как скачается.
    fn upd_download(&mut self, install_after: bool) {
        if self.cfg.upd_ready && install_after {
            self.install_update();
            return;
        }
        if self.cfg.upd_dl || self.cfg.upd_asset.is_empty() {
            return;
        }
        let repo = self.cfg.repo.clone();
        let url = self.cfg.upd_asset.clone();
        if !update::asset_ok(&repo, &url) {
            return;
        }
        self.cfg.upd_dl = true;
        self.upd_install_after = install_after;
        self.cfg.upd_status = format!("Скачиваю версию {}…", self.cfg.upd_ver);
        self.upd_refresh_pages();
        let out = update::staged_exe(&data_dir());
        let note = update::staged_note(&data_dir());
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            if let Some(dir) = out.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::remove_file(&note);
            let _ = std::fs::remove_file(&out);
            let ok = ps_run("download.ps1", DOWNLOAD_PS, &["-Url", &url, "-Out", &out.to_string_lossy()]);
            let _ = proxy.send_event(UserEvent::Msg(if ok { "upd:dl:ok" } else { "upd:dl:fail" }.into()));
        });
    }

    fn upd_downloaded(&mut self, ok: bool) {
        self.cfg.upd_dl = false;
        let ver = self.cfg.upd_ver.clone();
        let exe = update::staged_exe(&data_dir());
        if !(ok && !ver.is_empty() && update::looks_like_exe(&exe)) {
            let _ = std::fs::remove_file(&exe);
            self.cfg.upd_status = "Не удалось скачать обновление. Проверьте интернет; повторите кнопкой «Проверить».".into();
            self.upd_install_after = false;
            self.upd_refresh_pages();
            return;
        }
        let _ = std::fs::write(update::staged_note(&data_dir()), &ver);
        self.cfg.upd_ready = true;
        self.cfg.upd_status = format!("Версия {ver} скачана и готова к установке.");
        self.refresh_sidebar();
        self.upd_refresh_pages();
        if std::mem::take(&mut self.upd_install_after) {
            self.install_update();
            return;
        }
        if self.cfg.upd_told != ver && !self.hidden && !self.locked {
            self.cfg.upd_told = ver.clone();
            self.cfg.save();
            if self.confirm(&format!(
                "Версия AI Hub {ver} скачана (у вас {APP_VERSION}).\n\nУстановить сейчас? Программа перезапустится.\nЕсли нажмёте «Нет», обновление поставится само при следующем запуске."
            )) {
                self.install_update();
            }
        }
    }

    /// Подменяет программу скачанной версией, запускает её и закрывает эту.
    fn install_update(&mut self) {
        let data = data_dir();
        if update::staged_version(&data, APP_VERSION).is_none() {
            self.cfg.upd_ready = false;
            self.cfg.upd_status = "Скачанного обновления нет. Нажмите «Проверить».".into();
            self.upd_refresh_pages();
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            self.info("Не удалось узнать, где лежит программа.");
            return;
        };
        match update::swap(&exe, &update::staged_exe(&data)) {
            Ok(()) => {
                let _ = std::fs::remove_file(update::staged_note(&data));
                let _ = std::fs::remove_file(update::staged_exe(&data));
                relaunch(&exe, self.hidden);
                self.exit_now = true;
            }
            Err(e) => {
                self.info(&format!("Не получилось установить обновление: {e}.\n\nСкачайте новую версию со страницы релиза вручную."));
            }
        }
    }

    fn upd_refresh_pages(&mut self) {
        if self.current == SETTINGS {
            self.settings_section = "updates".into();
            self.refresh_settings();
        }
    }

    /// Кнопка GitHub: открывает сайт GitHub прямо в программе (страница репозитория).
    /// Если обновление уже скачано, сначала предлагает его установить.
    fn github_button(&mut self) {
        if self.cfg.upd_ready {
            let ver = self.cfg.upd_ver.clone();
            if self.confirm(&format!("Скачана новая версия {ver}. Установить сейчас? Программа перезапустится.")) {
                self.install_update();
                return;
            }
        }
        self.show(GITHUB);
        if !self.cfg.upd_dot {
            self.upd_check(false);
        }
    }

    /// Открывает адрес GitHub внутри программы (только https://github.com/…).
    fn github_open(&mut self, url: &str) {
        if !catalog::ext_ok(url) || !url.starts_with("https://github.com/") {
            return;
        }
        if let Some(v) = &self.github_view {
            let _ = v.load_url(url);
        } else {
            let r = self.main_rect();
            self.github_view = self.view("github", Content::Url(url), r, Ipc::No, false);
            if let Some(v) = &self.github_view {
                let _ = v.zoom(self.cfg.zoom as f64 / 100.0);
            }
        }
        self.show(GITHUB);
    }

    // ---------- Перевод описаний в каталоге ----------

    fn tr_request(&mut self, body: &str) {
        if self.tr_busy {
            return; // страница спросит ещё раз после ответа
        }
        let items = translate::parse_request(body);
        if items.is_empty() {
            return;
        }
        self.tr_busy = true;
        self.tr_pending = items.clone();
        let proxy = self.proxy.clone();
        let dir = data_dir().join("tools");
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(&dir);
            let inp = dir.join("tr_in.tsv");
            let out = dir.join("tr_out.tsv");
            let _ = std::fs::remove_file(&out);
            let ids: Vec<String> = items.iter().map(|x| x.0.clone()).collect();
            let tsv: String = items.iter().map(|(i, t)| format!("{i}\t{t}\n")).collect();
            let mut msg = format!("tr:done\n{}\n", ids.join(" "));
            if std::fs::write(&inp, tsv).is_ok()
                && ps_run("translate.ps1", TRANSLATE_PS, &["-In", &inp.to_string_lossy(), "-Out", &out.to_string_lossy()])
            {
                let text = std::fs::read_to_string(&out).unwrap_or_default();
                for (id, ru) in translate::parse_out(&text) {
                    msg.push_str(&format!("{id}\t{ru}\n"));
                }
            }
            let _ = proxy.send_event(UserEvent::Msg(msg));
        });
    }

    fn tr_done(&mut self, rest: &str) {
        self.tr_busy = false;
        let mut lines = rest.lines();
        let asked: Vec<&str> = lines.next().unwrap_or("").split(' ').filter(|x| !x.is_empty()).collect();
        let mut got = String::new();
        for l in lines {
            let Some((id, ru)) = l.split_once('\t') else { continue };
            let Some((_, orig)) = self.tr_pending.iter().find(|x| x.0 == id) else { continue };
            if ru.is_empty() {
                continue;
            }
            translate::put(&mut self.tr_cache, translate::Tr { id: id.into(), orig: orig.clone(), ru: ru.into() });
            if !got.is_empty() {
                got.push(',');
            }
            got.push_str(&format!("{}:{{o:{},t:{}}}", js_str(id), js_str(orig), js_str(ru)));
        }
        if !got.is_empty() {
            translate::save(&data_dir().join("catalog_tr.txt"), &self.tr_cache);
        }
        self.tr_pending.clear();
        if let Some(v) = &self.catalog_view {
            let ids: Vec<String> = asked.iter().map(|x| js_str(x)).collect();
            let _ = v.evaluate_script(&format!("trResult([{}],{{{}}})", ids.join(","), got));
        }
    }

    // ---------- Каталог плагинов и скиллов ----------

    fn catalog_json(&self) -> String {
        let tr: Vec<String> = self
            .tr_cache
            .iter()
            .map(|t| format!("{}:{{o:{},t:{}}}", js_str(&t.id), js_str(&t.orig), js_str(&t.ru)))
            .collect();
        format!(
            "{{\"cache\":{},\"busy\":{},\"err\":{},\"tr\":{{{}}},\"autotr\":{},\"trbusy\":{}}}",
            js_str(self.catalog.as_deref().unwrap_or("")),
            self.catalog_busy,
            js_str(&self.catalog_err),
            tr.join(","),
            self.cfg.autotr,
            self.tr_busy
        )
    }

    fn push_catalog(&self) {
        // Скрытую страницу не трогаем: при открытии она получит свежие данные сама.
        if self.current != CATALOG {
            return;
        }
        if let Some(v) = &self.catalog_view {
            let _ = v.evaluate_script(&format!("update({})", self.catalog_json()));
        }
    }

    /// Просит скрытую страницу заново скачать списки (старый список нужен, чтобы пометить «Новое»).
    fn catalog_refresh(&mut self) {
        if self.catalog_busy {
            // Если «обновляется» зависло дольше 4 минут — разрешаем начать заново.
            if self.catalog_since.map_or(false, |t| t.elapsed() < Duration::from_secs(240)) {
                return;
            }
        }
        if self.worker.is_none() {
            return;
        }
        self.catalog_busy = true;
        self.catalog_err.clear();
        self.catalog_since = Some(Instant::now());
        let old = self.catalog.clone().unwrap_or_default();
        if let Some(w) = &self.worker {
            let _ = w.evaluate_script(&format!("catalog({})", js_str(&old)));
        }
        self.push_catalog();
    }

    fn catalog_ok(&mut self, text: &str) {
        self.catalog_busy = false;
        if catalog::valid(text) {
            catalog::save(&data_dir().join("catalog.json"), text);
            self.catalog = Some(text.to_string());
            self.catalog_err.clear();
        } else {
            self.catalog_err = "Пришёл непонятный ответ, список не обновлён.".into();
        }
        self.push_catalog();
    }

    fn catalog_fail(&mut self, why: &str) {
        self.catalog_busy = false;
        let why: String = why.chars().take(160).collect();
        self.catalog_err = format!("Не удалось обновить ({why}). Проверьте интернет и нажмите «Обновить».");
        self.push_catalog();
    }

    // ---------- Избранное ----------

    fn lib_json(&self) -> String {
        format!(
            "{{\"sites\":{},\"favs\":{}}}",
            schedule_sites_json(&self.sites, &[]),
            fav::json(&self.favs)
        )
    }

    fn refresh_library(&self) {
        if let Some(v) = &self.library_view {
            let _ = v.evaluate_script(&format!("update({})", self.lib_json()));
        }
    }

    fn save_favs(&self) {
        fav::save(&data_dir().join("favorites.txt"), &self.favs);
    }

    /// Короткая подсветка кнопки ★ (и подсказка), чтобы было видно, что сохранилось.
    fn fav_flash(&self, msg: &str) {
        let js = format!("favFlash({})", js_str(msg));
        let _ = self.sidebar.evaluate_script(&js);
        if let Some(v) = &self.topbar {
            let _ = v.evaluate_script(&js);
        }
    }

    /// Кнопка ★: берём выделенный текст (или последний ответ) у открытого ИИ.
    fn fav_add(&self) {
        if self.current == LIBRARY {
            return;
        }
        let Some(v) = self.views.get(&self.current).filter(|_| !is_page(&self.current)) else {
            self.info("Откройте чат с ИИ, выделите мышкой нужный текст и нажмите ★ ещё раз.");
            return;
        };
        let proxy = self.proxy.clone();
        let site = self.current.clone();
        let _ = v.evaluate_script_with_callback(FAV_JS, move |json| {
            let _ = proxy.send_event(UserEvent::Msg(format!("favtext:{site}\n{json}")));
        });
    }

    fn fav_save(&mut self, rest: &str) {
        let Some((site, json)) = rest.split_once('\n') else { return };
        let raw = dialog::unjson(json);
        let (part, text) = match raw.split_once('\n') {
            Some(("1", t)) => (true, t.to_string()),
            Some((_, t)) => (false, t.to_string()),
            None => (false, String::new()),
        };
        if text.trim().is_empty() {
            self.info("Не нашёл, что сохранять. Выделите мышкой нужный текст на сайте ИИ и нажмите ★ ещё раз. Если ничего не выделено, сохраняется последний ответ ИИ.");
            return;
        }
        let Some(site_url) = self.sites.iter().find(|s| s.id == site).map(|s| s.url.clone()) else { return };
        let page = self.views.get(site).and_then(|v| v.url().ok()).unwrap_or_default();
        let url = if sched::chat_ok(&page, &site_url) { page } else { String::new() };
        match fav::add(&mut self.favs, site, &url, part, &text, now_ms()) {
            fav::Added::New(_) => {
                self.save_favs();
                self.refresh_library();
                self.fav_flash(if part { "Фрагмент сохранён в избранное" } else { "Ответ сохранён в избранное" });
            }
            fav::Added::Already(_) => self.fav_flash("Это уже в избранном"),
        }
    }

    /// Команды со страницы «Избранное»: del, edit, open.
    fn fav_msg(&mut self, rest: &str) {
        let Some((cmd, body)) = rest.split_once('\n') else { return };
        match cmd {
            "del" => {
                let Ok(id) = body.trim().parse::<u64>() else { return };
                if self.favs.iter().any(|f| f.id == id) && self.confirm("Убрать эту запись из избранного?") {
                    self.favs.retain(|f| f.id != id);
                    self.save_favs();
                    self.refresh_library();
                }
            }
            "edit" => {
                let mut p = body.splitn(3, '\n');
                let (Some(id), Some(tags), Some(note)) = (p.next(), p.next(), p.next()) else { return };
                let Ok(id) = id.trim().parse::<u64>() else { return };
                if let Some(f) = self.favs.iter_mut().find(|f| f.id == id) {
                    f.tags = fav::clean_tags(tags);
                    f.note = fav::cut(note, fav::MAX_NOTE);
                    self.save_favs();
                    self.refresh_library();
                }
            }
            "open" => {
                let Ok(id) = body.trim().parse::<u64>() else { return };
                let Some(f) = self.favs.iter().find(|f| f.id == id).cloned() else { return };
                let Some(site_url) = self.sites.iter().find(|s| s.id == f.site).map(|s| s.url.clone()) else {
                    self.info("Этого сайта больше нет в программе.");
                    return;
                };
                if !self.ensure_view(&f.site) {
                    return;
                }
                // Переходим в тот самый чат (если ссылка сохранилась). Это заменит страницу в окне сайта.
                if sched::chat_ok(&f.url, &site_url) {
                    if let Some(v) = self.views.get(&f.site) {
                        let _ = v.load_url(&f.url);
                    }
                }
                self.show(&f.site);
                self.refresh_sidebar();
            }
            _ => {}
        }
    }

    fn refresh_schedule(&self) {
        if let Some(v) = &self.schedule_view {
            let _ = v.evaluate_script(&format!("update({})", self.sched_json()));
        }
    }

    /// Всё, что есть в ответах на данный момент, считается прочитанным.
    fn mark_seen(&mut self) {
        let last = self.answers.last().map_or(0, |a| a.id);
        if last > self.cfg.ans_seen {
            self.cfg.ans_seen = last;
            self.cfg.save();
        }
    }

    fn save_tasks(&self) {
        sched::save_tasks(&data_dir().join("schedule.txt"), &self.tasks);
    }

    fn add_answer(&mut self, title: &str, site: &str, status: &str, q: &str, a: &str) {
        let mut id = now_ms();
        if let Some(last) = self.answers.last() {
            if id <= last.id {
                id = last.id + 1;
            }
        }
        self.answers.push(Answer {
            id,
            title: title.to_string(),
            site: site.to_string(),
            status: status.to_string(),
            q: q.to_string(),
            a: sched::cut(a),
        });
        if self.answers.len() > sched::MAX_ANSWERS {
            self.answers.remove(0);
        }
        sched::save_answers(&data_dir().join("answers.txt"), &self.answers);
        if self.current == SCHEDULE && !self.locked {
            self.mark_seen();
        }
        self.refresh_schedule();
    }

    /// Команды со страницы расписания.
    fn sched_msg(&mut self, rest: &str) {
        if let Some(body) = rest.strip_prefix("add\n") {
            let p: Vec<&str> = body.splitn(6, '\n').collect();
            if p.len() < 6 {
                return;
            }
            let (site, time, days, title, chat, text) =
                (p[0].trim(), p[1].trim(), p[2].trim(), p[3].trim(), p[4].trim(), p[5].trim());
            // Адрес чата берём, только если он с того же сайта.
            let chat_valid = self
                .sites
                .iter()
                .find(|s| s.id == site)
                .is_some_and(|s| sched::chat_ok(chat, &s.url));
            let chat = if chat_valid { chat } else { "" };
            let n = chrono::Local::now();
            let minutes = n.hour() * 60 + n.minute();
            if !self.sites.iter().any(|s| s.id == site)
                || sched::parse_time(time).is_none()
                || text.is_empty()
                || text.chars().count() > 4000
                || self.tasks.len() >= sched::MAX_TASKS
            {
                return;
            }
            let mut id = now_ms();
            while self.tasks.iter().any(|t| t.id == id.to_string()) {
                id += 1;
            }
            self.tasks.push(Task {
                id: id.to_string(),
                site: site.to_string(),
                days: days.parse::<u8>().unwrap_or(0) & 0x7f,
                time: time.to_string(),
                on: true,
                last: sched::initial_last(time, &today(), minutes),
                title: title.chars().take(60).collect(),
                text: text.to_string(),
                chat: chat.to_string(),
            });
            self.save_tasks();
            self.refresh_schedule();
        } else if let Some(id) = rest.strip_prefix("toggle:") {
            let n = chrono::Local::now();
            let minutes = n.hour() * 60 + n.minute();
            if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
                t.on = !t.on;
                if t.on {
                    // Включили после назначенного времени — сегодня уже не запускаем.
                    t.last = sched::initial_last(&t.time, &today(), minutes);
                }
            }
            self.save_tasks();
            self.refresh_schedule();
        } else if let Some(id) = rest.strip_prefix("del:") {
            let title = self.tasks.iter().find(|t| t.id == id).map(|t| t.title.clone());
            if let Some(title) = title {
                let name = if title.is_empty() { "без названия".to_string() } else { title };
                if self.confirm(&format!("Удалить задание «{name}»?")) {
                    self.tasks.retain(|t| t.id != id);
                    self.save_tasks();
                    self.refresh_schedule();
                }
            }
        } else if let Some(id) = rest.strip_prefix("run:") {
            if let Some(i) = self.tasks.iter().position(|t| t.id == id) {
                self.start_run(i);
            }
        } else if let Some(site) = rest.strip_prefix("geturl\n") {
            self.sched_geturl(site.trim());
        }
    }

    /// Кнопка «Взять открытый чат»: запоминаем адрес чата, который сейчас открыт у этого ИИ.
    fn sched_geturl(&self, site: &str) {
        let Some(v) = &self.schedule_view else { return };
        let Some(s) = self.sites.iter().find(|s| s.id == site) else { return };
        let url = self.views.get(site).and_then(|w| w.url().ok()).unwrap_or_default();
        // Сначала сообщаем причину, если адрес не годится, иначе передаём сам адрес.
        let (code, url) = if url.is_empty() {
            ("noview", String::new())
        } else if sched::chat_ok(&url, &s.url) {
            ("ok", url)
        } else {
            ("home", String::new())
        };
        let _ = v.evaluate_script(&format!("setChat({},{})", js_str(code), js_str(&url)));
    }

    fn ans_msg(&mut self, rest: &str) {
        if rest == "clear" {
            if !self.answers.is_empty() && self.confirm("Удалить все полученные ответы?\n\nНа сайтах ИИ переписка останется.") {
                self.answers.clear();
                sched::save_answers(&data_dir().join("answers.txt"), &self.answers);
                self.refresh_schedule();
            }
        } else if let Some(id) = rest.strip_prefix("del:") {
            if let Ok(id) = id.parse::<u64>() {
                self.answers.retain(|a| a.id != id);
                sched::save_answers(&data_dir().join("answers.txt"), &self.answers);
                self.refresh_schedule();
            }
        }
    }

    /// Раз в полминуты: не пора ли запустить какое-то задание.
    fn check_schedule(&mut self) {
        if self.tasks.is_empty() {
            return;
        }
        let n = chrono::Local::now();
        let (date, wd, minutes) = (today(), n.weekday().num_days_from_monday(), n.hour() * 60 + n.minute());
        let mut changed = false;
        for i in 0..self.tasks.len() {
            match sched::due(&self.tasks[i], &date, wd, minutes) {
                Due::No => {}
                Due::Missed => {
                    let t = self.tasks[i].clone();
                    self.tasks[i].last = date.clone();
                    if t.days == 0 {
                        self.tasks[i].on = false;
                    }
                    changed = true;
                    self.add_answer(&t.title, &t.site, "missed", &t.text, "");
                }
                Due::Run => {
                    // Не чаще раза в 2 минуты и не больше трёх заданий одновременно.
                    let busy = self.runs.len() >= 3
                        || self.last_start.is_some_and(|t| t.elapsed() < Duration::from_secs(120));
                    if busy || self.runs.iter().any(|r| r.task == self.tasks[i].id) {
                        continue;
                    }
                    self.tasks[i].last = date.clone();
                    if self.tasks[i].days == 0 {
                        self.tasks[i].on = false;
                    }
                    changed = true;
                    self.start_run(i);
                }
            }
        }
        if changed {
            self.save_tasks();
            self.refresh_schedule();
        }
    }

    /// Открывает сайт в скрытом окне (вход тот же, что и в программе) и отправляет текст.
    /// Ваш открытый чат при этом не трогается.
    fn start_run(&mut self, i: usize) {
        let t = self.tasks[i].clone();
        if self.runs.iter().any(|r| r.task == t.id) {
            return;
        }
        let Some((mut url, profile)) = self.sites.iter().find(|s| s.id == t.site).map(|s| (s.url.clone(), s.profile.clone())) else {
            self.add_answer(&t.title, &t.site, "nofield", &t.text, "");
            return;
        };
        // Если в задании выбран конкретный чат, открываем его, иначе стартовую страницу сайта (новый чат).
        if sched::chat_ok(&t.chat, &url) {
            url = t.chat.clone();
        }
        let id = self.next_run_id;
        self.next_run_id += 1;
        let r = self.main_rect();
        let Some(view) = self.view(&profile, Content::Url(&url), r, Ipc::Run(id), false) else {
            self.add_answer(&t.title, &t.site, "nofield", &t.text, "");
            return;
        };
        let now = Instant::now();
        self.last_start = Some(now);
        self.next_step = now + Duration::from_secs(3);
        self.runs.push(Run {
            id,
            task: t.id,
            site: t.site,
            title: t.title,
            text: t.text,
            view,
            stage: Stage::Loading,
            stage_at: now,
            waiting_at: now,
            tries: 0,
            polling: false,
            first_sig: None,
            last_sig: String::new(),
            stable: 0,
            answer: String::new(),
        });
        self.refresh_schedule();
    }

    /// Каждые 3 секунды, пока выполняется хоть одно задание.
    fn step_runs(&mut self) {
        self.next_step = Instant::now() + Duration::from_secs(3);
        let mut done: Vec<(u64, &'static str)> = Vec::new();
        for r in self.runs.iter_mut() {
            let now = Instant::now();
            let since = now.duration_since(r.stage_at).as_secs();
            match r.stage {
                Stage::Loading => {
                    if since >= 12 {
                        let js = RUN_SEND_JS.replace("__TEXT__", &js_str(&r.text));
                        let _ = r.view.evaluate_script(&js);
                        r.stage = Stage::Sending;
                        r.stage_at = now;
                    }
                }
                Stage::Sending => {
                    if since >= 20 {
                        // Страница не ответила: пробуем ещё раз или сдаёмся.
                        r.tries += 1;
                        if r.tries >= 4 {
                            done.push((r.id, "nofield"));
                        } else {
                            r.stage = Stage::Loading;
                            r.stage_at = now - Duration::from_secs(8);
                        }
                    }
                }
                Stage::Waiting => {
                    let total = now.duration_since(r.waiting_at).as_secs();
                    if total >= 600 {
                        done.push((r.id, if r.answer.is_empty() { "timeout" } else { "ok" }));
                    } else if !r.polling || since >= 15 {
                        r.polling = true;
                        r.stage_at = now;
                        let _ = r.view.evaluate_script(RUN_POLL_JS);
                    }
                }
            }
        }
        for (id, status) in done {
            self.finish_run(id, status);
        }
    }

    /// Сообщение от скрытого окна задания.
    fn run_event(&mut self, id: u64, body: &str) {
        let Some(i) = self.runs.iter().position(|r| r.id == id) else { return };
        let mut finish: Option<&'static str> = None;
        {
            let r = &mut self.runs[i];
            if let Some(code) = body.strip_prefix("send:") {
                if r.stage != Stage::Sending {
                    return;
                }
                match code.trim() {
                    "1" => {
                        r.stage = Stage::Waiting;
                        r.stage_at = Instant::now();
                        r.waiting_at = Instant::now();
                        r.polling = false;
                        self.stats.sent(&today(), &r.site);
                    }
                    "2" => finish = Some("nosend"), // текст вставлен, но не отправился
                    _ => {
                        // не нашли поле ввода (сайт ещё грузится или нет входа)
                        r.tries += 1;
                        if r.tries >= 4 {
                            finish = Some("nofield");
                        } else {
                            r.stage = Stage::Loading;
                            r.stage_at = Instant::now() - Duration::from_secs(7);
                        }
                    }
                }
            } else if let Some(rest) = body.strip_prefix("poll:") {
                if r.stage != Stage::Waiting {
                    return;
                }
                r.polling = false;
                // busy \n длина страницы \n текст ответа
                let mut it = rest.splitn(3, '\n');
                let busy = it.next().unwrap_or("0") == "1";
                let len = it.next().unwrap_or("0");
                let text = it.next().unwrap_or("").trim().to_string();
                let sig = format!("{len}|{text}");
                let changed = match &r.first_sig {
                    None => {
                        r.first_sig = Some(sig.clone());
                        false
                    }
                    Some(f) => *f != sig,
                };
                if !text.is_empty() {
                    r.answer = text;
                }
                if sig == r.last_sig && !busy {
                    r.stable += 1;
                } else {
                    r.stable = 0;
                }
                r.last_sig = sig;
                let waited = Instant::now().duration_since(r.waiting_at).as_secs();
                if r.stable >= 3 && waited >= 12 && (changed || waited >= 60) {
                    finish = Some(if r.answer.is_empty() { "empty" } else { "ok" });
                }
            }
        }
        if let Some(status) = finish {
            self.finish_run(id, status);
        }
    }

    fn finish_run(&mut self, id: u64, status: &str) {
        let Some(i) = self.runs.iter().position(|r| r.id == id) else { return };
        let r = self.runs.remove(i); // окно закрывается, переписка остаётся на сайте
        self.add_answer(&r.title, &r.site, status, &r.text, &r.answer);
        let name = self.site_name(&r.site);
        let title = if r.title.is_empty() { String::new() } else { format!(" «{}»", r.title) };
        let text = match status {
            "ok" => format!("Ответ{title} готов: {name}.\n\nОн сохранён на странице «Расписание»."),
            "empty" => format!("Сообщение{title} отправлено в {name}.\n\nПрочитать ответ программа не смогла — смотрите чат на сайте."),
            "timeout" => format!("{name}{title}: ответ не появился за 10 минут. Загляните в чат на сайте."),
            "nosend" => format!("{name}{title}: текст вставлен, но нажать «Отправить» не получилось. Проверьте чат на сайте."),
            _ => format!("{name}{title}: не получилось отправить — не нашёл поле ввода. Вы вошли в этот аккаунт? Откройте сайт и проверьте."),
        };
        self.window.request_user_attention(Some(UserAttentionType::Informational));
        // Окно показывается в отдельном потоке, чтобы программа не зависала, пока вы его не закроете.
        std::thread::spawn(move || {
            let _ = MessageDialog::new()
                .set_level(MessageLevel::Info)
                .set_title(APP_NAME)
                .set_description(text)
                .set_buttons(MessageButtons::Ok)
                .show();
        });
    }

    // ---------- Статистика ----------

    /// Сигнал от сайта ИИ: пользователь что-то делает или отправил сообщение.
    fn site_event(&mut self, id: &str, sent: bool) {
        if self.locked || self.hidden || !self.sites.iter().any(|s| s.id == id) {
            return;
        }
        let date = today();
        self.stats.activity(&date, id, now_ms());
        if sent {
            self.stats.sent(&date, id);
        }
    }

    /// Какие сайты проверять: встроенные, которые не спрятаны.
    fn services(&self) -> Vec<(&Site, &'static str)> {
        self.sites
            .iter()
            .filter(|s| s.kind == Kind::Builtin && !self.cfg.hidden.contains(&s.id))
            .map(|s| (s, STATUS_PAGES.iter().find(|p| p.0 == s.id).map(|p| p.1).unwrap_or("")))
            .collect()
    }

    fn run_checks(&mut self) {
        self.next_status = Instant::now() + Duration::from_secs(300);
        let list: Vec<String> = self
            .services()
            .iter()
            .map(|(s, st)| format!("{{id:{},url:{},status:{}}}", js_str(&s.id), js_str(&s.url), js_str(st)))
            .collect();
        if let Some(w) = &self.worker {
            let _ = w.evaluate_script(&format!("check([{}])", list.join(",")));
        }
    }

    fn status_result(&mut self, text: &str) {
        let checks = stats::parse_checks(text, now_ms(), |id| BUILTIN.iter().any(|b| b.0 == id));
        // Если не ответил вообще ни один сайт, скорее всего, нет интернета — не записываем.
        if !checks.is_empty() && checks.iter().any(|c| c.ping >= 0) {
            self.status.add(&data_dir().join("status_history.txt"), checks);
        }
        self.push_stats(true);
    }

    fn stats_json(&self) -> String {
        let ids: Vec<(String, String, bool)> = self
            .services()
            .iter()
            .map(|(s, st)| (s.id.clone(), s.name.clone(), !st.is_empty()))
            .collect();
        format!(
            "{{\"today\":\"{}\",\"sites\":{},\"rows\":{},\"status\":{}}}",
            today(),
            stats_sites_json(&self.sites),
            self.stats.json(),
            self.status.json(&ids, now_ms())
        )
    }

    /// Обновляет открытую страницу статистики (force — даже если ничего не поменялось).
    fn push_stats(&mut self, force: bool) {
        if !force && self.pushed == self.stats.version {
            return;
        }
        if let Some(v) = &self.stats_view {
            let _ = v.evaluate_script(&format!("update({})", self.stats_json()));
            self.pushed = self.stats.version;
        }
    }

    fn refresh_settings(&self) {
        if let Some(v) = &self.settings_view {
            let _ = v.load_html(&self.settings_page());
        }
    }

    fn refresh_prompts(&self) {
        if let Some(v) = &self.prompts_view {
            let _ = v.load_html(&self.prompts_page());
        }
    }

    fn refresh_ask(&self) {
        if let Some(v) = &self.ask_view {
            let _ = v.load_html(&self.ask_page());
        }
    }

    fn settings_page(&self) -> String {
        let dark = is_dark(&self.cfg, &self.window);
        settings_html(
            &self.sites,
            &self.cfg,
            dark,
            &self.settings_section,
            self.pin.is_some(),
            &self.pin_flash,
            autostart_get(),
        )
    }

    fn prompts_page(&self) -> String {
        let dark = is_dark(&self.cfg, &self.window);
        prompts_html(&self.prompts, &self.cfg, dark, self.split.is_some())
    }

    fn ask_page(&self) -> String {
        let dark = is_dark(&self.cfg, &self.window);
        ask_html(&self.cfg, dark)
    }
}

// ======================= Вспомогательное =======================

/// Сегодняшняя дата на компьютере: 2026-12-06
fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn days_ago(days: i64) -> String {
    (chrono::Local::now() - chrono::Duration::days(days)).format("%Y-%m-%d").to_string()
}

// ---------- Значок в трее ----------

fn make_tray(proxy: &EventLoopProxy<UserEvent>, pin_set: bool) -> Option<(TrayIcon, MenuItem)> {
    let menu = Menu::new();
    let open = MenuItem::with_id("open", "Открыть AI Hub", true, None);
    let stats = MenuItem::with_id("stats", "Статистика", true, None);
    let lock = MenuItem::with_id("lock", "Заблокировать", pin_set, None);
    let quit = MenuItem::with_id("quit", "Выход", true, None);
    menu.append(&open).ok()?;
    menu.append(&stats).ok()?;
    menu.append(&PredefinedMenuItem::separator()).ok()?;
    menu.append(&lock).ok()?;
    menu.append(&PredefinedMenuItem::separator()).ok()?;
    menu.append(&quit).ok()?;

    let icon = tray_icon::Icon::from_rgba(ICON_RGBA.to_vec(), 64, 64).ok()?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip(APP_NAME)
        .with_icon(icon)
        .build()
        .ok()?;

    // Левый клик по значку — показать окно, правый — меню.
    let p = Mutex::new(proxy.clone());
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        let show = matches!(
            e,
            TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
                | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }
        );
        if show {
            if let Ok(p) = p.lock() {
                let _ = p.send_event(UserEvent::Show);
            }
        }
    }));
    let p = Mutex::new(proxy.clone());
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        if let Ok(p) = p.lock() {
            let _ = p.send_event(UserEvent::Menu(e.id.0.clone()));
        }
    }));
    Some((tray, lock))
}

// ---------- Только одна копия программы ----------

fn instance_addr() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], INSTANCE_PORT))
}

/// Спрашивает уже запущенную программу. Если она ответила, она сама покажет окно.
fn already_running() -> bool {
    let Ok(mut s) = TcpStream::connect_timeout(&instance_addr(), Duration::from_millis(400)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_millis(1500)));
    let mut buf = [0u8; 5];
    s.read_exact(&mut buf).is_ok() && &buf == b"AIHUB"
}

fn listen_instance(proxy: EventLoopProxy<UserEvent>) {
    let Ok(listener) = TcpListener::bind(instance_addr()) else { return };
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if let Ok(mut s) = stream {
                let _ = s.write_all(b"AIHUB");
                let _ = proxy.send_event(UserEvent::Show);
            }
        }
    });
}

// ---------- Автозапуск вместе с Windows ----------

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn autostart_get() -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN_KEY)
        .and_then(|k| k.get_value::<String, _>(APP_NAME))
        .is_ok()
}

fn autostart_set(on: bool) -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let Ok((key, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY) else {
        return false;
    };
    if on {
        let Ok(exe) = std::env::current_exe() else { return false };
        let value = format!("\"{}\" --tray", exe.display());
        key.set_value(APP_NAME, &value).is_ok()
    } else {
        match key.delete_value(APP_NAME) {
            Ok(()) => true,
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

// Таймеры: файл timers.txt (строка = id<TAB>время в мс)
fn load_timers() -> HashMap<String, u64> {
    let Ok(text) = std::fs::read_to_string(data_dir().join("timers.txt")) else {
        return HashMap::new();
    };
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .filter_map(|(id, ms)| Some((id.to_string(), ms.trim().parse::<u64>().ok()?)))
        .collect()
}

fn save_timers(timers: &HashMap<String, u64>) {
    let text: String = timers.iter().map(|(id, ms)| format!("{id}\t{ms}\n")).collect();
    let _ = std::fs::write(data_dir().join("timers.txt"), text);
}

/// Показывает окно в нужном месте или прячет его (None).
fn place(v: &WebView, r: Option<Rect>) {
    match r {
        Some(r) => {
            let _ = v.set_bounds(r);
            let _ = v.set_visible(true);
        }
        None => {
            let _ = v.set_visible(false);
        }
    }
}

fn is_dark(cfg: &Settings, window: &Window) -> bool {
    match cfg.theme.as_str() {
        "dark" => true,
        "light" => false,
        _ => window.theme() == WinTheme::Dark,
    }
}

fn clean_section(s: &str) -> String {
    match s {
        "look" | "translate" | "sites" | "accounts" | "custom" | "security" | "startup" | "updates" => s.to_string(),
        _ => String::new(),
    }
}

fn clean_name(name: &str) -> String {
    name.replace(['\t', '\n', '\r'], " ").trim().chars().take(40).collect()
}

/// Собирает список всех сайтов: встроенные, их вторые аккаунты, свои.
fn build_sites(accounts: &[Account]) -> (Vec<Site>, usize) {
    let mut sites = Vec::new();
    for (id, name, url, group) in BUILTIN {
        sites.push(Site {
            id: id.to_string(),
            name: name.to_string(),
            url: url.to_string(),
            group: group.to_string(),
            kind: Kind::Builtin,
            base: id.to_string(),
            profile: String::new(),
            badge: String::new(),
        });
        for a in accounts.iter().filter(|a| a.base == *id) {
            sites.push(Site {
                id: a.id.clone(),
                name: a.name.clone(),
                url: url.to_string(),
                group: group.to_string(),
                kind: Kind::Account,
                base: id.to_string(),
                profile: a.id.clone(),
                badge: String::new(),
            });
        }
    }
    let mut next_custom = 0usize;
    for (name, url) in load_custom() {
        sites.push(custom_site(next_custom, name, url));
        next_custom += 1;
    }
    renumber(&mut sites);
    (sites, next_custom)
}

/// Ставит цифры 2, 3, ... на иконки вторых аккаунтов.
fn renumber(sites: &mut [Site]) {
    let mut counts: HashMap<String, u32> = HashMap::new();
    for s in sites.iter_mut().filter(|s| s.kind == Kind::Account) {
        let c = counts.entry(s.base.clone()).or_insert(1);
        *c += 1;
        s.badge = c.to_string();
    }
}

fn custom_site(n: usize, name: String, url: String) -> Site {
    Site {
        id: format!("custom-{n}"),
        name,
        url,
        group: CUSTOM_GROUP.to_string(),
        kind: Kind::Custom,
        base: String::new(),
        profile: String::new(),
        badge: String::new(),
    }
}

const DOWNLOAD_PS: &str = r#"param([string]$Url,[string]$Out)
$ErrorActionPreference = 'Stop'
try {
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
  $ProgressPreference = 'SilentlyContinue'
  Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $Out
  exit 0
} catch { exit 1 }
"#;

const TRANSLATE_PS: &str = r#"param([string]$In,[string]$Out)
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$ProgressPreference = 'SilentlyContinue'
$enc = New-Object System.Text.UTF8Encoding($false)
$lines = [IO.File]::ReadAllLines($In, $enc)
$res = New-Object System.Collections.Generic.List[string]
foreach ($l in $lines) {
  $p = $l.Split("`t", 2)
  if ($p.Count -lt 2) { continue }
  try {
    $u = 'https://translate.googleapis.com/translate_a/single?client=gtx&sl=en&tl=ru&dt=t&q=' + [Uri]::EscapeDataString($p[1])
    $r = Invoke-WebRequest -UseBasicParsing -Uri $u -TimeoutSec 20
    $txt = [Text.Encoding]::UTF8.GetString($r.RawContentStream.ToArray())
    $res.Add($p[0] + "`t" + ($txt -replace "[\r\n]+", ' '))
  } catch { }
}
[IO.File]::WriteAllLines($Out, $res, $enc)
"#;

/// Запускает PowerShell-скрипт (он сохраняется в папку tools) и ждёт. true — если завершился без ошибки.
fn ps_run(name: &str, script: &str, args: &[&str]) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let dir = data_dir().join("tools");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(name);
        if std::fs::write(&path, script).is_err() {
            return false;
        }
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&path)
            .args(args)
            .creation_flags(0x0800_0000)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = (name, script, args);
        false
    }
}

/// Через пару секунд (когда эта копия закроется) запускает программу заново.
fn relaunch(exe: &std::path::Path, tray: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let script = "Start-Sleep -Seconds 3; $d = Split-Path $env:AIHUB_EXE; \
            if ($env:AIHUB_TRAY -eq '1') { Start-Process -FilePath $env:AIHUB_EXE -WorkingDirectory $d -ArgumentList '--tray' } \
            else { Start-Process -FilePath $env:AIHUB_EXE -WorkingDirectory $d }";
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
            .env("AIHUB_EXE", exe)
            .env("AIHUB_TRAY", if tray { "1" } else { "0" })
            .creation_flags(0x0800_0200)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, tray);
    }
}

/// Открывает ссылку в браузере по умолчанию (только https).
fn open_ext(url: &str) {
    if !catalog::ext_ok(url) {
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(0x0800_0000)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = url;
    }
}

fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_NAME)
}

/// Папка входов: общая для обычных сайтов, отдельная для каждого второго аккаунта.
fn profile_dir(profile: &str) -> PathBuf {
    if profile.is_empty() {
        data_dir()
    } else {
        data_dir().join("profiles").join(profile)
    }
}

// Свои сайты: файл custom_sites.txt (строка = название<TAB>адрес)
fn load_custom() -> Vec<(String, String)> {
    let Ok(text) = std::fs::read_to_string(data_dir().join("custom_sites.txt")) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(n, u)| (n.trim().to_string(), normalize_url(u)))
        .filter(|(n, u)| !n.is_empty() && !u.is_empty())
        .collect()
}

fn save_custom(sites: &[Site]) {
    let text: String = sites
        .iter()
        .filter(|s| s.kind == Kind::Custom)
        .map(|s| format!("{}\t{}\n", s.name, s.url))
        .collect();
    let _ = std::fs::write(data_dir().join("custom_sites.txt"), text);
}

// Вторые аккаунты: файл accounts.txt (строка = id<TAB>сайт<TAB>название)
fn load_accounts() -> Vec<Account> {
    let Ok(text) = std::fs::read_to_string(data_dir().join("accounts.txt")) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let mut p = line.split('\t');
            let (id, base, name) = (p.next()?, p.next()?, p.next()?);
            let id_ok = id.starts_with("acc-") && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
            let base_ok = BUILTIN.iter().any(|b| b.0 == base);
            (id_ok && base_ok).then(|| Account {
                id: id.to_string(),
                base: base.to_string(),
                name: clean_name(name),
            })
        })
        .collect()
}

fn save_accounts(accounts: &[Account]) {
    let text: String = accounts
        .iter()
        .map(|a| format!("{}\t{}\t{}\n", a.id, a.base, a.name))
        .collect();
    let _ = std::fs::write(data_dir().join("accounts.txt"), text);
}

/// Удаляет папки входов от аккаунтов, которые уже убраны.
fn cleanup_profiles(accounts: &[Account]) {
    let Ok(dir) = std::fs::read_dir(data_dir().join("profiles")) else {
        return;
    };
    for entry in dir.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !accounts.iter().any(|a| a.id == name) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

// Промты: файл prompts.txt (строка = название<TAB>текст, переносы строк записаны как \n)
fn load_prompts() -> Vec<Prompt> {
    let Ok(text) = std::fs::read_to_string(data_dir().join("prompts.txt")) else {
        return DEFAULT_PROMPTS
            .iter()
            .map(|(t, x)| Prompt { title: t.to_string(), text: x.to_string() })
            .collect();
    };
    text.lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(t, x)| Prompt { title: unescape_line(t), text: unescape_line(x) })
        .filter(|p| !p.text.trim().is_empty())
        .collect()
}

fn save_prompts(prompts: &[Prompt]) {
    let text: String = prompts
        .iter()
        .map(|p| format!("{}\t{}\n", escape_line(&p.title), escape_line(&p.text)))
        .collect();
    let _ = std::fs::write(data_dir().join("prompts.txt"), text);
}

fn escape_line(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\r', "")
        .replace('\n', "\\n")
}

fn unescape_line(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Превращает текст в строку JavaScript в кавычках.
pub fn js_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn normalize_url(url: &str) -> String {
    let url = url.trim();
    if url.is_empty() || url.contains(char::is_whitespace) {
        return String::new();
    }
    if url.starts_with("https://") || url.starts_with("http://") {
        url.to_string()
    } else {
        format!("https://{url}")
    }
}

fn window_size(window: &Window) -> (f64, f64) {
    let size = window.inner_size().to_logical::<f64>(window.scale_factor());
    (size.width, size.height)
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(w.max(1.0), h.max(1.0)).into(),
    }
}

// ======================= Скрипты для сайтов =======================

// Ищет на странице надпись о лимите со временем, когда он снимется.
// Возвращает это время (мс с 1970 года) или пустую строку.
const DETECT_JS: &str = r#"(function(){
  var txt=(document.body&&document.body.innerText)||''; if(!txt) return '';
  var key=/(limit|лимит|reset|сброс|try again|попробуйте|available again|снова доступ|upgrade|out of|remaining|осталось|left until)/i;
  var lines=txt.split('\n').filter(function(l){return l.length<400&&key.test(l)});
  for(var i=lines.length-1;i>=0;i--){
    var l=lines[i], h, mi=0, ap=null, m;
    if((m=l.match(/(?:in|через)\s+(\d+)\s*(hours?|hrs?|h|час\w*|ч)\b/i))) return String(Date.now()+m[1]*3600000);
    if((m=l.match(/(?:in|через)\s+(\d+)\s*(minutes?|mins?|мин\w*)/i))) return String(Date.now()+m[1]*60000);
    if((m=l.match(/(\d{1,2}):(\d{2})\s*([AaPp]\.?[Mm]\.?)?/))){h=+m[1];mi=+m[2];ap=m[3]}
    else if((m=l.match(/\b(\d{1,2})\s*([AaPp]\.?[Mm]\.?)(?![a-z])/))){h=+m[1];ap=m[2]}
    if(h===undefined) continue;
    if(ap){ap=ap.replace(/\./g,'').toLowerCase(); if(ap==='pm'&&h<12)h+=12; if(ap==='am'&&h===12)h=0;}
    if(h>23||mi>59) continue;
    var d=new Date(); d.setHours(h,mi,0,0); var t=d.getTime(), now=Date.now();
    if(t<now){ if(now-t>6*3600000) t+=86400000; else continue; }
    return String(t);
  }
  return '';
})()"#;

// Берёт выделенный текст. Если ничего не выделено — пробует найти последний ответ ИИ.
const GET_TEXT_JS: &str = r#"(function(){
  var s=String(window.getSelection()||'').trim();
  if(s) return s;
  var sels=['[data-message-author-role="assistant"]','.font-claude-response','.font-claude-message',
            'message-content','.ds-markdown','.markdown','.prose'];
  for(var i=0;i<sels.length;i++){
    var l=document.querySelectorAll(sels[i]);
    if(l.length){var t=(l[l.length-1].innerText||'').trim(); if(t) return t;}
  }
  return '';
})()"#;

// Вставляет текст в поле ввода сообщения. Если go — пробует нажать «Отправить».
const INSERT_JS: &str = r#"(function(t,go){
  function vis(e){var r=e.getBoundingClientRect();return r.width>0&&r.height>0}
  function editable(e){return e&&(e.tagName==='TEXTAREA'||e.isContentEditable||(e.tagName==='INPUT'&&e.type==='text'))}
  var el=document.activeElement;
  if(!editable(el)){
    el=null;
    var sels=['#prompt-textarea','div.ProseMirror[contenteditable="true"]','rich-textarea [contenteditable="true"]',
              'textarea','[contenteditable="true"]','input[type="text"]'];
    for(var i=0;i<sels.length&&!el;i++){
      var l=document.querySelectorAll(sels[i]);
      for(var j=l.length-1;j>=0;j--){if(vis(l[j])){el=l[j];break}}
    }
  }
  if(!el){alert('Не нашёл поле для сообщения. Нажмите в поле ввода и попробуйте ещё раз.');return}
  el.focus();
  var ok=false;
  try{ok=document.execCommand('insertText',false,t)}catch(e){}
  if(!ok){
    if(el.isContentEditable){el.textContent+=t}
    else{
      var p=el.tagName==='TEXTAREA'?HTMLTextAreaElement.prototype:HTMLInputElement.prototype;
      Object.getOwnPropertyDescriptor(p,'value').set.call(el,el.value+t);
    }
    el.dispatchEvent(new Event('input',{bubbles:true}));
  }
  if(go){
    setTimeout(function(){
      var bs=['button[data-testid="send-button"]','button[aria-label="Send message"]','button[aria-label*="Send"]',
              'button[aria-label*="send"]','button[aria-label*="Отправ"]','button[type="submit"]'];
      for(var i=0;i<bs.length;i++){
        var b=document.querySelector(bs[i]);
        if(b&&!b.disabled&&vis(b)){b.click();return}
      }
      var o={key:'Enter',code:'Enter',keyCode:13,which:13,bubbles:true,cancelable:true};
      el.dispatchEvent(new KeyboardEvent('keydown',o));
      el.dispatchEvent(new KeyboardEvent('keypress',o));
      el.dispatchEvent(new KeyboardEvent('keyup',o));
    },500);
  }
})(__TEXT__,__GO__);"#;

// Для заданий из расписания. Вставляет текст, нажимает «Отправить» и сообщает программе:
// send:1 — отправлено, send:2 — текст вставлен, но не ушёл, send:0 — не нашёл поле ввода.
const RUN_SEND_JS: &str = r#"(function(t){
  function post(m){try{window.ipc.postMessage(m)}catch(e){}}
  function vis(e){var r=e.getBoundingClientRect();return r.width>0&&r.height>0}
  function editable(e){return e&&(e.tagName==='TEXTAREA'||e.isContentEditable||(e.tagName==='INPUT'&&e.type==='text'))}
  function val(e){return (e.tagName==='TEXTAREA'||e.tagName==='INPUT')?e.value:(e.innerText||e.textContent||'')}
  var el=null, sels=['#prompt-textarea','div.ProseMirror[contenteditable="true"]','rich-textarea [contenteditable="true"]',
                     'textarea','[contenteditable="true"]','input[type="text"]'];
  for(var i=0;i<sels.length&&!el;i++){
    var l=document.querySelectorAll(sels[i]);
    for(var j=l.length-1;j>=0;j--){if(vis(l[j])&&editable(l[j])){el=l[j];break}}
  }
  if(!el){post('send:0');return}
  el.focus();
  var ok=false;
  try{ok=document.execCommand('insertText',false,t)}catch(e){}
  if(!ok){
    if(el.isContentEditable){el.textContent=t}
    else{
      var p=el.tagName==='TEXTAREA'?HTMLTextAreaElement.prototype:HTMLInputElement.prototype;
      Object.getOwnPropertyDescriptor(p,'value').set.call(el,t);
    }
    el.dispatchEvent(new Event('input',{bubbles:true}));
  }
  setTimeout(function(){
    var bs=['button[data-testid="send-button"]','button[aria-label="Send message"]','button[aria-label*="Send"]',
            'button[aria-label*="send"]','button[aria-label*="Отправ"]','button[type="submit"]'];
    var clicked=false;
    for(var i=0;i<bs.length&&!clicked;i++){
      var b=document.querySelector(bs[i]);
      if(b&&!b.disabled&&vis(b)){b.click();clicked=true}
    }
    if(!clicked){
      var o={key:'Enter',code:'Enter',keyCode:13,which:13,bubbles:true,cancelable:true};
      el.dispatchEvent(new KeyboardEvent('keydown',o));
      el.dispatchEvent(new KeyboardEvent('keypress',o));
      el.dispatchEvent(new KeyboardEvent('keyup',o));
    }
    setTimeout(function(){
      var stop=document.querySelector('button[aria-label*="Stop"],button[aria-label*="Останов"],button[data-testid*="stop"]');
      var gone=!document.contains(el)||val(el).trim()==='';
      post((gone||stop)?'send:1':'send:2');
    },3000);
  },700);
})(__TEXT__);"#;

// Проверяет, закончил ли ИИ отвечать, и забирает текст последнего ответа.
// Отвечает: poll:<1 если ИИ ещё пишет>\n<длина страницы>\n<текст ответа>
const RUN_POLL_JS: &str = r#"(function(){
  var busy=document.querySelector('button[aria-label*="Stop"],button[aria-label*="Останов"],button[data-testid*="stop"],[data-is-streaming="true"],.result-streaming')?1:0;
  var sels=['[data-message-author-role="assistant"]','.font-claude-response','.font-claude-message',
            'message-content','.ds-markdown','.markdown','.prose'];
  var text='';
  for(var i=0;i<sels.length&&!text;i++){
    var l=document.querySelectorAll(sels[i]);
    if(l.length) text=(l[l.length-1].innerText||'').trim();
  }
  var len=((document.body&&document.body.innerText)||'').length;
  try{window.ipc.postMessage('poll:'+busy+'\n'+len+'\n'+text.slice(0,30000))}catch(e){}
})();"#;

// Для «Диалога ИИ». Последний ответ ИИ на странице по разметке сайта (пусто, если разметка не подошла).
const DLG_LAST: &str = r#"function(){
  var sels=['[data-message-author-role="assistant"]','.font-claude-response','.font-claude-message',
            'message-content','.ds-markdown','.markdown','.prose'];
  for(var i=0;i<sels.length;i++){
    var l=document.querySelectorAll(sels[i]);
    if(l.length){var t=(l[l.length-1].innerText||'').trim(); if(t) return t;}
  }
  return '';
}"#;

/// Перед отправкой запоминаем, как выглядела страница, чтобы потом понять, что на ней появилось нового.
fn dlg_base_js(prompt: &str) -> String {
    format!(
        "window.__dlgBase=(document.body&&document.body.innerText)||'';window.__dlgPrompt={};window.__dlgOld=({DLG_LAST})();",
        js_str(prompt)
    )
}

/// Что сейчас на странице: идёт ли ответ, длина страницы, способ и новый ответ ИИ.
/// Если разметка сайта не подошла, новый ответ вычисляется как разница между страницей до и после отправки.
fn dlg_poll_js() -> String {
    format!(
        r#"(function(){{
  var busy=document.querySelector('button[aria-label*="Stop"],button[aria-label*="Останов"],button[data-testid*="stop"],[data-is-streaming="true"],.result-streaming')?1:0;
  var t=({DLG_LAST})(), mode='s';
  if(t&&t===(window.__dlgOld||'')) t='';
  if(!t){{
    mode='d';
    var cur=(document.body&&document.body.innerText)||'', base=window.__dlgBase;
    if(typeof base==='string'){{
      var n=Math.min(cur.length,base.length), p=0;
      while(p<n&&cur.charCodeAt(p)===base.charCodeAt(p)) p++;
      var m=Math.min(cur.length-p,base.length-p), q=0;
      while(q<m&&cur.charCodeAt(cur.length-1-q)===base.charCodeAt(base.length-1-q)) q++;
      t=cur.slice(p,cur.length-q).trim();
      var pr=(window.__dlgPrompt||'').trim();
      if(pr){{
        var tail=pr.slice(-30).trim(), i=tail?t.lastIndexOf(tail):-1;
        if(i>=0) t=t.slice(i+tail.length).trim();
      }}
      t=t.replace(/^(\s*(Copy|Копировать|Скопировать|Retry|Повторить|Edit|Изменить|Share|Поделиться)\s*\n)+/i,'').trim();
    }}
  }}
  var len=((document.body&&document.body.innerText)||'').length;
  return busy+'\n'+len+'\n'+mode+'\n'+t.slice(0,30000);
}})()"#
    )
}

// Последнее сообщение пользователя в открытом чате (чтобы перенести его другому ИИ при лимите).
const LAST_Q_JS: &str = r#"(function(){
  var sels=['[data-message-author-role="user"]','[data-testid="user-message"]','.font-user-message','user-query','.query-text','.human-message'];
  for(var i=0;i<sels.length;i++){
    var l=document.querySelectorAll(sels[i]);
    if(l.length){var t=(l[l.length-1].innerText||'').trim(); if(t) return t.slice(0,4000);}
  }
  return '';
})()"#;

// Кнопка ★: выделенный текст («1» и текст) или, если ничего не выделено, последний ответ ИИ («0» и текст).
const FAV_JS: &str = r#"(function(){
  var s=String(window.getSelection()||'').trim();
  if(s) return '1\n'+s.slice(0,30000);
  var sels=['[data-message-author-role="assistant"]','.font-claude-response','.font-claude-message',
            'message-content','.ds-markdown','.markdown','.prose'];
  for(var i=0;i<sels.length;i++){
    var l=document.querySelectorAll(sels[i]);
    if(l.length){var t=(l[l.length-1].innerText||'').trim(); if(t) return '0\n'+t.slice(0,30000);}
  }
  return '';
})()"#;

// Подключается к каждому сайту ИИ. Сообщает программе только две вещи:
// «пользователь что-то делает» (не чаще раза в 15 секунд) и «отправил сообщение».
// Текст сообщений никуда не передаётся.
const SITE_JS: &str = r#"(function(){
  try{ if(window.top!==window) return; }catch(e){ return; }
  if(window.__aihub) return; window.__aihub=1;
  function post(m){try{window.ipc.postMessage(m)}catch(e){}}
  var lastA=0,lastS=0,lastM=0;
  function act(){var n=Date.now(); if(n-lastA>15000){lastA=n;post('a')}}
  ['keydown','mousedown','wheel','touchstart'].forEach(function(ev){window.addEventListener(ev,act,true)});
  window.addEventListener('mousemove',function(){var n=Date.now(); if(n-lastM>5000){lastM=n;act()}},true);
  function sent(){var n=Date.now(); if(n-lastS>1500){lastS=n;post('s')}}
  function text(el){
    if(el.tagName==='TEXTAREA'||el.tagName==='INPUT') return el.value||'';
    return el.innerText||el.textContent||'';
  }
  window.addEventListener('keydown',function(e){
    if(e.key!=='Enter'||e.shiftKey||e.isComposing) return;
    var el=e.target; if(!el||!el.tagName) return;
    if((el.tagName==='TEXTAREA'||el.isContentEditable)&&text(el).trim()) sent();
  },true);
  window.addEventListener('click',function(e){
    var b=e.target&&e.target.closest&&e.target.closest('button,[role="button"]'); if(!b) return;
    var s=((b.getAttribute('aria-label')||'')+' '+(b.getAttribute('data-testid')||'')+' '+(b.getAttribute('title')||'')).toLowerCase();
    if(/send|submit|отправ/.test(s)&&!/feedback|отзыв/.test(s)) sent();
  },true);
})();"#;
