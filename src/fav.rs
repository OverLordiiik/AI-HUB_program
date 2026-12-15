// Избранное: сохранённые ответы и их фрагменты, заметки, теги.
// Здесь только данные и файл, окон нет.

use std::path::Path;

pub const MAX_FAVS: usize = 1000;
pub const MAX_TEXT: usize = 30_000;
pub const MAX_NOTE: usize = 2_000;
pub const MAX_TAGS: usize = 300;

#[derive(Clone, Debug, PartialEq)]
pub struct Fav {
    pub id: u64,       // когда сохранено (мс с 1970 года), он же номер
    pub site: String,  // id сайта (или второго аккаунта)
    pub url: String,   // адрес чата, откуда взят текст (может быть пустым)
    pub part: bool,    // true — выделенный фрагмент, false — ответ целиком
    pub tags: String,  // теги через запятую (пока вводятся вручную)
    pub note: String,  // заметка пользователя
    pub text: String,
}

/// Результат добавления.
#[derive(Debug, PartialEq)]
pub enum Added {
    New(u64),
    Already(u64),
}

/// Добавляет запись. Если точно такой же текст из этого сайта уже есть, ничего не дублирует.
pub fn add(list: &mut Vec<Fav>, site: &str, url: &str, part: bool, text: &str, now_ms: u64) -> Added {
    let text = cut(text, MAX_TEXT);
    if let Some(f) = list.iter().find(|f| f.site == site && f.text == text) {
        return Added::Already(f.id);
    }
    let mut id = now_ms;
    if let Some(last) = list.iter().map(|f| f.id).max() {
        if id <= last {
            id = last + 1;
        }
    }
    list.push(Fav {
        id,
        site: keep_id(site),
        url: url.to_string(),
        part,
        tags: String::new(),
        note: String::new(),
        text,
    });
    if list.len() > MAX_FAVS {
        list.remove(0);
    }
    Added::New(id)
}

/// Теги: через запятую, без повторов, не длиннее лимита.
pub fn clean_tags(s: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for t in s.split([',', ';', '\n']) {
        let t = t.trim().trim_start_matches('#').trim().to_lowercase();
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    let joined = out.join(", ");
    cut(&joined, MAX_TAGS)
}

pub fn cut(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect()
    }
}

pub fn load(path: &Path) -> Vec<Fav> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let mut v: Vec<Fav> = text
        .lines()
        .filter_map(|line| {
            let p: Vec<&str> = line.split('\t').collect();
            if p.len() < 7 {
                return None;
            }
            let url = unesc(p[2]);
            Some(Fav {
                id: p[0].parse().ok()?,
                site: keep_id(&unesc(p[1])),
                url: if url.starts_with("https://") && !url.contains(char::is_whitespace) { url } else { String::new() },
                part: p[3] == "1",
                tags: unesc(p[4]),
                note: unesc(p[5]),
                text: unesc(p[6]),
            })
        })
        .collect();
    if v.len() > MAX_FAVS {
        v.drain(..v.len() - MAX_FAVS);
    }
    v
}

pub fn save(path: &Path, list: &[Fav]) {
    let text: String = list
        .iter()
        .map(|f| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                f.id,
                esc(&f.site),
                esc(&f.url),
                f.part as u8,
                esc(&f.tags),
                esc(&f.note),
                esc(&f.text)
            )
        })
        .collect();
    let _ = std::fs::write(path, text);
}

/// Для страницы: новые сверху.
pub fn json(list: &[Fav]) -> String {
    let items: Vec<String> = list
        .iter()
        .rev()
        .map(|f| {
            format!(
                "{{\"id\":{},\"site\":{},\"url\":{},\"part\":{},\"tags\":{},\"note\":{},\"text\":{}}}",
                f.id,
                crate::js_str(&f.site),
                crate::js_str(&f.url),
                f.part,
                crate::js_str(&f.tags),
                crate::js_str(&f.note),
                crate::js_str(&f.text)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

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

    #[test]
    fn add_and_dedupe() {
        let mut v = Vec::new();
        assert_eq!(add(&mut v, "claude", "https://claude.ai/chat/1", false, " текст ", 100), Added::New(100));
        assert_eq!(add(&mut v, "claude", "", false, "текст", 200), Added::Already(100));
        // тот же текст у другого ИИ — отдельная запись; номер всегда растёт
        assert_eq!(add(&mut v, "chatgpt", "", true, "текст", 50), Added::New(101));
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn tags() {
        assert_eq!(clean_tags(" #Код, код ;Идеи\nИдеи,, "), "код, идеи");
        assert_eq!(clean_tags(""), "");
    }

    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join("aihub-test-fav");
        let _ = std::fs::create_dir_all(&dir);
        let mut v = Vec::new();
        add(&mut v, "claude", "https://claude.ai/chat/1", true, "строка 1\nстрока 2\tтаб \\ слэш", 5);
        v[0].note = "заметка\nс переносом".into();
        v[0].tags = "код, идеи".into();
        save(&dir.join("f.txt"), &v);
        assert_eq!(load(&dir.join("f.txt")), v);
        assert!(json(&v).contains("\"part\":true"));
        assert!(cut(&"я".repeat(40_000), MAX_TEXT).chars().count() == MAX_TEXT);
    }
}
