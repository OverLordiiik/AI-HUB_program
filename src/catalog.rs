// Каталог плагинов и скиллов: сохранённый список (catalog.json) и проверки.
// Сам список скачивает скрытая страница-«рабочий» (см. WORKER_HTML в pages.rs),
// здесь только хранение, проверка «не устарел ли» и проверка ссылок.

use std::fs;
use std::path::Path;

/// Список считается устаревшим через 7 дней.
pub const STALE_MS: u64 = 7 * 24 * 3600 * 1000;
/// Больше этого размера сохранённый список быть не может (защита от мусора).
pub const MAX_BYTES: usize = 4_000_000;

/// Время последнего обновления из текста каталога: ищем "updated":число в начале.
pub fn updated_ms(text: &str) -> Option<u64> {
    let head: String = text.chars().take(200).collect();
    let pos = head.find("\"updated\":")? + "\"updated\":".len();
    let digits: String = head[pos..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// Похоже ли на настоящий каталог: объект с временем и списком.
pub fn valid(text: &str) -> bool {
    text.len() <= MAX_BYTES
        && text.starts_with('{')
        && text.ends_with('}')
        && text.contains("\"items\":[")
        && updated_ms(text).is_some()
}

/// Пора ли обновлять: каталога нет или он старше недели.
pub fn stale(text: Option<&str>, now: u64) -> bool {
    match text.and_then(updated_ms) {
        Some(t) => now.saturating_sub(t) > STALE_MS,
        None => true,
    }
}

/// Ссылку можно открывать в браузере: только https, без пробелов и кавычек.
pub fn ext_ok(url: &str) -> bool {
    url.len() <= 2500
        && url.starts_with("https://")
        && url.len() > 12
        && !url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '<' || c == '>' || c == '^' || c == '`')
}

pub fn load(path: &Path) -> Option<String> {
    let t = fs::read_to_string(path).ok()?;
    valid(&t).then_some(t)
}

pub fn save(path: &Path, text: &str) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, text).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "{\"updated\":1797162321621,\"failed\":[],\"items\":[{\"id\":\"cp:a\"}]}";

    #[test]
    fn time_and_valid() {
        assert_eq!(updated_ms(SAMPLE), Some(1797162321621));
        assert!(valid(SAMPLE));
        assert!(!valid("{\"updated\":1}"));
        assert!(!valid("мусор"));
        assert!(!valid("{\"items\":[]}"));
    }

    #[test]
    fn stale_rules() {
        let t: u64 = 1797162321621;
        assert!(!stale(Some(SAMPLE), t + 1000));
        assert!(stale(Some(SAMPLE), t + STALE_MS + 1));
        assert!(stale(None, t));
        assert!(stale(Some("{}"), t));
    }

    #[test]
    fn links() {
        assert!(ext_ok("https://github.com/anthropics/skills/tree/main/skills/pdf"));
        assert!(ext_ok("https://translate.google.com/?sl=en&tl=ru&op=translate&text=Hello%20world"));
        assert!(!ext_ok("http://example.com/a"));
        assert!(!ext_ok("file:///C:/Windows"));
        assert!(!ext_ok("https://a.com/ b"));
        assert!(!ext_ok("https://a.com/\"x"));
        assert!(!ext_ok("javascript:alert(1)"));
    }
}
