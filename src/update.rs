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


// ---------- Автообновление: скачанный файл и подмена программы ----------

use std::fs;
use std::path::{Path, PathBuf};

/// Ссылка на файл релиза годится для скачивания: только из релизов нашего репозитория.
pub fn asset_ok(repo: &str, url: &str) -> bool {
    crate::catalog::ext_ok(url)
        && !url.contains('\'')
        && url.starts_with(&format!("https://github.com/{repo}/releases/download/"))
        && url.to_ascii_lowercase().ends_with(".exe")
}

/// Где лежит скачанное обновление и записка, какой оно версии.
pub fn staged_dir(data: &Path) -> PathBuf {
    data.join("update")
}
pub fn staged_exe(data: &Path) -> PathBuf {
    staged_dir(data).join("AI-Hub-new.exe")
}
pub fn staged_note(data: &Path) -> PathBuf {
    staged_dir(data).join("version.txt")
}

/// Похоже ли на программу Windows: не меньше 1 МБ и начинается с «MZ».
pub fn looks_like_exe(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = fs::File::open(path) else { return false };
    let big = f.metadata().map(|m| m.len() >= 1_000_000).unwrap_or(false);
    let mut head = [0u8; 2];
    big && f.read_exact(&mut head).is_ok() && &head == b"MZ"
}

/// Версия скачанного обновления, если оно есть, целое и новее текущей.
pub fn staged_version(data: &Path, local: &str) -> Option<String> {
    let ver = fs::read_to_string(staged_note(data)).ok()?.trim().to_string();
    (newer(&ver, local) && looks_like_exe(&staged_exe(data))).then_some(ver)
}

/// Подменяет работающую программу новой. Запущенный exe нельзя перезаписать, но можно
/// переименовать: старый уходит в «.old», на его место копируется новый.
pub fn swap(current: &Path, new: &Path) -> Result<(), String> {
    let old = current.with_extension("old");
    let _ = fs::remove_file(&old);
    fs::rename(current, &old).map_err(|e| format!("не удалось переименовать старую программу: {e}"))?;
    if let Err(e) = fs::copy(new, current) {
        let _ = fs::remove_file(current);
        let _ = fs::rename(&old, current);
        return Err(format!("не удалось записать новую программу: {e}"));
    }
    Ok(())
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
    #[test]
    fn assets() {
        let ok = "https://github.com/ivan/ai-hub/releases/download/v1.0.0/AI-Hub.exe";
        assert!(asset_ok("ivan/ai-hub", ok));
        assert!(!asset_ok("ivan/other", ok));
        assert!(!asset_ok("ivan/ai-hub", "https://evil.com/ivan/ai-hub/releases/download/v1/AI-Hub.exe"));
        assert!(!asset_ok("ivan/ai-hub", "https://github.com/ivan/ai-hub/releases/download/v1/a.zip"));
        assert!(!asset_ok("ivan/ai-hub", "https://github.com/ivan/ai-hub/releases/download/v1/a'b.exe"));
    }

    #[test]
    fn swap_and_staged() {
        let dir = std::env::temp_dir().join(format!("aihub_upd_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(staged_dir(&dir)).unwrap();
        let mut big = b"MZ".to_vec();
        big.extend(vec![7u8; 1_100_000]);
        fs::write(staged_exe(&dir), &big).unwrap();
        assert!(looks_like_exe(&staged_exe(&dir)));
        fs::write(staged_note(&dir), "0.13.0\n").unwrap();
        assert_eq!(staged_version(&dir, "0.12.2").as_deref(), Some("0.13.0"));
        assert_eq!(staged_version(&dir, "0.13.0"), None);
        fs::write(dir.join("small.exe"), b"MZ123").unwrap();
        assert!(!looks_like_exe(&dir.join("small.exe")));
        let cur = dir.join("AI Hub.exe");
        fs::write(&cur, b"old program").unwrap();
        swap(&cur, &staged_exe(&dir)).unwrap();
        assert_eq!(fs::read(&cur).unwrap().len(), big.len());
        assert_eq!(fs::read(dir.join("AI Hub.old")).unwrap(), b"old program");
        // повторная подмена: старый .old заменяется
        swap(&cur, &staged_exe(&dir)).unwrap();
        // нет текущего файла — понятная ошибка
        assert!(swap(&dir.join("нет.exe"), &staged_exe(&dir)).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
