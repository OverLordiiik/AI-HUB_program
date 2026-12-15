// Автоматический перевод описаний в каталоге (английский → русский).
// Запрос к переводчику делает PowerShell из Windows (см. TRANSLATE_PS в main.rs),
// здесь — только разбор ответа, подготовка текста и файл-кэш переводов.

use crate::dialog::unjson;
use std::fs;
use std::path::Path;

pub const MAX_BATCH: usize = 12; // сколько описаний за один заход
pub const MAX_TEXT: usize = 800; // длиннее не переводим (режем)
pub const MAX_CACHE: usize = 1500; // сколько переводов помним

/// Убирает из текста табуляции и переводы строк, режет по длине.
pub fn clean(s: &str) -> String {
    let t: String = s.chars().map(|c| if c == '\t' || c == '\n' || c == '\r' { ' ' } else { c }).collect();
    t.trim().chars().take(MAX_TEXT).collect()
}

/// Разбирает ответ переводчика: [[["перевод","оригинал",…],["продолжение","…",…]],null,"en",…]
/// и склеивает первые элементы вложенных списков в один текст.
pub fn parse_gtx(json: &str) -> Option<String> {
    let b: Vec<char> = json.chars().collect();
    let mut depth = 0i32;
    let mut elem = 0usize; // номер элемента внутри текущего списка третьего уровня
    let mut top = 0usize; // номер элемента внешнего списка: перевод лежит только в самом первом
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            '[' => {
                depth += 1;
                if depth == 3 {
                    elem = 0;
                }
            }
            ']' => depth -= 1,
            ',' if depth == 3 => elem += 1,
            ',' if depth == 1 => top += 1,
            '"' => {
                let start = i;
                i += 1;
                while i < b.len() && b[i] != '"' {
                    if b[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                if depth == 3 && elem == 0 && top == 0 {
                    let lit: String = b[start..(i + 1).min(b.len())].iter().collect();
                    out.push_str(&unjson(&lit));
                }
            }
            _ => {}
        }
        i += 1;
    }
    let out = out.trim().to_string();
    (!out.is_empty()).then_some(out)
}

/// Файл, который вернул PowerShell: строки «id<TAB>ответ-JSON». Возвращает (id, перевод).
pub fn parse_out(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let (id, json) = l.split_once('\t')?;
            let ru = parse_gtx(json)?;
            Some((id.trim().to_string(), clean(&ru)))
        })
        .collect()
}

/// Идентификатор годится для обмена со страницей и файлом (без табуляций и переводов строк).
pub fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 120 && !id.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Запрос страницы: строки «id<TAB>текст». Возвращает до MAX_BATCH пар.
pub fn parse_request(body: &str) -> Vec<(String, String)> {
    body.lines()
        .filter_map(|l| {
            let (id, text) = l.split_once('\t')?;
            let text = clean(text);
            (id_ok(id) && !text.is_empty()).then(|| (id.to_string(), text))
        })
        .take(MAX_BATCH)
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tr {
    pub id: String,
    pub orig: String, // английский текст, с которого переведено
    pub ru: String,
}

pub fn load(path: &Path) -> Vec<Tr> {
    let Ok(text) = fs::read_to_string(path) else { return Vec::new() };
    text.lines()
        .filter_map(|l| {
            let mut p = l.splitn(3, '\t');
            let (id, orig, ru) = (p.next()?, p.next()?, p.next()?);
            id_ok(id).then(|| Tr { id: id.into(), orig: orig.into(), ru: ru.into() })
        })
        .collect()
}

pub fn save(path: &Path, list: &[Tr]) {
    let skip = list.len().saturating_sub(MAX_CACHE);
    let text: String = list
        .iter()
        .skip(skip)
        .map(|t| format!("{}\t{}\t{}\n", t.id, clean(&t.orig), clean(&t.ru)))
        .collect();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(path, text);
}

/// Кладёт перевод в список (заменяет старый для того же id).
pub fn put(list: &mut Vec<Tr>, t: Tr) {
    list.retain(|x| x.id != t.id);
    list.push(t);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gtx_simple_and_multi() {
        let j = r#"[[["Привет, мир","Hello, world",null,null,10]],null,"en",null,null,null,1,[],[["en"],null,[1],["en"]]]"#;
        assert_eq!(parse_gtx(j).as_deref(), Some("Привет, мир"));
        let j2 = r#"[[["Первое предложение. ","First sentence. ",null,null,3],["Второе \"в кавычках\".","Second.",null,null,3]],null,"en"]"#;
        assert_eq!(parse_gtx(j2).as_deref(), Some("Первое предложение. Второе \"в кавычках\"."));
        assert_eq!(parse_gtx("[]"), None);
        assert_eq!(parse_gtx("мусор"), None);
    }

    #[test]
    fn gtx_escapes_and_commas() {
        let j = r#"[[["Один, два & три\nчетыре","One, two & three",null,null,1]],null,"en"]"#;
        assert_eq!(parse_gtx(j).as_deref(), Some("Один, два & три\nчетыре"));
    }

    #[test]
    fn out_and_request() {
        let out = "cp:a\t[[[\"Один\",\"One\"]],null,\"en\"]\ncp:b\tсломано\n";
        assert_eq!(parse_out(out), vec![("cp:a".to_string(), "Один".to_string())]);
        let req = parse_request("cp:a\tHello\tworld\n\tпусто\nbad id\tx\ncp:c\t  text  \n");
        assert_eq!(req, vec![("cp:a".to_string(), "Hello world".to_string()), ("cp:c".to_string(), "text".to_string())]);
        assert!(!id_ok("a b"));
        assert_eq!(parse_request(&"a\tx\n".repeat(30)).len(), MAX_BATCH);
    }

    #[test]
    fn cache_roundtrip() {
        let dir = std::env::temp_dir().join(format!("aihub_tr_{}", std::process::id()));
        let p = dir.join("tr.txt");
        let mut v = Vec::new();
        put(&mut v, Tr { id: "x".into(), orig: "Hello".into(), ru: "Привет".into() });
        put(&mut v, Tr { id: "y".into(), orig: "Bye".into(), ru: "Пока".into() });
        put(&mut v, Tr { id: "x".into(), orig: "Hello 2".into(), ru: "Привет 2".into() });
        save(&p, &v);
        let back = load(&p);
        assert_eq!(back.len(), 2);
        assert_eq!(back[1], Tr { id: "x".into(), orig: "Hello 2".into(), ru: "Привет 2".into() });
        let _ = std::fs::remove_dir_all(dir);
    }
}
