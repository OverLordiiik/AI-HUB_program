// Статистика: сколько времени и сообщений в каждом ИИ по дням,
// и история проверок «работает ли сервис».
// Здесь нет ничего про окна — только подсчёты и файлы.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

/// Сколько дней хранится статистика и история проверок.
pub const KEEP_DAYS: i64 = 130;
pub const KEEP_STATUS_MS: u64 = 7 * 86_400_000;

/// Если пользователь ничего не трогал дольше этого, время дальше не идёт.
const MAX_GAP_SECS: u64 = 120;
/// Сколько засчитать за первое движение после перерыва.
const FIRST_SECS: u64 = 15;

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Day {
    pub secs: u64,
    pub msgs: u64,
    pub limits: u64,
}

#[derive(Default)]
pub struct Stats {
    pub days: HashMap<(String, String), Day>, // (дата ГГГГ-ММ-ДД, id сайта)
    dirty: bool,
    pub version: u64, // растёт при каждом изменении (чтобы знать, пора ли обновить страницу)
    last: Option<(String, u64)>, // где и когда пользователь был активен в последний раз
}

impl Stats {
    /// Файл stats.txt: строка = дата<TAB>id<TAB>секунды<TAB>сообщения<TAB>лимиты.
    /// Строки старше cutoff (дата) отбрасываются.
    pub fn load(path: &Path, cutoff: &str) -> Stats {
        let mut s = Stats::default();
        let Ok(text) = std::fs::read_to_string(path) else {
            return s;
        };
        for line in text.lines() {
            let p: Vec<&str> = line.split('\t').collect();
            if p.len() < 5 || p[0].len() != 10 || p[0] < cutoff || p[1].is_empty() {
                continue;
            }
            let num = |x: &str| x.trim().parse::<u64>().unwrap_or(0);
            let d = s.days.entry((p[0].to_string(), p[1].to_string())).or_default();
            d.secs += num(p[2]);
            d.msgs += num(p[3]);
            d.limits += num(p[4]);
        }
        s
    }

    pub fn save(&mut self, path: &Path) {
        if !self.dirty {
            return;
        }
        let mut keys: Vec<&(String, String)> = self.days.keys().collect();
        keys.sort();
        let text: String = keys
            .into_iter()
            .map(|k| {
                let d = self.days[k];
                format!("{}\t{}\t{}\t{}\t{}\n", k.0, k.1, d.secs, d.msgs, d.limits)
            })
            .collect();
        if std::fs::write(path, text).is_ok() {
            self.dirty = false;
        }
    }

    fn day(&mut self, date: &str, id: &str) -> &mut Day {
        self.dirty = true;
        self.version += 1;
        self.days.entry((date.to_string(), id.to_string())).or_default()
    }

    /// Пользователь что-то делает на сайте (страница сообщает не чаще раза в 15 секунд).
    /// Засчитываем время с прошлого сигнала, если он был на этом же сайте и недавно.
    pub fn activity(&mut self, date: &str, id: &str, now_ms: u64) {
        let add = match &self.last {
            Some((last_id, t)) if last_id == id && now_ms >= *t => {
                let gap = (now_ms - t) / 1000;
                if gap <= MAX_GAP_SECS { gap } else { FIRST_SECS }
            }
            _ => FIRST_SECS,
        };
        self.last = Some((id.to_string(), now_ms));
        if add > 0 {
            self.day(date, id).secs += add;
        }
    }

    /// Пользователь ушёл со страницы (блокировка, трей): следующий сигнал начнёт отсчёт заново.
    pub fn pause(&mut self) {
        self.last = None;
    }

    pub fn sent(&mut self, date: &str, id: &str) {
        self.day(date, id).msgs += 1;
    }

    pub fn limit(&mut self, date: &str, id: &str) {
        self.day(date, id).limits += 1;
    }

    /// [["2026-12-06","chatgpt",секунды,сообщения,лимиты],...]
    pub fn json(&self) -> String {
        let mut keys: Vec<&(String, String)> = self.days.keys().collect();
        keys.sort();
        let items: Vec<String> = keys
            .into_iter()
            .map(|k| {
                let d = self.days[k];
                format!("[\"{}\",\"{}\",{},{},{}]", safe(&k.0), safe(&k.1), d.secs, d.msgs, d.limits)
            })
            .collect();
        format!("[{}]", items.join(","))
    }
}

// ======================= Проверка сервисов =======================

#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub t: u64,     // когда проверили (мс с 1970 года)
    pub id: String, // какой сайт
    pub ping: i64,  // за сколько мс ответил сайт, -1 — не ответил
    pub ind: String, // официальный статус: none/minor/major/critical/maintenance, "" — неизвестен
}

impl Check {
    /// Работал ли сервис в момент проверки.
    pub fn up(&self) -> bool {
        self.ping >= 0 && self.ind != "major" && self.ind != "critical"
    }
}

#[derive(Default)]
pub struct StatusLog {
    pub list: Vec<Check>,
}

impl StatusLog {
    /// Файл status_history.txt: строка = время<TAB>id<TAB>мс<TAB>статус.
    pub fn load(path: &Path, now: u64) -> StatusLog {
        let mut log = StatusLog::default();
        if let Ok(text) = std::fs::read_to_string(path) {
            for line in text.lines() {
                let p: Vec<&str> = line.split('\t').collect();
                if p.len() < 4 {
                    continue;
                }
                let (Ok(t), Ok(ping)) = (p[0].parse::<u64>(), p[2].parse::<i64>()) else { continue };
                if t + KEEP_STATUS_MS < now || t > now + 86_400_000 {
                    continue;
                }
                log.list.push(Check { t, id: p[1].to_string(), ping, ind: clean_ind(p[3]) });
            }
        }
        // Переписываем файл без старых строк, чтобы он не рос бесконечно.
        let text: String = log.list.iter().map(line_of).collect();
        let _ = std::fs::write(path, text);
        log
    }

