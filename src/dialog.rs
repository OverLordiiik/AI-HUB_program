// «Диалог ИИ»: два ИИ по очереди отвечают друг другу.
// Здесь только текст и разбор ответов страницы, окон и сайтов нет.

/// Сколько символов ответа передаём собеседнику (чтобы переписка не разрасталась).
pub const MAX_PASS: usize = 3000;
/// Допустимое число реплик за один диалог.
pub const MIN_TURNS: u32 = 2;
pub const MAX_TURNS: u32 = 20;

/// Превращает ответ страницы (JSON-строка в кавычках) в обычный текст.
pub fn unjson(s: &str) -> String {
    let s = s.trim();
    let Some(body) = s.strip_prefix('"') else { return String::new() };
    let mut out = String::new();
    let mut it = body.chars();
    let mut high: Option<u32> = None; // первая половина символа из пары 😀
    while let Some(c) = it.next() {
        if c == '"' {
            break;
        }
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('r') => {}
            Some('t') => out.push('\t'),
            Some('b') | Some('f') => {}
            Some('u') => {
                let hex: String = it.by_ref().take(4).collect();
                let Ok(n) = u32::from_str_radix(&hex, 16) else { continue };
                if (0xD800..0xDC00).contains(&n) {
                    high = Some(n);
                } else if (0xDC00..0xE000).contains(&n) {
                    if let Some(h) = high.take() {
                        let cp = 0x10000 + ((h - 0xD800) << 10) + (n - 0xDC00);
                        if let Some(ch) = char::from_u32(cp) {
                            out.push(ch);
                        }
                    }
                } else if let Some(ch) = char::from_u32(n) {
                    out.push(ch);
                }
            }
            Some(o) => out.push(o), // \" \\ \/
            None => break,
        }
    }
    out
}

pub struct Poll {
    pub busy: bool,
    pub mode: char,   // 's' — ответ найден по разметке сайта, 'd' — вычислен по тому, что появилось на странице
    pub sig: String,  // «отпечаток» страницы: по нему видно, что ответ изменился
    pub text: String, // последний ответ ИИ на странице
}

/// Разбирает то, что вернул скрипт проверки: "занят \n длина страницы \n способ \n текст ответа".
pub fn parse_poll(json: &str) -> Option<Poll> {
    let t = unjson(json);
    let mut it = t.splitn(4, '\n');
    let busy = it.next()? == "1";
    let len = it.next()?;
    let mode = it.next()?.chars().next().unwrap_or('s');
    let text = it.next().unwrap_or("").trim().to_string();
    Some(Poll { busy, mode, sig: format!("{len}|{text}"), text })
}

/// Обрезает слишком длинный текст.
pub fn clip(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= MAX_PASS {
        s.to_string()
    } else {
        let t: String = s.chars().take(MAX_PASS).collect();
        format!("{t}…")
    }
}

/// Первое сообщение: тема и правила игры.
pub fn opening(topic: &str) -> String {
    format!(
        "Давай проведём диалог на тему: «{}».\n\nТы разговариваешь с другим ИИ, а не с человеком. \
         Пиши коротко (не больше 100 слов): выскажи мысль и задай собеседнику один вопрос или возражение.",
        topic.trim()
    )
}

/// Ответ одного ИИ, который передаётся другому.
pub fn reply(name: &str, answer: &str) -> String {
    format!(
        "Собеседник ({name}) ответил:\n\n{}\n\nОтветь ему по существу и коротко (не больше 100 слов).",
        clip(answer)
    )
}

/// Готовая переписка для сохранения: (кто, что сказал).
pub fn transcript(log: &[(String, String)]) -> String {
    log.iter().map(|(who, text)| format!("{who}:\n{}", text.trim())).collect::<Vec<_>>().join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_strings() {
        assert_eq!(unjson(r#""привет\nмир \"x\" \\ A""#), "привет\nмир \"x\" \\ A");
        assert_eq!(unjson(r#""😀""#), "😀");
        assert_eq!(unjson("null"), "");
        assert_eq!(unjson(r#""""#), "");
    }

    #[test]
    fn poll_parse() {
        let p = parse_poll(r#""1\n1234\nd\nНачало ответа""#).unwrap();
        assert!(p.busy);
        assert_eq!(p.mode, 'd');
        assert_eq!(p.text, "Начало ответа");
        assert_eq!(p.sig, "1234|Начало ответа");
        let q = parse_poll(r#""0\n10\ns\n""#).unwrap();
        assert!(!q.busy && q.text.is_empty());
        assert!(parse_poll("null").is_none());
    }

    #[test]
    fn texts() {
        assert!(opening(" космос ").contains("«космос»"));
        assert!(reply("Claude", "да").contains("(Claude)"));
        assert!(clip(&"я".repeat(5000)).chars().count() <= MAX_PASS + 1);
        let t = transcript(&[("Claude".into(), "раз".into()), ("ChatGPT".into(), "два".into())]);
        assert_eq!(t, "Claude:\nраз\n\nChatGPT:\nдва");
    }
}
