// Расписание: задания «отправить ИИ такой-то текст в такое-то время»
// и копилка полученных ответов. Здесь только данные и файлы, окон нет.

use std::path::Path;

pub const MAX_ANSWERS: usize = 200;
pub const MAX_ANSWER_CHARS: usize = 30_000;
pub const MAX_TASKS: usize = 50;
/// Если компьютер проспал время задания дольше этого, задание пропускается, а не запускается внезапно.
pub const LATE_MINUTES: u32 = 120;

#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub id: String,
    pub site: String,  // id сайта (или второго аккаунта)
    pub days: u8,      // биты 0..6 = пн..вс; 0 = один раз
    pub time: String,  // "ЧЧ:ММ"
    pub on: bool,
    pub last: String,  // дата последнего запуска ГГГГ-ММ-ДД (или пусто)
    pub title: String,
    pub text: String,
    pub chat: String,  // адрес конкретного чата; пусто — каждый раз новый чат
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub id: u64,       // когда получен (мс с 1970 года)
    pub title: String, // название задания
    pub site: String,
    pub status: String, // ok / empty / nofield / timeout / missed
    pub q: String,
    pub a: String,
}

#[derive(Debug, PartialEq)]
pub enum Due {
    No,
    Run,
    Missed,
}

/// "09:30" -> минуты от начала суток
pub fn parse_time(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Пора ли запускать задание. date — сегодня, wd — день недели (пн = 0), minutes — минуты от начала суток.
pub fn due(t: &Task, date: &str, wd: u32, minutes: u32) -> Due {
    if !t.on || t.last == date {
        return Due::No;
    }
    if t.days != 0 && t.days & (1 << wd) == 0 {
        return Due::No;
    }
    let Some(at) = parse_time(&t.time) else { return Due::No };
    if minutes < at {
        return Due::No;
    }
    if minutes - at > LATE_MINUTES {
        Due::Missed
    } else {
        Due::Run
    }
}

/// Адрес сайта без «https://», «www.» и всего после названия сайта: "chatgpt.com".
fn host(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let h = rest.split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
    h.strip_prefix("www.").unwrap_or(&h).to_string()
}

fn path(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let p = rest.find('/').map(|i| &rest[i..]).unwrap_or("/");
    let p = p.trim_end_matches('/');
    if p.is_empty() { "/".to_string() } else { p.to_string() }
}

/// Годится ли адрес как «конкретный чат» этого сайта: тот же сайт, https и это не стартовая страница.
pub fn chat_ok(chat: &str, site_url: &str) -> bool {
    if chat.is_empty() || chat.len() > 500 || !chat.starts_with("https://") || chat.contains(char::is_whitespace) {
        return false;
    }
    if host(chat) != host(site_url) {
        return false;
    }
    let p = path(chat);
    p != "/" && p != path(site_url) && !["/app", "/chat", "/new"].contains(&p.as_str())
}

/// Если время на сегодня уже прошло, то сегодня задание не запускаем.
pub fn initial_last(time: &str, date: &str, minutes: u32) -> String {
    match parse_time(time) {
        Some(at) if minutes >= at => date.to_string(),
        _ => String::new(),
    }
}

// ---------- Файлы ----------

pub fn load_tasks(path: &Path) -> Vec<Task> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    text.lines()
        .filter_map(|line| {
            let p: Vec<&str> = line.split('\t').collect();
            if p.len() < 8 {
                return None;
            }
            let chat = p.get(8).map(|c| unesc(c)).unwrap_or_default();
            let task = Task {
                id: keep_id(p[0]),
                site: keep_id(&unesc(p[1])),
                days: p[2].parse::<u8>().unwrap_or(0) & 0x7f,
                time: unesc(p[3]),
                on: p[4] == "1",
                last: unesc(p[5]),
                title: unesc(p[6]),
                text: unesc(p[7]),
                chat: if chat.starts_with("https://") && chat.len() <= 500 && !chat.contains(char::is_whitespace) { chat } else { String::new() },
            };
            (!task.id.is_empty() && parse_time(&task.time).is_some() && !task.text.trim().is_empty()).then_some(task)
        })
        .take(MAX_TASKS)
        .collect()
}

pub fn save_tasks(path: &Path, tasks: &[Task]) {
    let text: String = tasks
        .iter()
        .map(|t| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                t.id,
                esc(&t.site),
                t.days,
                esc(&t.time),
                t.on as u8,
                esc(&t.last),
                esc(&t.title),
                esc(&t.text),
                esc(&t.chat)
            )
        })
        .collect();
    let _ = std::fs::write(path, text);
}

pub fn load_answers(path: &Path) -> Vec<Answer> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let mut v: Vec<Answer> = text
        .lines()
        .filter_map(|line| {
            let p: Vec<&str> = line.split('\t').collect();
            if p.len() < 6 {
                return None;
            }
            Some(Answer {
                id: p[0].parse().ok()?,
                title: unesc(p[1]),
                site: keep_id(&unesc(p[2])),
                status: keep_id(p[3]),
                q: unesc(p[4]),
                a: unesc(p[5]),
            })
        })
        .collect();
    if v.len() > MAX_ANSWERS {
        v.drain(..v.len() - MAX_ANSWERS);
    }
    v
}

pub fn save_answers(path: &Path, answers: &[Answer]) {
    let text: String = answers
        .iter()
        .map(|a| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                a.id,
                esc(&a.title),
                esc(&a.site),
                a.status,
                esc(&a.q),
                esc(&a.a)
            )
        })
        .collect();
    let _ = std::fs::write(path, text);
}

