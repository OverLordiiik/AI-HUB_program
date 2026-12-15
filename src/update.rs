// Обновление программы через GitHub: сравнение версий и проверка адреса репозитория.
// Сам запрос к GitHub делает скрытая страница-«рабочий» (см. WORKER_HTML в pages.rs).

/// "v0.12.1" или "0.12" → (0, 12, 1). Всё после первой не-цифры в числе отбрасывается.
pub fn parse_ver(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let mut it = s.split('.').map(|p| {
        let d: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
        d.parse::<u32>().ok()
    });
    let a = it.next()??;
    let b = it.next().unwrap_or(Some(0))?;
    let c = it.next().unwrap_or(Some(0))?;
    Some((a, b, c))
}

/// Версия на GitHub новее установленной?
pub fn newer(remote: &str, local: &str) -> bool {
    match (parse_ver(remote), parse_ver(local)) {
        (Some(r), Some(l)) => r > l,
        _ => false,
    }
}

/// Приводит ввод пользователя к виду «владелец/название»
/// (можно вставить и целую ссылку на репозиторий).
pub fn repo_norm(s: &str) -> String {
    let mut t = s.trim();
    for p in ["https://github.com/", "http://github.com/", "github.com/", "www.github.com/"] {
        if let Some(r) = t.strip_prefix(p) {
            t = r;
            break;
        }
    }
    let t = t.trim_end_matches('/');
    let t = t.strip_suffix(".git").unwrap_or(t);
    // Если вставили ссылку на вложенную страницу (…/releases), оставляем первые две части.
    let parts: Vec<&str> = t.split('/').collect();
    if parts.len() > 2 {
        return format!("{}/{}", parts[0], parts[1]);
    }
    t.to_string()
}

/// Годится ли «владелец/название».
pub fn repo_ok(r: &str) -> bool {
    let parts: Vec<&str> = r.split('/').collect();
    r.len() <= 100
        && parts.len() == 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && *p != "."
                && *p != ".."
                && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        })
}

pub fn repo_url(repo: &str) -> String {
    format!("https://github.com/{repo}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse_ver("v0.12.1"), Some((0, 12, 1)));
        assert_eq!(parse_ver("0.12"), Some((0, 12, 0)));
        assert_eq!(parse_ver("1.0.0-beta"), Some((1, 0, 0)));
        assert_eq!(parse_ver("мусор"), None);
        assert!(newer("v0.12.1", "0.12.0"));
        assert!(newer("0.13.0", "0.12.9"));
        assert!(newer("1.0.0", "0.99.99"));
        assert!(!newer("0.12.0", "0.12.0"));
        assert!(!newer("0.11.1", "0.12.0"));
        assert!(!newer("abc", "0.12.0"));
        assert!(newer("0.12.10", "0.12.9"));
    }

    #[test]
    fn repos() {
        assert_eq!(repo_norm(" https://github.com/ivan/ai-hub/ "), "ivan/ai-hub");
        assert_eq!(repo_norm("github.com/ivan/ai-hub.git"), "ivan/ai-hub");
        assert_eq!(repo_norm("https://github.com/ivan/ai-hub/releases/tag/v1"), "ivan/ai-hub");
        assert_eq!(repo_norm("ivan/ai-hub"), "ivan/ai-hub");
        assert!(repo_ok("ivan/ai-hub"));
        assert!(repo_ok("a_b.c/d-e"));
        assert!(!repo_ok(""));
        assert!(!repo_ok("ivan"));
        assert!(!repo_ok("a/b/c"));
        assert!(!repo_ok("a/ b"));
        assert!(!repo_ok("a/../b"));
        assert!(!repo_ok("a/b\"c"));
    }
}