    pub fn add(&mut self, path: &Path, checks: Vec<Check>) {
        if let Some(now) = checks.first().map(|c| c.t) {
            self.list.retain(|c| c.t + KEEP_STATUS_MS >= now);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let text: String = checks.iter().map(line_of).collect();
            let _ = f.write_all(text.as_bytes());
        }
        self.list.extend(checks);
    }

    /// Сводка для страницы статистики: по каждому сервису последний результат,
    /// точки за сутки и доля времени, когда он работал.
    pub fn json(&self, ids: &[(String, String, bool)], now: u64) -> String {
        let day_ago = now.saturating_sub(86_400_000);
        let items: Vec<String> = ids
            .iter()
            .map(|(id, name, official)| {
                let all: Vec<&Check> = self.list.iter().filter(|c| c.id == *id).collect();
                let day: Vec<&Check> = all.iter().copied().filter(|c| c.t >= day_ago).collect();
                let pct = |v: &[&Check]| {
                    if v.is_empty() {
                        "null".to_string()
                    } else {
                        let up = v.iter().filter(|c| c.up()).count() as f64;
                        format!("{:.1}", up * 100.0 / v.len() as f64)
                    }
                };
                let pts: Vec<String> = day.iter().map(|c| format!("[{},{}]", c.t, c.ping)).collect();
                let (last_t, ping, ind) = match all.last() {
                    Some(c) => (c.t, c.ping, c.ind.as_str()),
                    None => (0, -1, ""),
                };
                format!(
                    "{{\"id\":\"{}\",\"name\":{},\"official\":{},\"last\":{},\"ping\":{},\"ind\":\"{}\",\"up24\":{},\"up7\":{},\"pts\":[{}]}}",
                    safe(id),
                    crate::js_str(name),
                    official,
                    last_t,
                    ping,
                    ind,
                    pct(&day),
                    pct(&all),
                    pts.join(",")
                )
            })
            .collect();
        format!("[{}]", items.join(","))
    }
}

fn line_of(c: &Check) -> String {
    format!("{}\t{}\t{}\t{}\n", c.t, c.id, c.ping, c.ind)
}

/// Оставляет от статуса только известные слова (он приходит из интернета).
pub fn clean_ind(s: &str) -> String {
    match s.trim() {
        x @ ("none" | "minor" | "major" | "critical" | "maintenance") => x.to_string(),
        _ => String::new(),
    }
}

/// Разбирает ответ проверки: "id,мс,статус;id,мс,статус;..."
pub fn parse_checks(text: &str, now: u64, known: impl Fn(&str) -> bool) -> Vec<Check> {
    text.split(';')
        .filter_map(|part| {
            let mut p = part.split(',');
            let id = p.next()?.trim();
            let ping = p.next()?.trim().parse::<i64>().ok()?;
            let ind = clean_ind(p.next().unwrap_or(""));
            known(id).then(|| Check { t: now, id: id.to_string(), ping: ping.clamp(-1, 60_000), ind })
        })
        .collect()
}

/// Для строк, которые точно состоят из простых символов (id, даты).
fn safe(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_counts_time() {
        let mut s = Stats::default();
        s.activity("2026-12-06", "claude", 1_000_000);
        s.activity("2026-12-06", "claude", 1_030_000); // +30 с
        s.activity("2026-12-06", "claude", 1_400_000); // перерыв больше 2 минут: +15
        s.activity("2026-12-06", "chatgpt", 1_410_000); // другой сайт: +15
        s.sent("2026-12-06", "claude");
        s.limit("2026-12-06", "claude");
        let c = s.days[&("2026-12-06".to_string(), "claude".to_string())];
        assert_eq!(c, Day { secs: 15 + 30 + 15, msgs: 1, limits: 1 });
        assert_eq!(s.days[&("2026-12-06".to_string(), "chatgpt".to_string())].secs, 15);
    }

    #[test]
    fn save_load_roundtrip() {
        let dir = std::env::temp_dir().join("aihub-test-stats");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("stats.txt");
        let mut s = Stats::default();
        s.sent("2026-01-01", "old");
        s.sent("2026-12-06", "claude");
        s.save(&path);
        let l = Stats::load(&path, "2026-06-01");
        assert_eq!(l.days.len(), 1);
        assert!(l.json().contains("[\"2026-12-06\",\"claude\",0,1,0]"));
    }

    #[test]
    fn checks_parse_and_json() {
        let now = 10 * 86_400_000;
        let v = parse_checks("claude,120,none;evil,1,none;chatgpt,-1,<b>", now, |id| id != "evil");
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].ind, "");
        assert!(!v[1].up());
        let dir = std::env::temp_dir().join("aihub-test-stats");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("status.txt");
        let _ = std::fs::remove_file(&path);
        let mut log = StatusLog::default();
        log.add(&path, v);
        let log = StatusLog::load(&path, now);
        assert_eq!(log.list.len(), 2);
        let j = log.json(&[("claude".into(), "Claude".into(), true)], now);
        assert!(j.contains("\"up24\":100.0"), "{j}");
        assert!(j.contains("\"ind\":\"none\""));
    }
}