/// Обрезает слишком длинный ответ, чтобы файл не раздувался.
pub fn cut(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= MAX_ANSWER_CHARS {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(MAX_ANSWER_CHARS).collect();
        t.push_str("\n… (ответ длиннее, остальное смотрите в чате на сайте)");
        t
    }
}

// ---------- Для страницы расписания ----------

pub fn tasks_json(tasks: &[Task]) -> String {
    let items: Vec<String> = tasks
        .iter()
        .map(|t| {
            format!(
                "{{\"id\":{},\"site\":{},\"days\":{},\"time\":{},\"on\":{},\"last\":{},\"title\":{},\"text\":{},\"chat\":{}}}",
                crate::js_str(&t.id),
                crate::js_str(&t.site),
                t.days,
                crate::js_str(&t.time),
                t.on,
                crate::js_str(&t.last),
                crate::js_str(&t.title),
                crate::js_str(&t.text),
                crate::js_str(&t.chat)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

pub fn answers_json(answers: &[Answer]) -> String {
    // новые сверху
    let items: Vec<String> = answers
        .iter()
        .rev()
        .map(|a| {
            format!(
                "{{\"id\":{},\"title\":{},\"site\":{},\"status\":{},\"q\":{},\"a\":{}}}",
                a.id,
                crate::js_str(&a.title),
                crate::js_str(&a.site),
                crate::js_str(&a.status),
                crate::js_str(&a.q),
                crate::js_str(&a.a)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Оставляет в идентификаторе только безопасные символы.
fn keep_id(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect()
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\r', "").replace('\n', "\\n")
}

fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(o) => out.push(o),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(days: u8, time: &str, last: &str) -> Task {
        Task { id: "1".into(), site: "claude".into(), days, time: time.into(), on: true, last: last.into(), title: "t".into(), text: "привет".into(), chat: String::new() }
    }

    #[test]
    fn due_logic() {
        let d = "2026-12-06";
        // каждый день, ещё рано
        assert_eq!(due(&task(0b1111111, "09:00", ""), d, 6, 8 * 60 + 59), Due::No);
        // время пришло
        assert_eq!(due(&task(0b1111111, "09:00", ""), d, 6, 9 * 60), Due::Run);
        assert_eq!(due(&task(0b1111111, "09:00", ""), d, 6, 10 * 60 + 30), Due::Run);
        // проспали
        assert_eq!(due(&task(0b1111111, "09:00", ""), d, 6, 11 * 60 + 1), Due::Missed);
        // уже запускали сегодня
        assert_eq!(due(&task(0b1111111, "09:00", d), d, 6, 9 * 60 + 1), Due::No);
        // не тот день недели (воскресенье = 6, задание пн-пт)
        assert_eq!(due(&task(0b0011111, "09:00", ""), d, 6, 9 * 60 + 1), Due::No);
        assert_eq!(due(&task(0b0011111, "09:00", ""), d, 2, 9 * 60 + 1), Due::Run);
        // один раз (days = 0)
        assert_eq!(due(&task(0, "09:00", ""), d, 3, 9 * 60 + 1), Due::Run);
        // выключено
        let mut t = task(0, "09:00", "");
        t.on = false;
        assert_eq!(due(&t, d, 3, 9 * 60 + 1), Due::No);
    }

    #[test]
    fn chat_urls() {
        let site = "https://claude.ai";
        assert!(chat_ok("https://claude.ai/chat/abc-123", site));
        assert!(chat_ok("https://www.claude.ai/chat/abc", site));
        assert!(!chat_ok("https://claude.ai/", site));
        assert!(!chat_ok("https://claude.ai/new", site));
        assert!(!chat_ok("https://evil.com/chat/abc", site));
        assert!(!chat_ok("https://claude.ai.evil.com/chat/abc", site));
        assert!(!chat_ok("http://claude.ai/chat/abc", site));
        assert!(!chat_ok("https://claude.ai/chat/a b", site));
        assert!(chat_ok("https://gemini.google.com/app/1a2b", "https://gemini.google.com"));
        assert!(!chat_ok("https://gemini.google.com/app", "https://gemini.google.com"));
    }

    #[test]
    fn time_parse() {
        assert_eq!(parse_time("07:05"), Some(425));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("abc"), None);
        assert_eq!(initial_last("09:00", "2026-12-06", 9 * 60), "2026-12-06");
        assert_eq!(initial_last("09:00", "2026-12-06", 8 * 60), "");
    }

    #[test]
    fn files_roundtrip() {
        let dir = std::env::temp_dir().join("aihub-test-sched");
        let _ = std::fs::create_dir_all(&dir);
        let mut t = task(0b0000011, "21:30", "2026-12-05");
        t.text = "строка 1\nстрока 2\tс табом \\ слэш".into();
        t.title = "Новости".into();
        t.chat = "https://claude.ai/chat/abc-123".into();
        save_tasks(&dir.join("t.txt"), &[t.clone()]);
        assert_eq!(load_tasks(&dir.join("t.txt")), vec![t]);

        let a = Answer { id: 5, title: "Новости".into(), site: "claude".into(), status: "ok".into(), q: "в?".into(), a: "ответ\nвторая".into() };
        save_answers(&dir.join("a.txt"), &[a.clone()]);
        assert_eq!(load_answers(&dir.join("a.txt")), vec![a.clone()]);
        assert!(answers_json(&[a]).contains("\"status\":\"ok\""));
        assert!(cut(&"я".repeat(40_000)).chars().count() < 30_100);
    }
}
