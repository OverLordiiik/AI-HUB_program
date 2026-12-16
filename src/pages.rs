// Внешний вид своих страниц: панель слева, настройки, промты,
// строка «Спросить оба ИИ» и экран PIN-кода.

use std::collections::HashMap;

use crate::{
    Kind, Panel, Prompt, Settings, Site, ACCENTS, APP_VERSION, BUILTIN, CUSTOM_GROUP, GROUPS,
    CATALOG, GITHUB, LIBRARY, SCHEDULE, SETTINGS, STATS, THEMES, TRANSLATORS,
};

const ICON_SVG: &str = include_str!("../assets/icon.svg");

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn domain_of(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    rest.split(['/', '?', '#']).next().unwrap_or("").to_string()
}

fn favicon(url: &str) -> String {
    format!(
        "https://www.google.com/s2/favicons?domain={}&amp;sz=64",
        esc(&domain_of(url))
    )
}

fn theme_name(dark: bool) -> &'static str {
    if dark { "dark" } else { "light" }
}

// Цвета для тёмной и светлой темы (общие для всех своих страниц).
const THEME_CSS: &str = r#"
html[data-theme=dark]{--bg:#141519;--panel:#1b1c21;--card:#202228;--hover:#2a2c34;--active:#32343e;--text:#c9cbd3;--muted:#7f8390;--strong:#ffffff;--line:#2b2d35;--input:#17181c}
html[data-theme=light]{--bg:#eef0f4;--panel:#f7f8fa;--card:#ffffff;--hover:#e6e8ee;--active:#dcdfe7;--text:#3a3d47;--muted:#868a96;--strong:#111318;--line:#dfe2e8;--input:#f4f5f8}
"#;

fn page(template: &str, dark: bool, accent: &str) -> String {
    template
        .replace("__THEME_CSS__", THEME_CSS)
        .replace("__THEME__", theme_name(dark))
        .replace("__ACCENT__", accent)
}

// ============================ Панель слева ============================

pub fn sidebar_html(
    sites: &[Site],
    cfg: &Settings,
    dark: bool,
    active: &str,
    right: Option<&str>,
    panel: Panel,
    pin_set: bool,
    timers: &HashMap<String, u64>,
) -> String {
    let mut items = String::new();
    for group in GROUPS {
        let list: Vec<&Site> = sites
            .iter()
            .filter(|s| s.group == *group && !cfg.hidden.contains(&s.base))
            .filter(|s| s.kind != Kind::Builtin || !cfg.hidden.contains(&s.id))
            .collect();
        if list.is_empty() {
            continue;
        }
        items.push_str(&format!("<div class=\"group\">{}</div>", esc(group)));
        for s in list {
            let letter = s.name.chars().next().unwrap_or('?').to_uppercase().to_string();
            let (menu, hint) = match s.kind {
                Kind::Builtin => ("addAcc(this)", format!("{} (правый клик — второй аккаунт)", s.name)),
                Kind::Account => ("removeAcc(this)", format!("{} (правый клик — убрать аккаунт)", s.name)),
                Kind::Custom => ("removeSite(this)", format!("{} (правый клик — убрать)", s.name)),
            };
            let class = if s.id == active {
                " active"
            } else if Some(s.id.as_str()) == right {
                " active2"
            } else {
                ""
            };
            let badge = if s.badge.is_empty() {
                String::new()
            } else {
                format!("<span class=\"badge\">{}</span>", esc(&s.badge))
            };
            let badge = match timers.get(&s.id) {
                Some(until) => format!("{badge}<span class=\"tmr\" data-until=\"{until}\"></span>"),
                None => badge,
            };
            items.push_str(&format!(
                "<button class=\"site{class}\" id=\"{id}\" data-name=\"{name}\" title=\"{hint}\" \
                 onclick=\"openSite(this.id)\" oncontextmenu=\"event.preventDefault();{menu}\">\
                 <span class=\"iw\"><span class=\"icon\"><img src=\"{fav}\" \
                 onerror=\"this.replaceWith(document.createTextNode('{letter}'))\"></span>{badge}</span>\
                 <span class=\"label\">{name}</span></button>",
                id = esc(&s.id),
                name = esc(&s.name),
                hint = esc(&hint),
                fav = favicon(&s.url),
                letter = esc(&letter),
            ));
        }
    }

    let bridge = if right.is_some() {
        "<button class=\"tool\" title=\"Переслать выделенный текст из левого ИИ в правый\" onclick=\"send('bridge:LR')\">&#x2192;</button>\
         <button class=\"tool\" title=\"Переслать выделенный текст из правого ИИ в левый\" onclick=\"send('bridge:RL')\">&#x2190;</button>"
    } else {
        ""
    };
    let lock = if pin_set {
        "<button class=\"tool\" title=\"Заблокировать (нужен PIN-код)\" onclick=\"send('lock')\">&#x1F512;&#xFE0E;</button>"
    } else {
        ""
    };
    let on = |b: bool| if b { " on" } else { "" };

    page(SIDEBAR_TEMPLATE, dark, cfg.accent_hex())
        .replace("__BODY__", if cfg.labels { "" } else { "nolabels" })
        .replace("__SPLIT__", on(right.is_some()))
        .replace("__PR__", on(panel == Panel::Prompts))
        .replace("__TR__", on(panel == Panel::Translator))
        .replace("__TM__", on(panel == Panel::Timers))
        .replace("__SET__", if active == SETTINGS { " active" } else { "" })
        .replace("__ST__", if active == STATS { " active" } else { "" })
        .replace("__SC__", if active == SCHEDULE { " active" } else { "" })
        .replace("__LB__", if active == LIBRARY { " active" } else { "" })
        .replace("__CT__", if active == CATALOG { " active" } else { "" })
        .replace("__GH__", &format!("{}{}", if active == GITHUB { " active" } else { "" }, if cfg.upd_dot { " upd" } else { "" }))
        .replace("__BRIDGE__", bridge)
        .replace("__LOCK__", lock)
        .replace("__ITEMS__", &items)
}

const SIDEBAR_TEMPLATE: &str = r##"<!doctype html>
<html data-theme="__THEME__" style="--accent:__ACCENT__"><head><meta charset="utf-8"><style>
__THEME_CSS__
html,body{margin:0;height:100%;background:var(--panel);color:var(--text);font-family:"Segoe UI",sans-serif;user-select:none;overflow:hidden}
body{display:flex;flex-direction:column;border-right:1px solid var(--line);box-sizing:border-box}
.list{flex:1;overflow-y:auto;padding:6px 0}
.list::-webkit-scrollbar{width:0}
.group{font-size:9.5px;text-transform:uppercase;letter-spacing:.6px;color:var(--muted);text-align:center;margin:12px 0 4px}
.site{position:relative;display:flex;flex-direction:column;align-items:center;gap:4px;width:68px;margin:2px auto;padding:7px 0;border:0;border-radius:12px;background:transparent;color:inherit;cursor:pointer;font:inherit;transition:background .15s}
.site:hover{background:var(--hover)}
.site.active,.site.active2{background:var(--active);color:var(--strong)}
.site.active::before{content:"";position:absolute;left:-6px;top:10px;bottom:10px;width:3px;border-radius:3px;background:var(--accent)}
.site.active2::after{content:"";position:absolute;right:-6px;top:10px;bottom:10px;width:3px;border-radius:3px;background:var(--accent)}
.iw{position:relative}
.icon{width:32px;height:32px;border-radius:9px;background:#fff;display:flex;align-items:center;justify-content:center;overflow:hidden;color:#222;font-weight:700;font-size:15px;box-shadow:0 1px 3px rgba(0,0,0,.25)}
.icon img{width:22px;height:22px}
.badge{position:absolute;right:-6px;bottom:-5px;min-width:16px;height:16px;padding:0 3px;box-sizing:border-box;border-radius:8px;background:var(--accent);color:#fff;font-size:10px;font-weight:700;display:flex;align-items:center;justify-content:center;border:2px solid var(--panel)}
.tmr{position:absolute;right:-15px;top:-7px;padding:1px 4px;border-radius:6px;background:var(--accent);color:#fff;font-size:9px;font-weight:700;border:2px solid var(--panel);font-variant-numeric:tabular-nums;white-space:nowrap}
.site.add .icon{background:var(--hover);color:var(--text);box-shadow:none;font-size:18px;font-weight:500}
.label{font-size:10.5px;max-width:66px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.pickhint{display:none;font-size:10.5px;line-height:1.3;text-align:center;color:var(--accent);padding:6px 6px 2px}
body.picking .pickhint{display:block}
body.picking .site:not(.add){outline:1px dashed var(--accent);outline-offset:-2px}
.bottom{border-top:1px solid var(--line);padding:8px 0;display:grid;grid-template-columns:repeat(2,34px);gap:6px;justify-content:center}
.tool{width:34px;height:34px;border:0;border-radius:9px;background:var(--hover);color:var(--text);cursor:pointer;font:600 15px "Segoe UI",sans-serif;display:flex;align-items:center;justify-content:center;padding:0}
.tool:hover{background:var(--active)}
.tool.on,.tool.active{background:var(--accent);color:#fff}
.tool.upd{position:relative}
.tool.upd::after{content:"";position:absolute;top:4px;right:4px;width:8px;height:8px;border-radius:50%;background:#f0b429;box-shadow:0 0 0 2px var(--bg,#222)}
body.nolabels .label{display:none}
body.nolabels .group{height:1px;background:var(--line);margin:8px 12px;font-size:0}
body.nolabels .site{width:48px}
body.nolabels .bottom{grid-template-columns:34px}
body.nolabels .pickhint{font-size:9px;padding:4px 2px}
</style></head><body class="__BODY__">
<div class="list">
  <div class="pickhint">Выберите ИИ для правой половины</div>
  __ITEMS__
  <button class="site add" title="Добавить свой сайт" onclick="openSettings('custom')">
    <span class="icon">+</span><span class="label">Добавить</span>
  </button>
</div>
<div class="bottom">
  <button class="tool__SPLIT__" id="split" title="Два ИИ рядом" onclick="splitClick()">&#x25EB;</button>
  <button class="tool__PR__" title="Мои промты" onclick="send('panel:prompts')">&#x270E;</button>
  <button class="tool__TR__" title="Переводчик" onclick="send('panel:translator')">文A</button>
  <button class="tool__TM__" title="Таймеры лимитов" onclick="send('panel:timers')">&#x23F1;&#xFE0E;</button>
  <button class="tool" title="Обновить сайт" onclick="send('reload')">&#x27F3;</button>
  <button class="tool" id="favadd" title="В избранное: сохранить выделенный текст (если ничего не выделено, то последний ответ)" onclick="send('favadd')">&#x2605;&#xFE0E;</button>
  <button class="tool__LB__" id="library" title="Избранное: сохранённые ответы" onclick="setActive('library');send('library')"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 2h9v12L8 11l-4.5 3z"/></svg></button>
  <button class="tool__GH__" id="github" title="GitHub: сайт GitHub прямо в программе, обновления" onclick="setActive('github');send('github')"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="4.5" cy="3.5" r="1.6"/><circle cx="4.5" cy="12.5" r="1.6"/><circle cx="11.5" cy="6" r="1.6"/><path d="M4.5 5.1v5.8M11.5 7.6c0 2.4-2.4 2.4-5.4 3.3"/></svg></button>
  <button class="tool__CT__" id="catalog" title="Каталог: плагины и скиллы для Claude и ChatGPT" onclick="setActive('catalog');send('catalog')"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="2" width="5" height="5" rx="1.2"/><rect x="9" y="2" width="5" height="5" rx="1.2"/><rect x="2" y="9" width="5" height="5" rx="1.2"/><rect x="9" y="9" width="5" height="5" rx="1.2"/></svg></button>
  <button class="tool__SC__" id="schedule" title="Расписание: отправлять ИИ сообщения по времени" onclick="setActive('schedule');send('schedule')"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="8" r="6"/><path d="M8 4.5V8l2.5 1.5"/></svg></button>
  <button class="tool__ST__" id="stats" title="Статистика" onclick="setActive('stats');send('stats')"><svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><rect x="1.5" y="8" width="3.2" height="6.5" rx="1"/><rect x="6.4" y="4" width="3.2" height="10.5" rx="1"/><rect x="11.3" y="1.5" width="3.2" height="13" rx="1"/></svg></button>
  __BRIDGE__
  __LOCK__
  <button class="tool__SET__" id="settings" title="Настройки" onclick="openSettings('')">&#x2699;&#xFE0E;</button>
</div>
<script>
var picking=false;
function send(m){window.ipc.postMessage(m)}
function favFlash(m){var b=document.getElementById('favadd');if(!b)return;b.classList.add('on');b.title=m;setTimeout(function(){b.classList.remove('on')},1500)}
function setActive(id){
  document.querySelectorAll('.active').forEach(function(b){b.classList.remove('active')});
  var b=document.getElementById(id); if(b) b.classList.add('active');
}
function openSite(id){
  if(picking){
    if(document.getElementById(id).classList.contains('active')) return;
    send('right:'+id); return;
  }
  setActive(id); send('open:'+id);
}
function openSettings(sec){setActive('settings');send('settings:'+sec)}
function splitClick(){
  if(document.getElementById('split').classList.contains('on')){send('split:off');return}
  picking=!picking; document.body.classList.toggle('picking',picking);
}
function tickTimers(){
  document.querySelectorAll('.tmr').forEach(function(t){
    var left=+t.dataset.until-Date.now();
    if(left<=0){t.textContent='✓';return}
    var m=Math.ceil(left/60000), h=Math.floor(m/60); m=m%60;
    t.textContent=h+':'+(m<10?'0':'')+m;
  });
}
tickTimers(); setInterval(tickTimers,15000);
function addAcc(b){send('acc:ask\n'+b.id)}
function removeAcc(b){send('remove:'+b.id)}
function removeSite(b){send('remove:'+b.id)}
</script>
</body></html>"##;

// ============================ Дизайн «Графит»: кнопки окна, рамка, вкладки сверху ============================

// Кнопки «свернуть / развернуть / закрыть». Общие для верхней полосы и экрана PIN-кода.
const WC_CSS: &str = r#"
.wc button{width:46px;height:100%;min-height:34px;border:0;background:transparent;color:var(--text);display:flex;align-items:center;justify-content:center;padding:0;cursor:default}
.wc button:hover{background:var(--hover)}
.wc button.x:hover{background:#e5384b;color:#fff}
.wc svg{width:10px;height:10px;stroke:currentColor;fill:none;stroke-width:1;pointer-events:none}
"#;

const WC_HTML: &str = r##"<div class="dragtop drag"></div><div class="wc"><button title="Свернуть" onclick="send('win:min')"><svg viewBox="0 0 10 10"><path d="M0 5.5h10"/></svg></button><button title="Развернуть" onclick="send('win:max')"><svg viewBox="0 0 10 10" id="wmaxi"><rect x=".5" y=".5" width="9" height="9"/></svg></button><button class="x" title="Закрыть" onclick="send('win:close')"><svg viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10"/></svg></button></div>"##;

const WC_JS: &str = r##"function setMax(m){var i=document.getElementById('wmaxi');if(i)i.innerHTML=m?'<path d="M2.5 2.5V.5h7v7h-2"/><rect x=".5" y="2.5" width="7" height="7"/>':'<rect x=".5" y=".5" width="9" height="9"/>'}
setMax(__MAX__);
document.addEventListener('mousedown',function(e){
  if(e.button!==0||!e.target.closest||!e.target.closest('.drag')) return;
  if(e.detail===2) send('win:max'); else send('win:drag');
});"##;

/// Невидимая рамка окна: видна только узкой полоской по краям, за неё окно растягивают мышкой.
pub fn frame_html(dark: bool) -> String {
    page(FRAME_TEMPLATE, dark, "#4c8dff")
}

const FRAME_TEMPLATE: &str = r##"<!doctype html>
<html data-theme="__THEME__"><head><meta charset="utf-8"><style>
__THEME_CSS__
html,body{margin:0;height:100%;overflow:hidden;background:var(--panel);user-select:none}
body{box-shadow:inset 0 0 0 1px var(--line)}
.z{position:fixed}
.n{left:10px;right:10px;top:0;height:5px;cursor:ns-resize}
.s{left:10px;right:10px;bottom:0;height:5px;cursor:ns-resize}
.w{top:10px;bottom:10px;left:0;width:5px;cursor:ew-resize}
.e{top:10px;bottom:10px;right:0;width:5px;cursor:ew-resize}
.nw{left:0;top:0;width:10px;height:10px;cursor:nwse-resize}
.ne{right:0;top:0;width:10px;height:10px;cursor:nesw-resize}
.sw{left:0;bottom:0;width:10px;height:10px;cursor:nesw-resize}
.se{right:0;bottom:0;width:10px;height:10px;cursor:nwse-resize}
</style></head><body>
<div class="z n" data-d="N"></div><div class="z s" data-d="S"></div>
<div class="z w" data-d="W"></div><div class="z e" data-d="E"></div>
<div class="z nw" data-d="NW"></div><div class="z ne" data-d="NE"></div>
<div class="z sw" data-d="SW"></div><div class="z se" data-d="SE"></div>
<script>
document.addEventListener('mousedown',function(e){
  var d=e.target&&e.target.dataset&&e.target.dataset.d;
  if(e.button===0&&d) window.ipc.postMessage('win:rz:'+d);
});
function setTheme(t){document.documentElement.setAttribute('data-theme',t)}
</script>
</body></html>"##;

pub fn topbar_html(
    sites: &[Site],
    cfg: &Settings,
    dark: bool,
    active: &str,
    right: Option<&str>,
    panel: Panel,
    pin_set: bool,
    timers: &HashMap<String, u64>,
    maximized: bool,
) -> String {
    let mut tabs = String::new();
    let mut first = true;
    for group in GROUPS {
        let list: Vec<&Site> = sites
            .iter()
            .filter(|s| s.group == *group && !cfg.hidden.contains(&s.base))
            .filter(|s| s.kind != Kind::Builtin || !cfg.hidden.contains(&s.id))
            .collect();
        if list.is_empty() {
            continue;
        }
        if !first {
            tabs.push_str("<span class=\"sep\"></span>");
        }
        first = false;
        for s in list {
            let letter = s.name.chars().next().unwrap_or('?').to_uppercase().to_string();
            let (menu, hint) = match s.kind {
                Kind::Builtin => ("addAcc(this)", format!("{} (правый клик — второй аккаунт)", s.name)),
                Kind::Account => ("removeAcc(this)", format!("{} (правый клик — убрать аккаунт)", s.name)),
                Kind::Custom => ("removeSite(this)", format!("{} (правый клик — убрать)", s.name)),
            };
            let class = if s.id == active {
                " active"
            } else if Some(s.id.as_str()) == right {
                " active2"
            } else {
                ""
            };
            let badge = if s.badge.is_empty() {
                String::new()
            } else {
                format!("<span class=\"badge\">{}</span>", esc(&s.badge))
            };
            let badge = match timers.get(&s.id) {
                Some(until) => format!("{badge}<span class=\"tmr\" data-until=\"{until}\"></span>"),
                None => badge,
            };
            tabs.push_str(&format!(
                "<button class=\"tab{class}\" id=\"{id}\" title=\"{hint}\" \
                 onclick=\"openSite(this.id)\" oncontextmenu=\"event.preventDefault();{menu}\">\
                 <span class=\"icon\"><img src=\"{fav}\" \
                 onerror=\"this.replaceWith(document.createTextNode('{letter}'))\"></span>\
                 <span class=\"label\">{name}</span>{badge}</button>",
                id = esc(&s.id),
                hint = esc(&hint),
                fav = favicon(&s.url),
                letter = esc(&letter),
                name = esc(&s.name),
            ));
        }
    }

    let bridge = if right.is_some() {
        "<button class=\"tool\" title=\"Переслать выделенный текст из левого ИИ в правый\" onclick=\"send('bridge:LR')\">&#x2192;</button>\
         <button class=\"tool\" title=\"Переслать выделенный текст из правого ИИ в левый\" onclick=\"send('bridge:RL')\">&#x2190;</button>"
    } else {
        ""
    };
    let lock = if pin_set {
        "<button class=\"tool\" title=\"Заблокировать (нужен PIN-код)\" onclick=\"send('lock')\">&#x1F512;&#xFE0E;</button>"
    } else {
        ""
    };
    let on = |b: bool| if b { " on" } else { "" };

    page(TOPBAR_TEMPLATE, dark, cfg.accent_hex())
        .replace("__WC_CSS__", WC_CSS)
        .replace("__WC_JS__", &WC_JS.replace("__MAX__", &maximized.to_string()))
        .replace("__ICON__", ICON_SVG)
        .replace("__BODY__", if cfg.labels { "" } else { "nolabels" })
        .replace("__SPLIT__", on(right.is_some()))
        .replace("__PR__", on(panel == Panel::Prompts))
        .replace("__TR__", on(panel == Panel::Translator))
        .replace("__TM__", on(panel == Panel::Timers))
        .replace("__SET__", if active == SETTINGS { " active" } else { "" })
        .replace("__ST__", if active == STATS { " active" } else { "" })
        .replace("__SC__", if active == SCHEDULE { " active" } else { "" })
        .replace("__LB__", if active == LIBRARY { " active" } else { "" })
        .replace("__CT__", if active == CATALOG { " active" } else { "" })
        .replace("__GH__", &format!("{}{}", if active == GITHUB { " active" } else { "" }, if cfg.upd_dot { " upd" } else { "" }))
        .replace("__BRIDGE__", bridge)
        .replace("__LOCK__", lock)
        .replace("__TABS__", &tabs)
}

const TOPBAR_TEMPLATE: &str = r##"<!doctype html>
<html data-theme="__THEME__" style="--accent:__ACCENT__"><head><meta charset="utf-8"><style>
__THEME_CSS__
html,body{margin:0;height:100%;background:var(--panel);color:var(--text);font-family:"Segoe UI",sans-serif;user-select:none;overflow:hidden}
body{display:flex;align-items:stretch;border-bottom:1px solid var(--line);box-sizing:border-box}
.logo{width:42px;flex:none;display:flex;align-items:center;justify-content:center}
.logo svg{width:22px;height:22px;pointer-events:none}
.tabs{display:flex;align-items:center;gap:2px;overflow-x:auto;overflow-y:hidden;flex:0 1 auto;min-width:0;padding:0 2px}
.tabs::-webkit-scrollbar{height:0;width:0}
.tab{position:relative;flex:none;display:flex;align-items:center;gap:7px;height:32px;padding:0 11px 0 8px;border:0;border-radius:9px;background:transparent;color:var(--muted);font:500 12.5px "Segoe UI",sans-serif;cursor:pointer;transition:background .15s,color .15s}
.tab:hover{background:var(--hover);color:var(--text)}
.tab.active{background:var(--active);color:var(--strong)}
.tab.active::after{content:"";position:absolute;left:10px;right:10px;bottom:-5px;height:2px;border-radius:2px;background:var(--accent)}
.tab.active2{color:var(--strong);box-shadow:inset 0 0 0 1px var(--accent)}
.icon{width:20px;height:20px;border-radius:6px;background:#fff;display:flex;align-items:center;justify-content:center;overflow:hidden;color:#222;font-weight:700;font-size:11px;box-shadow:0 1px 2px rgba(0,0,0,.25);flex:none}
.icon img{width:14px;height:14px}
.badge{min-width:15px;height:15px;padding:0 3px;box-sizing:border-box;border-radius:8px;background:var(--accent);color:#fff;font-size:10px;font-weight:700;display:flex;align-items:center;justify-content:center}
.tmr{padding:1px 5px;border-radius:6px;background:var(--accent);color:#fff;font-size:10px;font-weight:700;font-variant-numeric:tabular-nums;white-space:nowrap}
.tab.add{padding:0 6px 0 6px}
.tab.add .icon{background:var(--hover);color:var(--text);box-shadow:none;font-size:15px;font-weight:500}
.sep{flex:none;width:1px;height:18px;background:var(--line);margin:0 5px}
.drag{flex:1 1 40px;min-width:24px;display:flex;align-items:center;justify-content:center}
.pickhint{display:none;font-size:12px;color:var(--accent);white-space:nowrap;pointer-events:none}
body.picking .pickhint{display:block}
body.picking .tab:not(.add){outline:1px dashed var(--accent);outline-offset:-2px}
.tools{display:flex;align-items:center;gap:2px;padding:0 6px;flex:none}
.tool{width:28px;height:28px;border:0;border-radius:8px;background:transparent;color:var(--text);cursor:pointer;font:600 14px "Segoe UI",sans-serif;display:flex;align-items:center;justify-content:center;padding:0}
.tool:hover{background:var(--hover)}
.tool.on,.tool.active{background:var(--accent);color:#fff}
.tool.upd{position:relative}
.tool.upd::after{content:"";position:absolute;top:4px;right:4px;width:8px;height:8px;border-radius:50%;background:#f0b429;box-shadow:0 0 0 2px var(--bg,#222)}
.wc{display:flex;flex:none;align-self:stretch}
body.nolabels .label{display:none}
body.nolabels .tab{padding:0 7px}
@media (max-width:1050px){.tab .label{display:none}.tab{padding:0 7px}}
__WC_CSS__
</style></head><body class="__BODY__">
<div class="logo drag">__ICON__</div>
<div class="tabs" id="tabs">
  __TABS__
  <button class="tab add" title="Добавить свой сайт" onclick="openSettings('custom')"><span class="icon">+</span></button>
</div>
<div class="drag"><span class="pickhint">Выберите ИИ для правой половины</span></div>
<div class="tools">
  <button class="tool__SPLIT__" id="split" title="Два ИИ рядом" onclick="splitClick()">&#x25EB;</button>
  <button class="tool__PR__" title="Мои промты" onclick="send('panel:prompts')">&#x270E;</button>
  <button class="tool__TR__" title="Переводчик" onclick="send('panel:translator')">文A</button>
  <button class="tool__TM__" title="Таймеры лимитов" onclick="send('panel:timers')">&#x23F1;&#xFE0E;</button>
  <button class="tool" title="Обновить сайт" onclick="send('reload')">&#x27F3;</button>
  <button class="tool" id="favadd" title="В избранное: сохранить выделенный текст (если ничего не выделено, то последний ответ)" onclick="send('favadd')">&#x2605;&#xFE0E;</button>
  <button class="tool__LB__" id="library" title="Избранное: сохранённые ответы" onclick="setActive('library');send('library')"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 2h9v12L8 11l-4.5 3z"/></svg></button>
  <button class="tool__GH__" id="github" title="GitHub: сайт GitHub прямо в программе, обновления" onclick="setActive('github');send('github')"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="4.5" cy="3.5" r="1.6"/><circle cx="4.5" cy="12.5" r="1.6"/><circle cx="11.5" cy="6" r="1.6"/><path d="M4.5 5.1v5.8M11.5 7.6c0 2.4-2.4 2.4-5.4 3.3"/></svg></button>
  <button class="tool__CT__" id="catalog" title="Каталог: плагины и скиллы для Claude и ChatGPT" onclick="setActive('catalog');send('catalog')"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="2" width="5" height="5" rx="1.2"/><rect x="9" y="2" width="5" height="5" rx="1.2"/><rect x="2" y="9" width="5" height="5" rx="1.2"/><rect x="9" y="9" width="5" height="5" rx="1.2"/></svg></button>
  <button class="tool__SC__" id="schedule" title="Расписание: отправлять ИИ сообщения по времени" onclick="setActive('schedule');send('schedule')"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="8" r="6"/><path d="M8 4.5V8l2.5 1.5"/></svg></button>
  <button class="tool__ST__" id="stats" title="Статистика" onclick="setActive('stats');send('stats')"><svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><rect x="1.5" y="8" width="3.2" height="6.5" rx="1"/><rect x="6.4" y="4" width="3.2" height="10.5" rx="1"/><rect x="11.3" y="1.5" width="3.2" height="13" rx="1"/></svg></button>
  __BRIDGE__
  __LOCK__
  <button class="tool__SET__" id="settings" title="Настройки" onclick="openSettings('')">&#x2699;&#xFE0E;</button>
</div>
<div class="wc">
  <button title="Свернуть" onclick="send('win:min')"><svg viewBox="0 0 10 10"><path d="M0 5.5h10"/></svg></button>
  <button title="Развернуть" onclick="send('win:max')"><svg viewBox="0 0 10 10" id="wmaxi"><rect x=".5" y=".5" width="9" height="9"/></svg></button>
  <button class="x" title="Закрыть" onclick="send('win:close')"><svg viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10"/></svg></button>
</div>
<script>
var picking=false;
function send(m){window.ipc.postMessage(m)}
function favFlash(m){var b=document.getElementById('favadd');if(!b)return;b.classList.add('on');b.title=m;setTimeout(function(){b.classList.remove('on')},1500)}
function setActive(id){
  document.querySelectorAll('.active').forEach(function(b){b.classList.remove('active')});
  var b=document.getElementById(id); if(b) b.classList.add('active');
}
function openSite(id){
  if(picking){
    if(document.getElementById(id).classList.contains('active')) return;
    send('right:'+id); return;
  }
  setActive(id); send('open:'+id);
}
function openSettings(sec){setActive('settings');send('settings:'+sec)}
function splitClick(){
  if(document.getElementById('split').classList.contains('on')){send('split:off');return}
  picking=!picking; document.body.classList.toggle('picking',picking);
}
function tickTimers(){
  document.querySelectorAll('.tmr').forEach(function(t){
    var left=+t.dataset.until-Date.now();
    if(left<=0){t.textContent='✓';return}
    var m=Math.ceil(left/60000), h=Math.floor(m/60); m=m%60;
    t.textContent=h+':'+(m<10?'0':'')+m;
  });
}
tickTimers(); setInterval(tickTimers,15000);
function addAcc(b){send('acc:ask\n'+b.id)}
function removeAcc(b){send('remove:'+b.id)}
function removeSite(b){send('remove:'+b.id)}
var tabs=document.getElementById('tabs');
tabs.addEventListener('wheel',function(e){tabs.scrollLeft+=e.deltaY+e.deltaX;e.preventDefault()},{passive:false});
var act=document.querySelector('.tab.active'); if(act) act.scrollIntoView({inline:'center',block:'nearest'});
__WC_JS__
</script>
</body></html>"##;

// ============================ Экран PIN-кода ============================

pub fn lock_html(len: usize, dark: bool, accent: &str, frameless: bool, maximized: bool) -> String {
    let (css, html, js) = if frameless {
        (
            format!("{WC_CSS}.wc{{position:fixed;top:0;right:0;z-index:10;display:flex;height:34px}}.dragtop{{position:fixed;top:0;left:0;right:138px;height:34px}}"),
            WC_HTML.to_string(),
            WC_JS.replace("__MAX__", &maximized.to_string()),
        )
    } else {
        (String::new(), String::new(), String::new())
    };
    page(LOCK_TEMPLATE, dark, accent)
        .replace("__WC_CSS__", &css)
        .replace("__WC_HTML__", &html)
        .replace("__WC_JS__", &js)
        .replace("__ICON__", ICON_SVG)
        .replace("__LEN__", &len.to_string())
        .replace("__DOTS__", &"<div class=\"dot\"></div>".repeat(len))
}

const LOCK_TEMPLATE: &str = r##"<!doctype html>
<html data-theme="__THEME__" style="--accent:__ACCENT__"><head><meta charset="utf-8"><style>
__THEME_CSS__
html,body{margin:0;height:100%;overflow:hidden;user-select:none}
body{font-family:"Segoe UI",sans-serif;color:var(--strong);display:flex;align-items:center;justify-content:center;
  background:
    radial-gradient(900px 600px at 50% -15%, color-mix(in srgb, var(--accent) 38%, transparent), transparent 65%),
    radial-gradient(700px 500px at 105% 110%, color-mix(in srgb, var(--accent) 20%, transparent), transparent 60%),
    radial-gradient(600px 400px at -5% 100%, color-mix(in srgb, var(--accent) 12%, transparent), transparent 60%),
    var(--bg)}
.card{width:330px;padding:36px 30px 26px;border-radius:30px;text-align:center;
  background:color-mix(in srgb, var(--card) 72%, transparent);border:1px solid var(--line);
  backdrop-filter:blur(24px);box-shadow:0 30px 80px rgba(0,0,0,.35);animation:rise .45s cubic-bezier(.2,.8,.2,1)}
@keyframes rise{from{opacity:0;transform:translateY(16px) scale(.97)}}
.logo svg{width:78px;height:78px;filter:drop-shadow(0 12px 26px color-mix(in srgb, var(--accent) 55%, transparent))}
h1{font-size:23px;margin:14px 0 4px;font-weight:600;letter-spacing:.2px}
.sub{color:var(--muted);font-size:14px;margin-bottom:24px;min-height:20px;transition:color .2s}
.sub.err{color:#ef4444}
.dots{display:flex;justify-content:center;gap:14px;margin-bottom:28px;height:16px;align-items:center}
.dot{width:13px;height:13px;border-radius:50%;border:2px solid var(--muted);transition:all .15s}
.dot.f{background:var(--accent);border-color:var(--accent);transform:scale(1.15);box-shadow:0 0 12px color-mix(in srgb, var(--accent) 70%, transparent)}
.dots.shake{animation:shake .42s}
.dots.shake .dot{border-color:#ef4444}
@keyframes shake{15%,55%{transform:translateX(-10px)}35%,75%{transform:translateX(10px)}}
.pad{display:grid;grid-template-columns:repeat(3,70px);gap:14px 18px;justify-content:center}
.k{width:70px;height:70px;border-radius:50%;border:1px solid var(--line);background:color-mix(in srgb, var(--input) 85%, transparent);
  color:var(--strong);font:300 27px "Segoe UI",sans-serif;cursor:pointer;transition:background .12s,transform .08s,border-color .12s}
.k:hover{background:var(--hover);border-color:color-mix(in srgb, var(--accent) 45%, var(--line))}
.k:active{transform:scale(.93);background:color-mix(in srgb, var(--accent) 30%, var(--hover))}
.k.ghost{background:transparent;border-color:transparent;font-size:22px;color:var(--muted)}
.k.ghost:hover{color:var(--strong);background:var(--hover)}
.k:disabled{opacity:.35;cursor:default;transform:none}
.blank{width:70px;height:70px}
.hint{margin-top:22px;font-size:12px;color:var(--muted)}
__WC_CSS__
@media (max-height:700px){
  .card{padding:22px 26px 18px}
  .logo svg{width:56px;height:56px}
  h1{font-size:20px;margin-top:8px}
  .sub{margin-bottom:14px}
  .dots{margin-bottom:16px}
  .pad{grid-template-columns:repeat(3,58px);gap:10px 16px}
  .k,.blank{width:58px;height:58px;font-size:23px}
  .hint{display:none}
}
</style></head><body>
__WC_HTML__
<div class="card">
  <div class="logo">__ICON__</div>
  <h1>AI Hub</h1>
  <div class="sub" id="sub">Введите PIN-код</div>
  <div class="dots" id="dots">__DOTS__</div>
  <div class="pad">
    <button class="k" onclick="press('1')">1</button><button class="k" onclick="press('2')">2</button><button class="k" onclick="press('3')">3</button>
    <button class="k" onclick="press('4')">4</button><button class="k" onclick="press('5')">5</button><button class="k" onclick="press('6')">6</button>
    <button class="k" onclick="press('7')">7</button><button class="k" onclick="press('8')">8</button><button class="k" onclick="press('9')">9</button>
    <div class="blank"></div><button class="k" onclick="press('0')">0</button><button class="k ghost" onclick="back()" title="Стереть">&#x232B;</button>
  </div>
  <div class="hint">Можно вводить цифры с клавиатуры</div>
</div>
<script>
var len=__LEN__, pin='', busy=false, wait=0;
function send(m){window.ipc.postMessage(m)}
function render(){
  var d=document.querySelectorAll('.dot');
  for(var i=0;i<d.length;i++) d[i].classList.toggle('f',i<pin.length);
}
function setSub(t,err){var s=document.getElementById('sub');s.textContent=t;s.classList.toggle('err',!!err)}
function press(n){
  if(busy||wait>0||pin.length>=len) return;
  pin+=n; render();
  if(pin.length===len){busy=true; setSub('Проверяю...'); setTimeout(function(){send('unlock:'+pin)},150)}
}
function back(){if(busy||wait>0) return; pin=pin.slice(0,-1); render()}
function padOff(b){document.querySelectorAll('.k').forEach(function(k){k.disabled=b})}
function wrong(secs){
  busy=false; pin=''; render();
  var d=document.getElementById('dots'); d.classList.remove('shake'); void d.offsetWidth; d.classList.add('shake');
  if(secs>0){wait=secs; padOff(true); tick()} else setSub('Неверный PIN-код',true);
}
function tick(){
  if(wait<=0){padOff(false); setSub('Введите PIN-код'); return}
  setSub('Слишком много попыток. Подождите '+wait+' сек.',true);
  wait--; setTimeout(tick,1000);
}
function setTheme(t){document.documentElement.setAttribute('data-theme',t)}
__WC_JS__
document.addEventListener('keydown',function(e){
  if(e.key.length===1&&e.key>='0'&&e.key<='9') press(e.key);
  else if(e.key==='Backspace') back();
  else if(e.key==='Escape'&&!busy){pin='';render()}
});
</script>
</body></html>"##;

// ============================ Строка «Спросить оба ИИ» ============================

pub fn ask_html(cfg: &Settings, dark: bool) -> String {
    page(ASK_TEMPLATE, dark, cfg.accent_hex()).replace("__AUTO__", if cfg.autosend { " checked" } else { "" })
}

const ASK_TEMPLATE: &str = r##"<!doctype html>
<html data-theme="__THEME__" style="--accent:__ACCENT__"><head><meta charset="utf-8"><style>
__THEME_CSS__
html,body{margin:0;height:100%;overflow:hidden}
body{background:var(--panel);border-top:1px solid var(--line);box-sizing:border-box;font:13.5px "Segoe UI",sans-serif;color:var(--text);
  display:flex;align-items:center;gap:10px;padding:0 12px}
textarea{flex:1;height:40px;resize:none;background:var(--input);color:var(--strong);border:1px solid var(--line);border-radius:10px;
  padding:10px 12px;font:inherit;outline:none;box-sizing:border-box;line-height:1.3}
textarea:focus{border-color:var(--accent)}
label{display:flex;align-items:center;gap:6px;color:var(--muted);white-space:nowrap;cursor:pointer}
input{accent-color:var(--accent);margin:0}
button{border:0;background:var(--accent);color:#fff;border-radius:10px;height:40px;padding:0 16px;font:600 13.5px "Segoe UI",sans-serif;cursor:pointer;white-space:nowrap}
button:hover{filter:brightness(1.08)}
button.alt{background:var(--hover);color:var(--text)}
select{height:40px;border-radius:10px;border:1px solid var(--line);background:var(--input);color:var(--text);font:inherit;padding:0 8px;outline:none}
#st{display:none;flex:1;color:var(--strong);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
#stop,#ok{display:none}
#stop{background:#e5384b}
body.run textarea,body.run label,body.run .go,body.run select,body.note textarea,body.note label,body.note .go,body.note select{display:none}
body.run #st,body.run #stop,body.note #st,body.note #ok{display:block}
body.note #st{white-space:normal;font-size:13px;line-height:1.3;max-height:44px;overflow:auto}
</style></head><body>
<textarea id="q" placeholder="Вопрос двум ИИ или тема для диалога ИИ…"></textarea>
<label title="Если выключено, вопрос только вставится в оба чата, а отправить нужно самому">
  <input type="checkbox" id="auto"__AUTO__ onchange="send('set:autosend='+(this.checked?1:0))">сразу отправить</label>
<button class="go" onclick="go()">Спросить оба ИИ</button>
<select id="rounds" title="Сколько реплик будет в диалоге (каждый ответ ИИ — одна реплика)">
  <option value="4">4 реплики</option><option value="6" selected>6 реплик</option><option value="10">10 реплик</option>
</select>
<button class="go alt" onclick="dlg()" title="Напишите тему слева: ИИ будут по очереди отвечать друг другу">Диалог ИИ</button>
<div id="st"></div><button id="stop" onclick="send('dlg:stop')">Стоп</button><button id="ok" class="go" onclick="dlgState('',false)">Понятно</button>
<script>
function send(m){window.ipc.postMessage(m)}
function dlg(){
  var q=document.getElementById('q'), t=q.value;
  if(!t.trim()) return;
  send('dlg:start\n'+document.getElementById('rounds').value+'\n'+t);
  q.value='';
}
function dlgState(msg,run){
  var b=document.body;
  b.classList.toggle('run',run);
  b.classList.toggle('note',!run&&!!msg);
  document.getElementById('st').textContent=msg;
}
function go(){
  var q=document.getElementById('q'), t=q.value;
  if(!t.trim()) return;
  send('ask:'+(document.getElementById('auto').checked?1:0)+'\n'+t);
  q.value='';
}
document.getElementById('q').addEventListener('keydown',function(e){
  if(e.key==='Enter'&&!e.shiftKey){e.preventDefault();go()}
});
function setTheme(t){document.documentElement.setAttribute('data-theme',t)}
</script>
</body></html>"##;

// ============================ Мои промты ============================

pub fn prompts_html(prompts: &[Prompt], cfg: &Settings, dark: bool, split: bool) -> String {
    let items = if prompts.is_empty() {
        "<div class=\"empty\">Пока нет промтов. Нажмите «+ Новый».</div>".to_string()
    } else {
        prompts
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let (main, right) = if split {
                    (
                        "&#x2190; В левый",
                        format!("<button class=\"b main\" onclick=\"ins({i},'R')\">В правый &#x2192;</button>"),
                    )
                } else {
                    ("Вставить", String::new())
                };
                format!(
                    "<div class=\"card\" id=\"p{i}\" data-title=\"{t}\" data-text=\"{x}\">\
                     <div class=\"t\">{t}</div><div class=\"x\">{x}</div><div class=\"acts\">\
                     <button class=\"b main\" onclick=\"ins({i},'L')\" title=\"Вставить в поле ввода ИИ\">{main}</button>{right}\
                     <button class=\"b\" onclick=\"copy({i})\">Копировать</button>\
                     <button class=\"b\" onclick=\"edit({i})\" title=\"Изменить\">&#x270E;</button>\
                     <button class=\"b\" onclick=\"del({i})\" title=\"Удалить\">&#x2715;</button></div></div>",
                    t = esc(&p.title),
                    x = esc(&p.text),
                )
            })
            .collect()
    };
    page(PROMPTS_TEMPLATE, dark, cfg.accent_hex()).replace("__ITEMS__", &items)
}

const PROMPTS_TEMPLATE: &str = r##"<!doctype html>
<html data-theme="__THEME__" style="--accent:__ACCENT__"><head><meta charset="utf-8"><style>
__THEME_CSS__
html,body{margin:0;height:100%}
body{background:var(--panel);color:var(--text);font:13.5px "Segoe UI",sans-serif;border-left:1px solid var(--line);box-sizing:border-box;display:flex;flex-direction:column}
.head{padding:14px 12px 10px;display:flex;align-items:center;justify-content:space-between}
h1{font-size:16px;margin:0;color:var(--strong);font-weight:600}
.list{flex:1;overflow-y:auto;padding:0 10px 10px}
.card{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:10px 12px;margin-bottom:8px}
.t{color:var(--strong);font-weight:600;margin-bottom:4px}
.x{color:var(--muted);font-size:12.5px;white-space:pre-wrap;display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden}
.acts{display:flex;gap:5px;margin-top:8px;flex-wrap:wrap}
.b{border:1px solid var(--line);background:var(--input);color:var(--text);border-radius:7px;padding:4px 9px;cursor:pointer;font:inherit;font-size:12.5px}
.b:hover{background:var(--hover)}
.b.main{background:var(--accent);border-color:var(--accent);color:#fff}
.form{border-top:1px solid var(--line);padding:10px;display:none;flex-direction:column;gap:6px}
.form.open{display:flex}
input,textarea{background:var(--input);color:var(--text);border:1px solid var(--line);border-radius:8px;padding:7px 9px;font:inherit;outline:none;resize:vertical}
input:focus,textarea:focus{border-color:var(--accent)}
textarea{min-height:100px}
.row{display:flex;gap:6px;justify-content:flex-end}
.empty{color:var(--muted);padding:10px 4px}
.toast{position:fixed;left:50%;bottom:16px;transform:translateX(-50%);background:var(--strong);color:var(--bg);padding:6px 12px;border-radius:8px;font-size:12.5px;opacity:0;transition:opacity .2s;pointer-events:none}
.toast.show{opacity:1}
</style></head><body>
<div class="head"><h1>Мои промты</h1><button class="b main" onclick="edit(-1)">+ Новый</button></div>
<div class="list">__ITEMS__</div>
<div class="form" id="form">
  <input id="ft" placeholder="Название">
  <textarea id="fx" placeholder="Текст промта"></textarea>
  <div class="row"><button class="b" onclick="closeForm()">Отмена</button><button class="b main" onclick="save()">Сохранить</button></div>
</div>
<div class="toast" id="toast"></div>
<script>
var cur=-1;
function send(m){window.ipc.postMessage(m)}
function card(i){return document.getElementById('p'+i)}
function edit(i){
  cur=i; document.getElementById('form').classList.add('open');
  var c=i>=0?card(i):null;
  document.getElementById('ft').value=c?c.dataset.title:'';
  document.getElementById('fx').value=c?c.dataset.text:'';
  document.getElementById(c?'fx':'ft').focus();
}
function closeForm(){document.getElementById('form').classList.remove('open')}
function save(){
  var t=document.getElementById('ft').value.replace(/\n/g,' ').trim(), x=document.getElementById('fx').value;
  if(!x.trim()){toast('Введите текст промта');return}
  send('pset:'+cur+'\n'+t+'\n'+x);
}
function del(i){send('pdel:'+i)}
function ins(i,side){send('pins:'+i+':'+side)}
function copy(i){
  var a=document.createElement('textarea'); a.value=card(i).dataset.text;
  document.body.appendChild(a); a.select(); document.execCommand('copy'); a.remove();
  toast('Скопировано');
}
function toast(m){
  var t=document.getElementById('toast'); t.textContent=m; t.classList.add('show');
  clearTimeout(window._tt); window._tt=setTimeout(function(){t.classList.remove('show')},1400);
}
function setTheme(t){document.documentElement.setAttribute('data-theme',t)}
</script>
</body></html>"##;

// ============================ Настройки ============================

pub fn settings_html(
    sites: &[Site],
    cfg: &Settings,
    dark: bool,
    section: &str,
    pin_set: bool,
    pin_flash: &str,
    autostart: bool,
) -> String {
    let pill = |on: bool, msg: String, label: &str| {
        format!(
            "<button class=\"pill{}\" onclick=\"pick(this,'{}')\">{}</button>",
            if on { " on" } else { "" },
            esc(&msg),
            esc(label)
        )
    };

    let themes: String = THEMES
        .iter()
        .map(|(id, label)| pill(cfg.theme == *id, format!("set:theme={id}"), *label))
        .collect();

    let designs: String = [("graphite", "Графит: вкладки сверху"), ("classic", "Классика: панель слева")]
        .iter()
        .map(|(id, label)| pill(cfg.design == *id, format!("set:design={id}"), label))
        .collect();

    let sleeps: String = [(0u32, "Выкл"), (30, "30 минут"), (60, "1 час"), (180, "3 часа")]
        .iter()
        .map(|(m, label)| pill(cfg.sleep_min == *m, format!("set:sleep={m}"), label))
        .collect();

    let translators: String = TRANSLATORS
        .iter()
        .map(|(id, label, _)| pill(cfg.translator == *id, format!("set:translator={id}"), *label))
        .collect();

    let accents: String = ACCENTS
        .iter()
        .map(|(id, hex, name)| {
            format!(
                "<button class=\"swatch{on}\" style=\"background:{hex}\" title=\"{name}\" \
                 onclick=\"pick(this,'set:accent={id}');setAccent('{hex}')\"></button>",
                on = if cfg.accent == *id { " on" } else { "" },
            )
        })
        .collect();

    let mut site_boxes = String::new();
    for group in GROUPS.iter().filter(|g| **g != CUSTOM_GROUP) {
        site_boxes.push_str(&format!("<div class=\"gname\">{}</div><div class=\"chks\">", esc(group)));
        for s in sites.iter().filter(|s| s.kind == Kind::Builtin && s.group == *group) {
            site_boxes.push_str(&format!(
                "<label class=\"chk\"><input type=\"checkbox\"{} onchange=\"send('toggle:{}')\"><img src=\"{}\">{}</label>",
                if cfg.hidden.contains(&s.id) { "" } else { " checked" },
                esc(&s.id),
                favicon(&s.url),
                esc(&s.name)
            ));
        }
        site_boxes.push_str("</div>");
    }

    let item = |s: &Site, sub: &str| {
        format!(
            "<div class=\"item\"><img src=\"{fav}\"><span class=\"n\">{name}</span>\
             <span class=\"u\">{sub}</span>\
             <button class=\"btn ghost\" onclick=\"send('remove:{id}')\">Удалить</button></div>",
            fav = favicon(&s.url),
            name = esc(&s.name),
            sub = esc(sub),
            id = esc(&s.id),
        )
    };

    let accounts: String = sites
        .iter()
        .filter(|s| s.kind == Kind::Account)
        .map(|s| {
            let base = BUILTIN.iter().find(|b| b.0 == s.base).map(|b| b.1).unwrap_or("");
            item(s, &format!("отдельный вход в {base}"))
        })
        .collect();
    let accounts = if accounts.is_empty() {
        "<div class=\"empty\">Пока нет вторых аккаунтов.</div>".to_string()
    } else {
        accounts
    };
    let base_options: String = BUILTIN
        .iter()
        .map(|(id, name, _, _)| format!("<option value=\"{id}\">{}</option>", esc(name)))
        .collect();

    let custom: String = sites
        .iter()
        .filter(|s| s.kind == Kind::Custom)
        .map(|s| item(s, &s.url))
        .collect();
    let custom = if custom.is_empty() {
        "<div class=\"empty\">Пока нет своих сайтов.</div>".to_string()
    } else {
        custom
    };

    let (pin_status, pin_cur, pin_btn, pin_off) = if pin_set {
        (
            "PIN-код установлен. Программа спрашивает его при запуске, а кнопка &#x1F512;&#xFE0E; в панели блокирует её сразу.",
            "<input id=\"pc\" type=\"password\" inputmode=\"numeric\" maxlength=\"8\" placeholder=\"Текущий PIN\">",
            "Сменить PIN",
            "<button class=\"btn ghost\" onclick=\"pinOff()\">Убрать PIN</button>",
        )
    } else {
        (
            "PIN-код не установлен. Любой, кто сядет за компьютер, сможет открыть ваши чаты.",
            "",
            "Установить PIN",
            "",
        )
    };

    let page_btn = if cfg.upd_dot && !cfg.upd_url.is_empty() {
        format!(
            "<button class=\"btn ghost\" data-u=\"{}\" onclick=\"send('gh:'+this.dataset.u)\">Страница релиза</button>",
            esc(&cfg.upd_url)
        )
    } else {
        String::new()
    };
    let upd_link = if cfg.upd_dl {
        "<div class=\"pmsg\">Идёт скачивание, подождите…</div>".to_string()
    } else if cfg.upd_ready {
        format!(
            "<div class=\"add\"><button class=\"btn\" onclick=\"send('upd:install')\">Установить версию {} и перезапустить</button>{}</div>",
            esc(&cfg.upd_ver),
            page_btn
        )
    } else if cfg.upd_dot && !cfg.upd_asset.is_empty() {
        format!(
            "<div class=\"add\"><button class=\"btn\" onclick=\"send('upd:getnow')\">Скачать версию {} и установить</button>{}</div>",
            esc(&cfg.upd_ver),
            page_btn
        )
    } else if !page_btn.is_empty() {
        format!("<div class=\"add\">{}</div>", page_btn.replace("btn ghost", "btn"))
    } else {
        String::new()
    };

    page(SETTINGS_TEMPLATE, dark, cfg.accent_hex())
        .replace("__THEMES__", &themes)
        .replace("__DESIGNS__", &designs)
        .replace("__ACCENTS__", &accents)
        .replace("__LABELS__", if cfg.labels { " checked" } else { "" })
        .replace("__ZOOM__", &cfg.zoom.to_string())
        .replace("__TRANSLATORS__", &translators)
        .replace("__SITES__", &site_boxes)
        .replace("__ACCOUNTS__", &accounts)
        .replace("__BASES__", &base_options)
        .replace("__CUSTOM__", &custom)
        .replace("__PINSTATUS__", pin_status)
        .replace("__PINCUR__", pin_cur)
        .replace("__PINBTN__", pin_btn)
        .replace("__PINOFF__", pin_off)
        .replace("__PINFLASH__", &esc(pin_flash))
        .replace("__AUTOSTART__", if autostart { " checked" } else { "" })
        .replace("__TRAY__", if cfg.tray { " checked" } else { "" })
        .replace("__SLEEPS__", &sleeps)
        .replace("__AUTOUPD__", if cfg.autoupd { " checked" } else { "" })
        .replace("__UPDSTATUS__", &esc(&cfg.upd_status))
        .replace("__UPDLINK__", &upd_link)
        .replace("__REPO__", &esc(&cfg.repo))
        .replace("__VERSION__", APP_VERSION)
        .replace("__SECTION__", section)
}

const SETTINGS_TEMPLATE: &str = r##"<!doctype html>
<html data-theme="__THEME__" style="--accent:__ACCENT__"><head><meta charset="utf-8"><style>
__THEME_CSS__
body{margin:0;background:var(--bg);color:var(--text);font:14px "Segoe UI",sans-serif}
.wrap{max-width:720px;margin:0 auto;padding:28px 24px 60px}
h1{color:var(--strong);font-size:24px;font-weight:600;margin:0 0 18px}
section{background:var(--card);border:1px solid var(--line);border-radius:14px;padding:18px 20px;margin-bottom:16px}
h2{font-size:15px;color:var(--strong);margin:0 0 10px;font-weight:600}
.row{display:flex;align-items:center;justify-content:space-between;gap:16px;padding:12px 0;border-top:1px solid var(--line)}
.row.first{border-top:0;padding-top:4px}
.pills{display:flex;flex-wrap:wrap;gap:6px}
.pill{border:1px solid var(--line);background:var(--input);color:var(--text);padding:7px 14px;border-radius:999px;cursor:pointer;font:inherit}
.pill:hover{background:var(--hover)}
.pill.on{background:var(--accent);border-color:var(--accent);color:#fff}
.sw{display:flex;gap:10px}
.swatch{width:24px;height:24px;border-radius:50%;border:0;cursor:pointer;outline:2px solid transparent;outline-offset:3px}
.swatch.on{outline-color:var(--accent)}
.switch{position:relative;width:42px;height:24px;display:inline-block;flex:none}
.switch input{opacity:0;width:0;height:0}
.switch span{position:absolute;inset:0;background:var(--active);border-radius:999px;transition:.2s;cursor:pointer}
.switch span::after{content:"";position:absolute;left:3px;top:3px;width:18px;height:18px;border-radius:50%;background:#fff;transition:.2s}
.switch input:checked+span{background:var(--accent)}
.switch input:checked+span::after{transform:translateX(18px)}
input[type=range]{accent-color:var(--accent);width:180px;vertical-align:middle}
.zv{display:inline-block;width:48px;text-align:right;color:var(--muted)}
.hint{color:var(--muted);font-size:13px;margin:0 0 12px;line-height:1.45}
.gname{font-size:11px;text-transform:uppercase;letter-spacing:.5px;color:var(--muted);margin:12px 0 6px}
.chks{display:flex;flex-wrap:wrap;gap:6px}
.chk{display:flex;align-items:center;gap:7px;padding:6px 10px;border:1px solid var(--line);border-radius:8px;background:var(--input);cursor:pointer}
.chk input{accent-color:var(--accent);margin:0}
.chk img{width:16px;height:16px}
.item{display:flex;align-items:center;gap:10px;padding:8px 0;border-bottom:1px solid var(--line)}
.item img{width:18px;height:18px}
.item .n{color:var(--strong)}
.item .u{color:var(--muted);flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:12.5px}
.btn{border:0;background:var(--accent);color:#fff;padding:8px 14px;border-radius:8px;cursor:pointer;font:inherit}
.btn.ghost{background:transparent;color:var(--text);border:1px solid var(--line);padding:5px 10px}
.btn.ghost:hover{background:var(--hover)}
.add{display:flex;gap:8px;margin-top:12px;flex-wrap:wrap}
.add input,.add select{flex:1;min-width:140px;padding:8px 10px;border-radius:8px;border:1px solid var(--line);background:var(--input);color:var(--text);font:inherit;outline:none}
.add select{flex:0 0 auto;min-width:130px}
.add input:focus,.add select:focus{border-color:var(--accent)}
.empty{color:var(--muted)}
.pmsg{margin-top:10px;font-size:13px;min-height:18px}
.pmsg.ok{color:#22c55e}
.pmsg.err{color:#ef4444}
p{margin:0 0 6px;line-height:1.45}
ul{margin:0;padding-left:18px;line-height:1.6}
</style></head><body>
<div class="wrap">
<h1>Настройки</h1>

<section id="look">
  <h2>Оформление</h2>
  <div class="row first"><div>Дизайн окна<div class="hint" style="margin:2px 0 0">Графит: ИИ-вкладки сверху и своя рамка окна. Классика: обычное окно Windows и панель слева.</div></div><div class="pills">__DESIGNS__</div></div>
  <div class="row"><div>Тема</div><div class="pills">__THEMES__</div></div>
  <div class="row"><div>Цвет акцента</div><div class="sw">__ACCENTS__</div></div>
  <div class="row"><div>Названия ИИ рядом с иконками</div>
    <label class="switch"><input type="checkbox"__LABELS__ onchange="send('set:labels='+(this.checked?1:0))"><span></span></label></div>
  <div class="row"><div>Масштаб сайтов</div>
    <div><input type="range" min="50" max="200" step="10" value="__ZOOM__"
      oninput="document.getElementById('zv').textContent=this.value+'%'"
      onchange="send('set:zoom='+this.value)"><span class="zv" id="zv">__ZOOM__%</span></div></div>
</section>

<section id="security">
  <h2>Защита PIN-кодом</h2>
  <p class="hint">__PINSTATUS__</p>
  <div class="add">
    __PINCUR__
    <input id="pn" type="password" inputmode="numeric" maxlength="8" placeholder="Новый PIN (4–8 цифр)">
    <input id="pr" type="password" inputmode="numeric" maxlength="8" placeholder="Повторите новый PIN">
  </div>
  <div class="add">
    <button class="btn" onclick="pinSet()">__PINBTN__</button>
    __PINOFF__
  </div>
  <div class="pmsg ok" id="pinmsg">__PINFLASH__</div>
</section>

<section id="startup">
  <h2>Запуск, трей и память</h2>
  <div class="row first"><div>Запускать вместе с Windows<div class="hint" style="margin:2px 0 0">Программа тихо запустится в трей (значок возле часов), и таймеры со статистикой будут работать сразу.</div></div>
    <label class="switch"><input type="checkbox"__AUTOSTART__ onchange="send('set:autostart='+(this.checked?1:0))"><span></span></label></div>
  <div class="row"><div>Крестик прячет программу в трей<div class="hint" style="margin:2px 0 0">Чаты остаются открытыми. Выйти совсем: правый клик по значку в трее → «Выход». Если стоит PIN-код, программа заблокируется.</div></div>
    <label class="switch"><input type="checkbox"__TRAY__ onchange="send('set:tray='+(this.checked?1:0))"><span></span></label></div>
  <div class="row"><div>Освобождать память<div class="hint" style="margin:2px 0 0">Каждый открытый сайт занимает много памяти. Сайты, которые давно не были на экране, закроются; при следующем открытии загрузятся заново. Вход и история чатов сохраняются, но неотправленный текст пропадёт. Музыка и голос не закрываются.</div></div><div class="pills">__SLEEPS__</div></div>
</section>

<section id="updates">
  <h2>Обновления через GitHub</h2>
  <p class="hint">Адрес программы на GitHub уже вписан, настраивать ничего не нужно. Раз в 12 часов программа смотрит последний релиз; если там версия новее, на кнопке GitHub (на верхней полосе) загорится жёлтая точка, а обновление скачается само.</p>
  <div class="row first"><div>Версия программы</div><div>__VERSION__</div></div>
  <div class="add">
    <input id="repo" value="__REPO__" placeholder="Репозиторий программы: владелец/название" maxlength="120">
    <button class="btn" onclick="saveRepo()">Проверить сейчас</button>
  </div>
  <div class="row"><div>Скачивать обновления автоматически<div class="hint" style="margin:2px 0 0">Новая версия скачается сама. Установится после вашего согласия или при следующем запуске программы. Нужно, чтобы к релизу на GitHub был приложен файл .exe (его собирает GitHub сам).</div></div>
    <label class="switch"><input type="checkbox"__AUTOUPD__ onchange="send('set:autoupd='+(this.checked?1:0))"><span></span></label></div>
  <div class="pmsg" id="updmsg">__UPDSTATUS__</div>
  __UPDLINK__
</section>

<section id="accounts">
  <h2>Вторые аккаунты</h2>
  <p class="hint">Отдельный вход на том же сайте. Например, друг заходит в свой ChatGPT, а ваш остаётся открытым.
    Быстрый способ: правый клик по иконке сайта в панели. Когда аккаунт больше не нужен, удалите его, и вход сотрётся.</p>
  __ACCOUNTS__
  <div class="add">
    <select id="ab">__BASES__</select>
    <input id="an" placeholder="Название (необязательно), например «ChatGPT друга»">
    <button class="btn" onclick="addAcc()">Добавить</button>
  </div>
</section>

<section id="translate">
  <h2>Переводчик</h2>
  <p class="hint">Кнопка 文A в панели слева открывает переводчик справа от сайта. Можно переводить, не закрывая чат.</p>
  <div class="pills">__TRANSLATORS__</div>
</section>

<section id="sites">
  <h2>Сайты в панели</h2>
  <p class="hint">Снимите галочку, чтобы спрятать сайт из панели. Вход в аккаунт при этом сохранится.</p>
  __SITES__
</section>

<section id="custom">
  <h2>Мои сайты</h2>
  __CUSTOM__
  <div class="add">
    <input id="nn" placeholder="Название">
    <input id="nu" placeholder="Адрес, например example.com">
    <button class="btn" onclick="addSite()">Добавить</button>
  </div>
</section>

<section id="help">
  <h2>Подсказки</h2>
  <ul>
    <li><b>&#x25EB; Два ИИ рядом</b>: нажмите кнопку и выберите второй ИИ. Он откроется справа, а снизу появится строка «Спросить оба ИИ».</li>
    <li><b>Спросить оба ИИ</b>: напишите вопрос в нижней строке, и он уйдёт сразу в оба чата. Если на каком-то сайте вопрос только вставился, нажмите там Enter.</li>
    <li><b>&#x2192; &#x2190; Мост</b>: выделите мышкой ответ одного ИИ и нажмите стрелку. Текст вставится в поле ввода другого ИИ.</li>
    <li><b>&#x23F1;&#xFE0E; Таймеры лимитов</b>: поставьте таймер, когда ИИ упёрся в лимит. На иконке появится обратный отсчёт, а когда время выйдет, программа сообщит. У Claude и ChatGPT программа сама ищет на странице, во сколько снимется лимит.</li>
    <li><b>Расписание</b> (кнопка с часами): ИИ получит ваше сообщение в нужное время, а ответ сохранится на странице «Расписание». Компьютер должен быть включён, а программа запущена (хватит и трея).</li>
    <li><b>Статистика</b> (кнопка с графиком): сколько времени и сообщений в каждом ИИ и аккаунте по дням, а также работают ли сами сервисы.</li>
    <li><b>Трей</b>: крестик прячет программу к часам. Нажмите на значок, чтобы вернуть окно.</li>
    <li><b>&#x270E; Мои промты</b>: сохранённые запросы. «Вставить» кладёт текст прямо в поле ввода ИИ.</li>
    <li><b>Правый клик</b> по иконке: у встроенного сайта — второй аккаунт, у своего сайта или аккаунта — убрать.</li>
  </ul>
</section>

<section>
  <h2>О программе</h2>
  <p>AI Hub __VERSION__</p>
  <p class="hint">Входы в аккаунты хранятся в папке %LOCALAPPDATA%\AI Hub, как в обычном браузере. Пароли от сайтов программа не видит и не хранит.</p>
</section>
</div>
<script>
function send(m){window.ipc.postMessage(m)}
function pick(b,m){
  b.parentNode.querySelectorAll('.on').forEach(function(x){x.classList.remove('on')});
  b.classList.add('on'); send(m);
}
function setTheme(t){document.documentElement.setAttribute('data-theme',t)}
function setAccent(c){document.documentElement.style.setProperty('--accent',c)}
function val(id){var e=document.getElementById(id);return e?e.value.trim():''}
function addSite(){
  var n=val('nn'), u=val('nu');
  if(!n||!u){alert('Введите название и адрес сайта');return}
  send('add:'+n.replace(/\n/g,' ')+'\n'+u);
}
function addAcc(){send('acc:add\n'+val('ab')+'\n'+val('an').replace(/\n/g,' '))}
function pinResult(ok,m){var e=document.getElementById('pinmsg');e.textContent=m;e.className='pmsg '+(ok?'ok':'err')}
function pinSet(){
  var n=val('pn'), r=val('pr');
  if(!/^[0-9]{4,8}$/.test(n)) return pinResult(false,'PIN-код должен состоять из 4–8 цифр.');
  if(n!==r) return pinResult(false,'PIN-коды не совпадают.');
  send('pin:set\n'+val('pc')+'\n'+n);
}
function pinOff(){
  var c=val('pc');
  if(!c) return pinResult(false,'Введите текущий PIN-код.');
  send('pin:off\n'+c);
}
function saveRepo(){
  var r=document.getElementById('repo').value.trim();
  send('set:repo='+r);
  send('upd:check');
}
function goTo(s){
  var e=s&&document.getElementById(s);
  if(e) e.scrollIntoView({behavior:'smooth'}); else window.scrollTo(0,0);
}
document.getElementById('nu').addEventListener('keydown',function(e){if(e.key==='Enter')addSite()});
goTo('__SECTION__');
</script>
</body></html>"##;

// ============================ Таймеры лимитов ============================

pub fn timers_html(sites: &[Site], timers: &HashMap<String, u64>, cfg: &Settings, dark: bool) -> String {
    // Сначала Claude и ChatGPT (и их вторые аккаунты), потом остальные чаты.
    let mut list: Vec<&Site> = sites.iter().filter(|s| s.base == "claude" || s.base == "chatgpt").collect();
    list.extend(sites.iter().filter(|s| s.group == "Чаты" && s.base != "claude" && s.base != "chatgpt"));

    let rows: String = list
        .iter()
        .map(|s| {
            let until = timers.get(&s.id).copied().unwrap_or(0);
            let auto = if s.base == "claude" || s.base == "chatgpt" {
                "<span class=\"auto\" title=\"Программа сама ищет на странице надпись о лимите\">авто</span>"
            } else {
                ""
            };
            let letter = esc(&s.name.chars().next().unwrap_or('?').to_uppercase().to_string());
            format!(
                "<div class=\"row\" data-id=\"{id}\" data-until=\"{until}\">\
                 <div class=\"top\"><span class=\"ic\"><img src=\"{fav}\" onerror=\"this.replaceWith(document.createTextNode('{letter}'))\"></span>\
                 <span class=\"nm\">{name}</span>{auto}<span class=\"st\"></span></div>\
                 <div class=\"acts\">\
                 <button class=\"b\" onclick=\"add(this,60)\">+1 ч</button>\
                 <button class=\"b\" onclick=\"add(this,180)\">+3 ч</button>\
                 <button class=\"b\" onclick=\"add(this,300)\">+5 ч</button>\
                 <input type=\"time\" class=\"tm\" title=\"Во сколько снимется лимит\">\
                 <button class=\"b\" onclick=\"at(this)\">До</button>\
                 <button class=\"b x\" onclick=\"clr(this)\" title=\"Убрать таймер\">&#x2715;</button></div></div>",
                id = esc(&s.id),
                fav = favicon(&s.url),
                name = esc(&s.name),
            )
        })
        .collect();
    page(TIMERS_TEMPLATE, dark, cfg.accent_hex()).replace("__ROWS__", &rows)
}

const TIMERS_TEMPLATE: &str = r##"<!doctype html>
<html data-theme="__THEME__" style="--accent:__ACCENT__"><head><meta charset="utf-8"><style>
__THEME_CSS__
html,body{margin:0;height:100%}
body{background:var(--panel);color:var(--text);font:13.5px "Segoe UI",sans-serif;border-left:1px solid var(--line);box-sizing:border-box;display:flex;flex-direction:column}
.head{padding:14px 14px 4px}
h1{font-size:16px;margin:0 0 4px;color:var(--strong);font-weight:600}
.hint{color:var(--muted);font-size:12px;line-height:1.45;margin:0 0 8px}
.list{flex:1;overflow-y:auto;padding:4px 10px 12px}
.row{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:10px 12px;margin-bottom:8px}
.row.on{border-color:color-mix(in srgb, var(--accent) 60%, var(--line))}
.top{display:flex;align-items:center;gap:8px}
.ic{width:22px;height:22px;border-radius:6px;background:#fff;display:flex;align-items:center;justify-content:center;overflow:hidden;color:#222;font-weight:700;font-size:12px;flex:none}
.ic img{width:16px;height:16px}
.nm{color:var(--strong);font-weight:600}
.auto{font-size:10px;color:var(--muted);border:1px solid var(--line);border-radius:5px;padding:0 4px}
.st{margin-left:auto;font-size:12.5px;color:var(--muted);text-align:right;font-variant-numeric:tabular-nums}
.row.on .st{color:var(--accent);font-weight:600}
.acts{display:flex;gap:4px;margin-top:8px;flex-wrap:nowrap;align-items:center}
.b{border:1px solid var(--line);background:var(--input);color:var(--text);border-radius:7px;padding:4px 8px;cursor:pointer;font:inherit;font-size:12px}
.b:hover{background:var(--hover)}
.b.x{margin-left:auto}
.tm{width:84px;box-sizing:border-box;background:var(--input);color:var(--text);border:1px solid var(--line);border-radius:7px;padding:3px 6px;font:inherit;font-size:12px;color-scheme:light dark}
</style></head><body>
<div class="head">
  <h1>Таймеры лимитов</h1>
  <p class="hint">Когда ИИ пишет, что лимит закончился, поставьте таймер. Программа покажет обратный отсчёт на иконке и скажет, когда можно продолжать.
  У Claude и ChatGPT («авто») программа сама пробует найти на странице, во сколько снимется лимит.</p>
</div>
<div class="list">__ROWS__</div>
<script>
function send(m){window.ipc.postMessage(m)}
function row(b){return b.closest('.row')}
function add(b,min){send('timer:add:'+row(b).dataset.id+':'+min)}
function clr(b){send('timer:clear:'+row(b).dataset.id)}
function at(b){
  var r=row(b), v=r.querySelector('.tm').value; if(!v) return;
  var p=v.split(':'), d=new Date(); d.setHours(+p[0],+p[1],0,0);
  if(d.getTime()<=Date.now()) d.setTime(d.getTime()+86400000);
  send('timer:at:'+r.dataset.id+':'+d.getTime());
}
function pad(n){return (n<10?'0':'')+n}
function tick(){
  document.querySelectorAll('.row').forEach(function(r){
    var u=+r.dataset.until, st=r.querySelector('.st'), left=u-Date.now();
    if(!u){r.classList.remove('on'); st.textContent='лимита нет'; return}
    r.classList.add('on');
    if(left<=0){st.textContent='уже можно ✓';return}
    var m=Math.ceil(left/60000), h=Math.floor(m/60), d=new Date(u);
    st.textContent='через '+(h?h+' ч ':'')+(m%60)+' мин · в '+pad(d.getHours())+':'+pad(d.getMinutes());
  });
}
tick(); setInterval(tick,10000);
function setTheme(t){document.documentElement.setAttribute('data-theme',t)}
</script>
</body></html>"##;

// ============================ Статистика ============================

/// data — готовый JSON: {"today":..,"sites":[..],"rows":[..],"status":[..]}
pub fn stats_html(data: &str, dark: bool, accent: &str) -> String {
    page(STATS_TEMPLATE, dark, accent).replace("__DATA__", data)
}

/// Список сайтов для страницы статистики (JSON).
pub fn stats_sites_json(sites: &[Site]) -> String {
    let items: Vec<String> = sites
        .iter()
        .map(|s| {
            let kind = match s.kind {
                Kind::Builtin => "b",
                Kind::Account => "a",
                Kind::Custom => "c",
            };
            format!(
                "{{\"id\":{},\"name\":{},\"base\":{},\"kind\":\"{kind}\",\"badge\":{},\"fav\":{}}}",
                crate::js_str(&s.id),
                crate::js_str(&s.name),
                crate::js_str(&s.base),
                crate::js_str(&s.badge),
                crate::js_str(&favicon(&s.url).replace("&amp;", "&")),
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

const STATS_TEMPLATE: &str = r##"<!doctype html>
<html data-theme="__THEME__" style="--accent:__ACCENT__"><head><meta charset="utf-8"><style>
__THEME_CSS__
html[data-theme=dark]{--grid:#2a2c33;--tip:#26282f}
html[data-theme=light]{--grid:#e7e8ec;--tip:#ffffff}
body{margin:0;background:var(--bg);color:var(--text);font:14px "Segoe UI",sans-serif}
.wrap{max-width:1000px;margin:0 auto;padding:26px 24px 60px}
.top{display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap;margin-bottom:16px}
h1{color:var(--strong);font-size:24px;font-weight:600;margin:0}
h2{font-size:16px;color:var(--strong);margin:0;font-weight:600}
.sub{color:var(--muted);font-size:12.5px;margin:4px 0 0;line-height:1.45}
.pills{display:flex;gap:4px;background:var(--input);border:1px solid var(--line);border-radius:999px;padding:3px}
.pill{border:0;background:transparent;color:var(--text);padding:5px 13px;border-radius:999px;cursor:pointer;font:inherit;font-size:13px}
.pill:hover{color:var(--strong)}
.pill.on{background:var(--accent);color:#fff}
.tiles{display:grid;grid-template-columns:repeat(4,1fr);gap:12px;margin-bottom:14px}
.tile{background:var(--card);border:1px solid var(--line);border-radius:14px;padding:14px 16px}
.tile .k{color:var(--muted);font-size:12.5px}
.tile .v{color:var(--strong);font-size:24px;font-weight:600;margin-top:4px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.tile .v small{font-size:13px;font-weight:400;color:var(--muted)}
.card{background:var(--card);border:1px solid var(--line);border-radius:14px;padding:16px 18px;margin-bottom:14px}
.chead{display:flex;align-items:flex-start;justify-content:space-between;gap:12px;flex-wrap:wrap;margin-bottom:10px}
.legend{display:flex;flex-wrap:wrap;gap:6px 14px;font-size:12.5px;color:var(--text);margin-bottom:8px;min-height:18px}
.legend span{display:inline-flex;align-items:center;gap:6px}
.sw{width:10px;height:10px;border-radius:3px;display:inline-block;flex:none}
#chart{position:relative;min-height:230px}
#chart svg{display:block}
.ax{fill:var(--muted);font-size:11px;font-family:"Segoe UI",sans-serif}
.tip{position:absolute;pointer-events:none;background:var(--tip);border:1px solid var(--line);border-radius:10px;padding:8px 10px;font-size:12.5px;
  box-shadow:0 8px 24px rgba(0,0,0,.25);min-width:150px;display:none;z-index:2}
.tip b{color:var(--strong);display:block;margin-bottom:4px}
.tip .r{display:flex;align-items:center;gap:6px;justify-content:space-between}
.tip .r span:first-child{display:inline-flex;align-items:center;gap:6px}
.tip .tot{border-top:1px solid var(--line);margin-top:5px;padding-top:5px;color:var(--strong)}
.empty{color:var(--muted);padding:40px 10px;text-align:center;line-height:1.5}
table{width:100%;border-collapse:collapse;font-size:13.5px}
th{color:var(--muted);font-weight:400;font-size:12px;text-align:right;padding:6px 8px;border-bottom:1px solid var(--line)}
th:first-child,td:first-child{text-align:left}
td{padding:7px 8px;border-bottom:1px solid var(--line);text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}
tr.g td{color:var(--strong)}
tr.g td:first-child{font-weight:600}
tr.c td:first-child{padding-left:30px;color:var(--text)}
tr.tot td{border-bottom:0;color:var(--strong);font-weight:600;padding-top:10px}
.nm{display:inline-flex;align-items:center;gap:8px}
.fav{width:16px;height:16px;border-radius:4px;background:#fff;flex:none}
.acc{font-size:10.5px;color:var(--muted);border:1px solid var(--line);border-radius:5px;padding:0 4px}
.bar{width:120px}
.bar div{height:6px;border-radius:3px;background:var(--hover);overflow:hidden}
.bar i{display:block;height:100%;border-radius:3px;background:var(--accent)}
.sgrid{display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:12px}
.svc{background:var(--card);border:1px solid var(--line);border-radius:14px;padding:12px 14px}
.svc .h{display:flex;align-items:center;gap:8px}
.svc .n{color:var(--strong);font-weight:600;flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.chip{display:inline-flex;align-items:center;gap:6px;font-size:12px;color:var(--strong);margin-top:8px}
.chip i{width:16px;height:16px;border-radius:50%;display:inline-flex;align-items:center;justify-content:center;font-style:normal;font-size:10px;font-weight:700;color:#fff}
.chip.ok i{background:#0aac23}.chip.warn i{background:#fbb315;color:#0b0b0b}.chip.ser i{background:#f18a59}.chip.bad i{background:#dc3c3d}.chip.wait i{background:var(--muted)}
.ping{float:right;color:var(--muted);font-size:12px;margin-top:9px;font-variant-numeric:tabular-nums}
.spark{display:block;width:100%;height:38px;margin:8px 0 6px}
.meta{color:var(--muted);font-size:11.5px;line-height:1.45}
.btn{border:1px solid var(--line);background:var(--input);color:var(--text);border-radius:8px;padding:6px 12px;cursor:pointer;font:inherit;font-size:13px}
.btn:hover{background:var(--hover)}
@media (max-width:760px){.tiles{grid-template-columns:repeat(2,1fr)}.bar{display:none}}
</style></head><body>
<div class="wrap">
<div class="top">
  <h1>Статистика</h1>
  <div class="pills" id="period">
    <button class="pill on" data-p="7">7 дней</button><button class="pill" data-p="30">30 дней</button><button class="pill" data-p="0">Всё время</button>
  </div>
</div>

<div class="tiles" id="tiles"></div>

<div class="card">
  <div class="chead">
    <div><h2>Как я пользуюсь ИИ</h2>
      <p class="sub">Время считается, пока вы что-то делаете на сайте (печатаете, листаете, двигаете мышкой).<br>Сообщение засчитывается, когда вы нажимаете Enter или кнопку «Отправить».</p></div>
    <div class="pills" id="metric"><button class="pill on" data-m="secs">Время</button><button class="pill" data-m="msgs">Сообщения</button></div>
  </div>
  <div class="legend" id="legend"></div>
  <div id="chart"></div>
</div>

<div class="card">
  <div class="chead"><div><h2>Все профили</h2><p class="sub">Встроенные сайты, их вторые аккаунты и ваши сайты за выбранный период.</p></div></div>
  <div id="table"></div>
</div>

<div class="card">
  <div class="chead">
    <div><h2>Работают ли сервисы</h2>
      <p class="sub">Программа проверяет сайты раз в 5 минут, пока она запущена (и в трее тоже).
      У ChatGPT, Claude, DeepSeek и ElevenLabs виден ещё и официальный статус. График — скорость ответа за сутки.</p></div>
    <button class="btn" id="chk" onclick="checkNow()">Проверить сейчас</button>
  </div>
  <div class="sgrid" id="status"></div>
</div>
</div>
<script>
var D=__DATA__, period=7, metric='secs';
var PAL={light:['#257de0','#f47230','#00b894','#f2a600','#ee7fac','#008a17','#6a4ce2'],
         dark:['#338ced','#e76624','#00a888','#d28e05','#e24d8b','#0aac23','#9887ef']};
var MON=['янв','фев','мар','апр','мая','июн','июл','авг','сен','окт','ноя','дек'];
function send(m){window.ipc.postMessage(m)}
function isDark(){return document.documentElement.getAttribute('data-theme')==='dark'}
function setTheme(t){document.documentElement.setAttribute('data-theme',t);render()}
function update(d){D=d;var b=document.getElementById('chk');b.disabled=false;b.textContent='Проверить сейчас';render()}
function checkNow(){var b=document.getElementById('chk');b.disabled=true;b.textContent='Проверяю…';send('status:check')}
function z(n){return (n<10?'0':'')+n}
function pd(s){var p=s.split('-');return new Date(+p[0],+p[1]-1,+p[2])}
function fd(d){return d.getFullYear()+'-'+z(d.getMonth()+1)+'-'+z(d.getDate())}
function nice(s){var d=pd(s);return d.getDate()+' '+MON[d.getMonth()]}
function esc(s){return String(s).replace(/[&<>"']/g,function(c){return '&#'+c.charCodeAt(0)+';'})}
function dur(s){
  if(s<=0) return '0'; if(s<60) return '<1 мин';
  var m=Math.round(s/60),h=Math.floor(m/60); m%=60;
  return h?(h+' ч'+(m?' '+m+' мин':'')):(m+' мин');
}
function val(v){return metric==='secs'?dur(v):String(v)}
function siteOf(id){for(var i=0;i<D.sites.length;i++) if(D.sites[i].id===id) return D.sites[i]; return null}
function groupOf(id){var s=siteOf(id); if(!s) return '?'; return s.base||s.id}
function groupName(g){if(g==='?') return 'Удалённые аккаунты'; var s=siteOf(g); return s?s.name:g}
function fav(id,cls){var s=siteOf(id); return s?'<img class="'+(cls||'fav')+'" src="'+esc(s.fav)+'" onerror="this.style.visibility=\'hidden\'">':'<span class="fav"></span>'}

// Дни выбранного периода, от старого к новому.
function days(){
  var t=pd(D.today), n=period;
  if(!n){
    var min=D.today; D.rows.forEach(function(r){if(r[0]<min)min=r[0]});
    n=Math.round((t-pd(min))/86400000)+1; n=Math.max(7,Math.min(n,130));
  }
  var out=[]; for(var i=n-1;i>=0;i--) out.push(fd(new Date(t.getFullYear(),t.getMonth(),t.getDate()-i)));
  return out;
}
// Цвет закреплён за ИИ (по всей истории), а не за местом в выбранном периоде.
function colors(){
  var tot={}; D.rows.forEach(function(r){var g=groupOf(r[1]); tot[g]=(tot[g]||0)+r[2]+r[3]*30});
  var gs=Object.keys(tot).sort(function(a,b){return tot[b]-tot[a]||(a<b?-1:1)});
  var pal=isDark()?PAL.dark:PAL.light, c={};
  gs.forEach(function(g,i){c[g]=i<pal.length?pal[i]:null}); return c;
}
function render(){
  var ds=days(), inP={}; ds.forEach(function(d){inP[d]=1});
  var rows=D.rows.filter(function(r){return inP[r[0]]});
  var C=colors(), other=isDark()?'#62656f':'#a3a6ae';
  function key(g){return C[g]?g:'~'}
  function col(k){return k==='~'?other:C[k]}
  function kname(k){return k==='~'?'Другие':groupName(k)}
  var T={s:0,m:0,l:0}, byG={}, byId={}, perDay={}, kTot={};
  function add(o,r){o.s+=r[2];o.m+=r[3];o.l+=r[4]}
  rows.forEach(function(r){
    var g=groupOf(r[1]), k=key(g), v=metric==='secs'?r[2]:r[3];
    add(T,r); add(byG[g]=byG[g]||{s:0,m:0,l:0},r); add(byId[r[1]]=byId[r[1]]||{s:0,m:0,l:0},r);
    var p=perDay[r[0]]=perDay[r[0]]||{}; p[k]=(p[k]||0)+v; kTot[k]=(kTot[k]||0)+v;
  });
  // Плитки
  var fav1='—', best=0; for(var g in byG){if(byG[g].s>best){best=byG[g].s;fav1=groupName(g)}}
  document.getElementById('tiles').innerHTML=
    '<div class="tile"><div class="k">Время в ИИ</div><div class="v">'+dur(T.s)+'</div></div>'+
    '<div class="tile"><div class="k">Сообщений</div><div class="v">'+T.m+'</div></div>'+
    '<div class="tile"><div class="k">Упёрлись в лимит</div><div class="v">'+T.l+' <small>раз</small></div></div>'+
    '<div class="tile"><div class="k">Больше всего времени</div><div class="v" title="'+esc(fav1)+'">'+esc(fav1)+'</div></div>';
  var keys=Object.keys(kTot).filter(function(k){return kTot[k]>0}).sort(function(a,b){
    if(a==='~') return 1; if(b==='~') return -1; return kTot[b]-kTot[a]});
  document.getElementById('legend').innerHTML=keys.map(function(k){
    return '<span><i class="sw" style="background:'+col(k)+'"></i>'+esc(kname(k))+'</span>'}).join('');
  chart(ds,perDay,keys,col,kname);
  table(byG,byId,C,other,T);
  status();
}
function chart(ds,perDay,keys,col,kname){
  var el=document.getElementById('chart');
  var max=0; ds.forEach(function(d){var s=0,p=perDay[d]||{}; for(var k in p) s+=p[k]; if(s>max) max=s});
  if(!max){el.innerHTML='<div class="empty">За этот период пока нет данных.<br>Статистика начнёт копиться, как только вы поработаете с ИИ в программе.</div>';return}
  var W=Math.max(320,el.clientWidth), H=230, L=52, R=6, TP=10, B=24, pw=W-L-R, ph=H-TP-B;
  var steps=metric==='secs'?[60,300,600,900,1800,3600,7200,10800,14400,21600,28800,43200]:[1,2,5,10,20,25,50,100,200,500,1000];
  var step=steps[steps.length-1]; for(var i=0;i<steps.length;i++){if(max/steps[i]<=4){step=steps[i];break}}
  var top=Math.ceil(max/step)*step, n=ds.length, bw=pw/n, gap=Math.max(1,Math.min(8,bw*0.3)), w=Math.max(2,Math.min(bw-gap,46));
  function y(v){return TP+ph-v/top*ph}
  var s='<svg width="'+W+'" height="'+H+'">';
  for(var v=0;v<=top+0.001;v+=step){
    var yy=Math.round(y(v))+0.5;
    s+='<line x1="'+L+'" x2="'+(W-R)+'" y1="'+yy+'" y2="'+yy+'" stroke="var(--grid)"/>';
    var lab=metric==='secs'?(v>=3600?(Math.round(v/360)/10)+' ч':(v/60)+' мин'):String(v);
    s+='<text class="ax" x="'+(L-8)+'" y="'+(yy+4)+'" text-anchor="end">'+lab+'</text>';
  }
  var every=Math.ceil(n/(W<600?5:9));
  ds.forEach(function(d,i){
    var x=L+i*bw+(bw-w)/2, base=TP+ph, p=perDay[d]||{}, segs=[];
    keys.forEach(function(k){if(p[k]) segs.push(k)});
    segs.forEach(function(k,j){
      var hh=p[k]/top*ph; base-=hh;
      if(j===segs.length-1){
        var r=Math.min(4,w/2,hh);
        s+='<path fill="'+col(k)+'" d="M'+x+','+(base+hh)+'V'+(base+r)+'Q'+x+','+base+' '+(x+r)+','+base+'H'+(x+w-r)+'Q'+(x+w)+','+base+' '+(x+w)+','+(base+r)+'V'+(base+hh)+'Z"/>';
      }else{
        s+='<rect x="'+x+'" y="'+(base+2)+'" width="'+w+'" height="'+Math.max(0,hh-2)+'" fill="'+col(k)+'"/>';
      }
    });
    if((n-1-i)%every===0) s+='<text class="ax" x="'+(x+w/2)+'" y="'+(H-6)+'" text-anchor="middle">'+nice(d)+'</text>';
    s+='<rect class="hit" data-i="'+i+'" x="'+(L+i*bw)+'" y="'+TP+'" width="'+bw+'" height="'+ph+'" fill="transparent"/>';
  });
  s+='</svg><div class="tip" id="tip"></div>';
  el.innerHTML=s;
  var tip=document.getElementById('tip');
  el.querySelectorAll('.hit').forEach(function(h){
    h.addEventListener('mouseenter',function(){
      var i=+h.dataset.i, d=ds[i], p=perDay[d]||{}, tot=0;
      var ks=keys.filter(function(k){return p[k]}).sort(function(a,b){return p[b]-p[a]});
      ks.forEach(function(k){tot+=p[k]});
      tip.innerHTML='<b>'+nice(d)+'</b>'+(ks.length?ks.map(function(k){
        return '<div class="r"><span><i class="sw" style="background:'+col(k)+'"></i>'+esc(kname(k))+'</span><span>'+val(p[k])+'</span></div>'}).join('')+
        (ks.length>1?'<div class="r tot"><span>Всего</span><span>'+val(tot)+'</span></div>':''):'<div class="r">нет данных</div>');
      tip.style.display='block';
      var cx=L+i*bw+bw/2, tw=tip.offsetWidth;
      tip.style.left=(cx+tw+14>W?cx-tw-10:cx+10)+'px'; tip.style.top='8px';
      h.setAttribute('fill','rgba(127,127,127,.08)');
    });
    h.addEventListener('mouseleave',function(){tip.style.display='none';h.setAttribute('fill','transparent')});
  });
}
function table(byG,byId,C,other,T){
  var el=document.getElementById('table');
  var gs=Object.keys(byG).sort(function(a,b){return byG[b].s-byG[a].s||byG[b].m-byG[a].m});
  if(!gs.length){el.innerHTML='<div class="empty">Пока пусто.</div>';return}
  var maxS=Math.max(1,T.s);
  function cells(o){return '<td>'+dur(o.s)+'</td><td>'+o.m+'</td><td>'+o.l+'</td>'+
    '<td class="bar"><div><i style="width:'+(o.s/maxS*100).toFixed(1)+'%"></i></div></td>'}
  var h='<table><thead><tr><th>Профиль</th><th>Время</th><th>Сообщений</th><th>Лимитов</th><th class="bar">Доля времени</th></tr></thead><tbody>';
  gs.forEach(function(g){
    var ids=Object.keys(byId).filter(function(id){return groupOf(id)===g}).sort(function(a,b){return byId[b].s-byId[a].s});
    var dot='<i class="sw" style="background:'+(C[g]||other)+'"></i>';
    var single=ids.length===1&&(ids[0]===g||g==='?');
    h+='<tr class="g"><td><span class="nm">'+dot+(g==='?'?'':fav(g))+esc(groupName(g))+(single||g==='?'?'':' <span class="acc">'+ids.length+(ids.length<5?' профиля':' профилей')+'</span>')+'</span></td>'+cells(byG[g])+'</tr>';
    if(!single&&g!=='?') ids.forEach(function(id){
      var s=siteOf(id), lab=s&&s.kind==='a'?'аккаунт '+esc(s.badge):'основной';
      h+='<tr class="c"><td><span class="nm">'+fav(id)+esc(s?s.name:'?')+' <span class="acc">'+lab+'</span></span></td>'+cells(byId[id])+'</tr>';
    });
  });
  h+='<tr class="tot"><td>Все профили</td><td>'+dur(T.s)+'</td><td>'+T.m+'</td><td>'+T.l+'</td><td class="bar"></td></tr></tbody></table>';
  el.innerHTML=h;
}
function chip(s){
  if(!s.last) return ['wait','…','Ещё не проверялось'];
  if(s.ping<0) return ['bad','✕','Не отвечает'];
  switch(s.ind){
    case 'none': return ['ok','✓','Работает'];
    case 'minor': return ['warn','!','Небольшие сбои'];
    case 'major': return ['ser','!','Серьёзные сбои'];
    case 'critical': return ['bad','✕','Не работает'];
    case 'maintenance': return ['warn','⚙','Технические работы'];
  }
  return ['ok','✓','Сайт отвечает'];
}
function ago(t){var m=Math.round((Date.now()-t)/60000); return m<1?'только что':m<60?m+' мин назад':Math.floor(m/60)+' ч назад'}
function spark(pts){
  var W=200,H=38,now=Date.now(),from=now-86400000,max=1;
  pts.forEach(function(p){if(p[1]>max)max=p[1]});
  var line='',ok=0,sum=0,bad='';
  pts.forEach(function(p){
    var x=((p[0]-from)/86400000*W).toFixed(1);
    if(p[1]<0){bad+='<rect x="'+(x-1)+'" y="'+(H-10)+'" width="2" height="10" rx="1" fill="#dc3c3d"/>';line+=' ';return}
    ok++;sum+=p[1];
    line+=(line===''||line.slice(-1)===' '?'M':'L')+x+','+(H-3-(p[1]/max)*(H-8)).toFixed(1);
  });
  var title=ok?'Средний ответ за сутки: '+Math.round(sum/ok)+' мс, самый долгий: '+max+' мс':'Нет данных за сутки';
  return '<svg class="spark" viewBox="0 0 '+W+' '+H+'" preserveAspectRatio="none"><title>'+title+'</title>'+
    '<line x1="0" x2="'+W+'" y1="'+(H-0.5)+'" y2="'+(H-0.5)+'" stroke="var(--grid)"/>'+
    '<path d="'+line.replace(/ /g,'')+'" fill="none" stroke="var(--accent)" stroke-width="2" vector-effect="non-scaling-stroke" stroke-linejoin="round"/>'+bad+'</svg>';
}
function status(){
  var el=document.getElementById('status');
  if(!D.status.length){el.innerHTML='<div class="empty">Нет сайтов для проверки.</div>';return}
  el.innerHTML=D.status.map(function(s){
    var c=chip(s), pct=function(v){return v===null?'—':v+'%'};
    return '<div class="svc"><div class="h">'+fav(s.id)+'<span class="n">'+esc(s.name)+'</span></div>'+
      '<span class="chip '+c[0]+'"><i>'+c[1]+'</i>'+c[2]+'</span>'+
      (s.last&&s.ping>=0?'<span class="ping">'+s.ping+' мс</span>':'')+
      spark(s.pts)+
      '<div class="meta">Работал: '+pct(s.up24)+' за сутки, '+pct(s.up7)+' за неделю<br>'+
      (s.last?'Проверено '+ago(s.last):'Проверка через минуту')+(s.official?' · офиц. статус':'')+'</div></div>';
  }).join('');
}
document.getElementById('period').addEventListener('click',function(e){
  var b=e.target.closest('.pill'); if(!b) return;
  this.querySelectorAll('.pill').forEach(function(x){x.classList.toggle('on',x===b)});
  period=+b.dataset.p; render();
});
document.getElementById('metric').addEventListener('click',function(e){
  var b=e.target.closest('.pill'); if(!b) return;
  this.querySelectorAll('.pill').forEach(function(x){x.classList.toggle('on',x===b)});
  metric=b.dataset.m; render();
});
var rt; window.addEventListener('resize',function(){clearTimeout(rt);rt=setTimeout(render,120)});
render(); setInterval(status,60000);
</script>
</body></html>"##;

// ============================ Невидимая проверка сервисов ============================
// Страница без окна: по команде из программы проверяет, отвечают ли сайты,
// и читает официальный статус (там, где он есть). Ответ: checked:id,мс,статус;...

pub const WORKER_HTML: &str = r##"<!doctype html><html><head><meta charset="utf-8"></head><body><script>
function send(m){window.ipc.postMessage(m)}
function timed(make,ms){
  var c=new AbortController(), t=setTimeout(function(){c.abort()},ms);
  return make(c.signal).finally(function(){clearTimeout(t)});
}
function one(s){
  var t0=performance.now();
  var ping=timed(function(sig){return fetch(s.url,{method:'HEAD',mode:'no-cors',cache:'no-store',credentials:'omit',signal:sig})},12000)
    .then(function(){return Math.max(1,Math.round(performance.now()-t0))},function(){return -1});
  var st=s.status?timed(function(sig){return fetch(s.status,{cache:'no-store',credentials:'omit',signal:sig}).then(function(r){return r.json()})},12000)
    .then(function(j){return (j&&j.status&&j.status.indicator)||''},function(){return ''}):Promise.resolve('');
  return Promise.all([ping,st]).then(function(r){return s.id+','+r[0]+','+r[1]});
}
var busy=false;
function check(list){
  if(busy) return; busy=true;
  Promise.all(list.map(one)).then(function(a){busy=false;send('checked:'+a.join(';'))},function(){busy=false});
}
// ---- Каталог плагинов и скиллов ----
var RAW='https://raw.githubusercontent.com/';
var CL_MARKET=RAW+'anthropics/claude-plugins-official/main/.claude-plugin/marketplace.json';
var CL_SKILLS_API='https://api.github.com/repos/anthropics/skills/contents/skills';
var CL_SKILLS_NAMES=['algorithmic-art','brand-guidelines','canvas-design','claude-api','doc-coauthoring','docx','frontend-design','internal-comms','mcp-builder','pdf','pptx','skill-creator','slack-gif-creator','theme-factory','web-artifacts-builder','webapp-testing','xlsx'];
var OA_MARKET=RAW+'openai/plugins/main/.agents/plugins/marketplace.json';
function getText(url,ms){
  return timed(function(sig){return fetch(url,{cache:'no-store',credentials:'omit',signal:sig}).then(function(r){if(!r.ok) throw new Error(r.status+' '+url); return r.text()})},ms);
}
function getJson(url,ms){return getText(url,ms).then(function(t){return JSON.parse(t)})}
function pool(list,n,fn){
  var res=new Array(list.length), i=0;
  function next(){
    if(i>=list.length) return Promise.resolve();
    var k=i++;
    return fn(list[k]).then(function(v){res[k]=v},function(){res[k]=null}).then(next);
  }
  var w=[]; for(var j=0;j<n;j++) w.push(next());
  return Promise.all(w).then(function(){return res});
}
function front(t){
  var m=/^---\r?\n([\s\S]*?)\r?\n---/.exec(t||''); if(!m) return {};
  var o={}, key=null;
  m[1].split(/\r?\n/).forEach(function(l){
    var k=/^([A-Za-z_-]+):\s*(.*)$/.exec(l);
    if(k&&!/^\s/.test(l)){
      key=k[1]; var v=k[2];
      if(v==='>'||v==='|'||v==='>-'||v==='|-') v='';
      o[key]=v;
    } else if(key&&l.trim()){
      o[key]=(o[key]?o[key]+' ':'')+l.trim();
    }
  });
  Object.keys(o).forEach(function(k){
    var v=String(o[k]).trim();
    if(v.length>1&&((v[0]==='"'&&v[v.length-1]==='"')||(v[0]==="'"&&v[v.length-1]==="'"))) v=v.slice(1,-1);
    o[k]=v;
  });
  return o;
}
function cut(s,n){s=String(s||'').replace(/\s+/g,' ').trim(); return s.length>n?s.slice(0,n-1).replace(/\s+\S*$/,'')+'…':s}
function okUrl(u){return typeof u==='string'&&/^https:\/\/[^\s"<>]{3,400}$/.test(u)?u:''}
// Плагины Claude (официальный список Anthropic)
function srcClaudePlugins(){
  return getJson(CL_MARKET,30000).then(function(j){
    var mk=String(j.name||'claude-plugins-official');
    return (j.plugins||[]).filter(function(p){return p&&p.name}).map(function(p){
      return {g:'cp',id:'cp:'+p.name,a:'claude',t:'plugin',k:p.name,n:p.displayName||p.name,
        d:cut(p.description,700),c:String(p.category||''),
        u:okUrl(p.homepage)||'https://github.com/anthropics/claude-plugins-official',m:mk};
    });
  });
}
// Скиллы Claude (репозиторий anthropics/skills)
function srcClaudeSkills(){
  return getJson(CL_SKILLS_API,15000).then(function(a){
    var names=a.filter(function(x){return x&&x.type==='dir'}).map(function(x){return x.name});
    return names.length?names:CL_SKILLS_NAMES;
  },function(){return CL_SKILLS_NAMES}).then(function(names){
    return pool(names,6,function(n){
      return getText(RAW+'anthropics/skills/main/skills/'+n+'/SKILL.md',15000).then(function(t){
        var f=front(t);
        return {g:'cs',id:'cs:'+n,a:'claude',t:'skill',k:n,n:f.name||n,d:cut(f.description,700),c:'',
          u:'https://github.com/anthropics/skills/tree/main/skills/'+n};
      });
    }).then(function(r){
      r=r.filter(Boolean); if(!r.length) throw new Error('skills'); return r;
    });
  });
}
// Плагины OpenAI для ChatGPT и Codex
function srcOpenAI(){
  return getJson(OA_MARKET,30000).then(function(j){
    var list=(j.plugins||[]).filter(function(p){return p&&p.name&&!(p.policy&&p.policy.installation==='NOT_AVAILABLE')});
    return pool(list,6,function(p){
      var s=p.source||{}, base='';
      if(s.source==='local'&&s.path) base=RAW+'openai/plugins/main/'+String(s.path).replace(/^\.\//,'');
      else if(s.url&&s.path){
        var m=/^https:\/\/github\.com\/([^\/]+\/[^\/.]+)(\.git)?$/.exec(s.url);
        if(m) base=RAW+m[1]+'/HEAD/'+String(s.path).replace(/^\.\//,'');
      }
      var item={g:'op',id:'op:'+p.name,a:'gpt',t:'plugin',k:p.name,
        n:(p.interface&&p.interface.displayName)||p.name,d:'',c:String(p.category||''),
        u:'https://github.com/openai/plugins',x:(p.policy&&p.policy.products&&p.policy.products.length===1&&p.policy.products[0]==='CODEX')?1:0};
      if(!base) return Promise.resolve(item);
      return getJson(base+'/.codex-plugin/plugin.json',15000).then(function(m){
        var i=m.interface||{};
        item.d=cut(i.shortDescription||m.description||i.longDescription,700);
        if(i.displayName) item.n=i.displayName;
        item.u=okUrl(m.homepage)||okUrl(i.websiteURL)||item.u;
        return item;
      },function(){return item});
    }).then(function(r){
      r=r.filter(Boolean); if(!r.length) throw new Error('openai'); return r;
    });
  });
}
function upd(repo){
  timed(function(sig){return fetch('https://api.github.com/repos/'+repo+'/releases/latest',{cache:'no-store',credentials:'omit',signal:sig})},15000)
  .then(function(r){
    if(r.status===404) return 'none';
    if(!r.ok) throw new Error('GitHub ответил '+r.status);
    return r.json().then(function(j){
      var a=(j.assets||[]).filter(function(x){return x&&/\.exe$/i.test(String(x.name||''))&&x.browser_download_url});
      a.sort(function(x,y){return (/^ai-?hub/i.test(y.name)?1:0)-(/^ai-?hub/i.test(x.name)?1:0)});
      return 'ok:'+String(j.tag_name||'')+'\n'+String(j.html_url||'')+'\n'+(a.length?String(a[0].browser_download_url):'');
    });
  }).then(function(t){send('upd:'+t)},function(e){send('upd:err:'+String((e&&e.message)||e))});
}
var cbusy=false;
function catalog(oldText){
  if(cbusy) return; cbusy=true;
  var old=null; try{old=oldText?JSON.parse(oldText):null}catch(e){}
  var oldItems=(old&&old.items)||[], first={};
  oldItems.forEach(function(x){first[x.id]=x.f||0});
  var now=Date.now(), failed=[];
  var srcs=[['cp','плагины Claude',srcClaudePlugins],['cs','скиллы Claude',srcClaudeSkills],['op','плагины OpenAI',srcOpenAI]];
  Promise.all(srcs.map(function(s){
    return s[2]().then(function(r){return r},function(){failed.push(s[1]);return null});
  })).then(function(res){
    var items=[];
    res.forEach(function(r,i){
      if(r) items=items.concat(r);
      else items=items.concat(oldItems.filter(function(x){return x.g===srcs[i][0]}));
    });
    if(failed.length===srcs.length||!items.length){cbusy=false;send('catalog:err:'+(failed.length?'не удалось загрузить: '+failed.join(', '):'пусто'));return}
    items.forEach(function(x){
      if(x.id in first) x.f=first[x.id];
      else x.f=oldItems.length?now:0;
    });
    cbusy=false;
    send('catalog:ok:'+JSON.stringify({updated:now,failed:failed,items:items}));
  },function(e){cbusy=false;send('catalog:err:'+String(e))});
}
</script></body></html>"##;

// ============================ Расписание ============================

/// data — JSON: {"sites":[{"id","name"}],"tasks":[..],"answers":[..],"running":[ids],"seen":мс}
// ============================ Избранное ============================

pub fn library_html(data: &str, dark: bool, accent: &str) -> String {
    page(LIBRARY_TEMPLATE, dark, accent).replace("__DATA__", data)
}

const LIBRARY_TEMPLATE: &str = r##"<!doctype html>
<html data-theme="__THEME__" style="--accent:__ACCENT__"><head><meta charset="utf-8"><style>
__THEME_CSS__
body{margin:0;background:var(--bg);color:var(--text);font:14px "Segoe UI",sans-serif}
.wrap{max-width:900px;margin:0 auto;padding:26px 24px 60px}
h1{color:var(--strong);font-size:24px;font-weight:600;margin:0 0 4px}
.sub{color:var(--muted);font-size:12.5px;margin:0 0 14px;line-height:1.5}
.bar{display:flex;gap:10px;align-items:center;margin-bottom:6px;position:sticky;top:0;background:var(--bg);padding:8px 0;z-index:5}
input[type=text],select,textarea{background:var(--input);color:var(--strong);border:1px solid var(--line);border-radius:9px;padding:8px 10px;font:inherit;box-sizing:border-box;outline:none}
input:focus,select:focus,textarea:focus{border-color:var(--accent)}
#q{flex:1}
textarea{width:100%;min-height:70px;resize:vertical;line-height:1.45}
.count{color:var(--muted);font-size:12.5px;margin:0 0 8px}
.card{background:var(--card);border:1px solid var(--line);border-radius:14px;padding:14px 18px;margin-bottom:12px}
.h{display:flex;gap:8px;align-items:center;flex-wrap:wrap;color:var(--muted);font-size:12.5px}
.h b{color:var(--strong);font-size:14px}
.fav{width:16px;height:16px;border-radius:4px;background:#fff}
.chip{display:inline-block;font-size:11.5px;border-radius:999px;padding:1px 8px;border:1px solid var(--line);color:var(--muted)}
.chip.tag{color:var(--accent);border-color:var(--accent)}
.tx{white-space:pre-wrap;word-break:break-word;margin-top:8px;line-height:1.5;max-height:9.2em;overflow:hidden;position:relative}
.card.open .tx{max-height:none}
.note{margin-top:8px;padding:8px 10px;border-left:3px solid var(--accent);background:var(--hover);border-radius:6px;white-space:pre-wrap;font-size:13px}
.acts{display:flex;gap:6px;flex-wrap:wrap;margin-top:10px}
.btn{border:1px solid var(--line);background:var(--input);color:var(--text);border-radius:8px;padding:6px 12px;cursor:pointer;font:inherit;font-size:13px}
.btn:hover{background:var(--hover)}
.btn.pri{background:var(--accent);border-color:var(--accent);color:#fff}
.btn.del:hover{border-color:#dc3c3d;color:#dc3c3d}
.edit{margin-top:10px;display:none}
.card.editing .edit{display:block}
.edit label{display:block;color:var(--muted);font-size:12px;margin:8px 0 4px}
.edit input{width:100%}
.empty{color:var(--muted);text-align:center;padding:40px 10px;line-height:1.6}
mark{background:var(--accent);color:#fff;border-radius:3px;padding:0 2px}
</style></head><body><div class="wrap">
<h1>Избранное</h1>
<p class="sub">Сохранённые ответы и фрагменты. Чтобы добавить: выделите текст в чате ИИ и нажмите ★ на верхней полосе. Если ничего не выделено, сохранится последний ответ ИИ.</p>
<div class="bar"><input type="text" id="q" placeholder="Поиск по тексту, заметкам и тегам…" oninput="render()"><select id="who" onchange="render()"></select></div>
<div class="count" id="count"></div>
<div id="list"></div>
</div>
<script>
var D=__DATA__;
var MON=['янв','фев','мар','апр','мая','июн','июл','авг','сен','окт','ноя','дек'];
function send(m){window.ipc.postMessage(m)}
function setTheme(t){document.documentElement.setAttribute('data-theme',t)}
function esc(s){return String(s).replace(/[&<>"']/g,function(c){return '&#'+c.charCodeAt(0)+';'})}
function z(n){return (n<10?'0':'')+n}
function fmt(ms){var d=new Date(ms); return d.getDate()+' '+MON[d.getMonth()]+' '+d.getFullYear()+', '+z(d.getHours())+':'+z(d.getMinutes())}
function site(id){for(var i=0;i<D.sites.length;i++) if(D.sites[i].id===id) return D.sites[i]; return null}
function sname(id){var s=site(id); return s?s.name:'(сайт убран)'}
function favicon(id){var s=site(id); return s&&s.fav?'<img class="fav" src="'+esc(s.fav)+'" onerror="this.style.visibility=\'hidden\'">':''}
function words(){return document.getElementById('q').value.toLowerCase().split(/\s+/).filter(Boolean)}
function hit(f,ws){
  var all=(f.text+' '+f.note+' '+f.tags+' '+sname(f.site)).toLowerCase();
  for(var i=0;i<ws.length;i++) if(all.indexOf(ws[i])<0) return false; return true;
}
function mark(t,ws){
  var h=esc(t); ws.forEach(function(w){
    var e=esc(w).replace(/[.*+?^${}()|[\]\\]/g,'\\$&'); if(!e) return;
    h=h.replace(new RegExp('('+e+')(?![^<]*>)','gi'),'<mark>$1</mark>');
  }); return h;
}
function sel(){
  var el=document.getElementById('who'), cur=el.value, seen={}, opts='<option value="">Все ИИ</option>';
  D.favs.forEach(function(f){if(!seen[f.site]){seen[f.site]=1;opts+='<option value="'+esc(f.site)+'">'+esc(sname(f.site))+'</option>'}});
  el.innerHTML=opts; el.value=seen[cur]?cur:'';
}
function render(){
  var ws=words(), who=document.getElementById('who').value;
  var list=D.favs.filter(function(f){return (!who||f.site===who)&&hit(f,ws)});
  document.getElementById('count').textContent=D.favs.length?('Показано: '+list.length+' из '+D.favs.length):'';
  var el=document.getElementById('list');
  if(!D.favs.length){el.innerHTML='<div class="empty">Здесь пока пусто.<br>Выделите текст в чате ИИ и нажмите ★ на верхней полосе.</div>';return}
  if(!list.length){el.innerHTML='<div class="empty">Ничего не найдено.</div>';return}
  el.innerHTML=list.map(function(f){
    var i=D.favs.indexOf(f), long=f.text.length>600||f.text.split('\n').length>8;
    var tags=f.tags?f.tags.split(',').map(function(t){return '<span class="chip tag">'+mark(t.trim(),ws)+'</span>'}).join(' '):'';
    return '<div class="card" id="f'+f.id+'"><div class="h">'+favicon(f.site)+'<b>'+esc(sname(f.site))+'</b><span>'+fmt(f.id)+'</span>'+
      '<span class="chip">'+(f.part?'фрагмент':'ответ целиком')+'</span>'+tags+'</div>'+
      '<div class="tx">'+mark(f.text,ws)+'</div>'+
      (f.note?'<div class="note">'+mark(f.note,ws)+'</div>':'')+
      '<div class="acts">'+(long?'<button class="btn" onclick="more(this)">Показать полностью</button>':'')+
      '<button class="btn" onclick="cp('+i+',this)">Копировать</button>'+
      '<button class="btn" onclick="send(\'fav:open\\n'+f.id+'\')">Открыть чат</button>'+
      '<button class="btn" onclick="ed('+f.id+')">Заметка и теги</button>'+
      '<button class="btn del" onclick="send(\'fav:del\\n'+f.id+'\')">Убрать</button></div>'+
      '<div class="edit"><label>Теги (через запятую)</label><input type="text" class="tg" value="'+esc(f.tags)+'" maxlength="300">'+
      '<label>Заметка</label><textarea class="nt" maxlength="2000">'+esc(f.note)+'</textarea>'+
      '<div class="acts"><button class="btn pri" onclick="saveEd('+f.id+')">Сохранить</button><button class="btn" onclick="ed('+f.id+')">Отмена</button></div></div></div>';
  }).join('');
}
function more(b){var c=b.closest('.card');c.classList.toggle('open');b.textContent=c.classList.contains('open')?'Свернуть':'Показать полностью'}
function ed(id){document.getElementById('f'+id).classList.toggle('editing')}
function saveEd(id){
  var c=document.getElementById('f'+id);
  send('fav:edit\n'+id+'\n'+c.querySelector('.tg').value.replace(/\n/g,' ')+'\n'+c.querySelector('.nt').value);
}
function cp(i,b){
  var t=D.favs[i].text;
  function ok(){var o=b.textContent;b.textContent='Скопировано';setTimeout(function(){b.textContent=o},1400)}
  function fb(){var x=document.createElement('textarea');x.value=t;x.style.position='fixed';x.style.opacity='0';document.body.appendChild(x);x.select();
    try{document.execCommand('copy');ok()}catch(e){}document.body.removeChild(x)}
  if(navigator.clipboard&&navigator.clipboard.writeText){navigator.clipboard.writeText(t).then(ok,fb)}else fb();
}
function update(d){D=d;sel();render()}
sel();render();
</script></body></html>"##;

pub fn schedule_html(data: &str, dark: bool, accent: &str) -> String {
    page(SCHEDULE_TEMPLATE, dark, accent).replace("__DATA__", data)
}

/// Сайты, которые можно выбрать в расписании (без скрытых).
pub fn schedule_sites_json(sites: &[Site], hidden: &[String]) -> String {
    let items: Vec<String> = sites
        .iter()
        .filter(|s| !hidden.contains(&s.id) && !hidden.contains(&s.base))
        .map(|s| {
            format!(
                "{{\"id\":{},\"name\":{},\"fav\":{}}}",
                crate::js_str(&s.id),
                crate::js_str(&s.name),
                crate::js_str(&favicon(&s.url).replace("&amp;", "&")),
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

const SCHEDULE_TEMPLATE: &str = r##"<!doctype html>
<html data-theme="__THEME__" style="--accent:__ACCENT__"><head><meta charset="utf-8"><style>
__THEME_CSS__
body{margin:0;background:var(--bg);color:var(--text);font:14px "Segoe UI",sans-serif}
.wrap{max-width:900px;margin:0 auto;padding:26px 24px 60px}
h1{color:var(--strong);font-size:24px;font-weight:600;margin:0 0 4px}
h2{font-size:16px;color:var(--strong);margin:0 0 4px;font-weight:600}
.sub{color:var(--muted);font-size:12.5px;margin:0 0 12px;line-height:1.5}
.card{background:var(--card);border:1px solid var(--line);border-radius:14px;padding:16px 18px;margin-bottom:14px}
label.f{display:block;color:var(--muted);font-size:12px;margin:10px 0 4px}
select,input[type=text],input[type=time],textarea{background:var(--input);color:var(--strong);border:1px solid var(--line);border-radius:9px;padding:8px 10px;font:inherit;box-sizing:border-box;outline:none}
select:focus,input:focus,textarea:focus{border-color:var(--accent)}
textarea{width:100%;min-height:90px;resize:vertical;line-height:1.45}
.row{display:flex;gap:12px;flex-wrap:wrap}
.row>div{flex:1;min-width:200px}
.row select,.row input{width:100%}
.days{display:flex;gap:5px;flex-wrap:wrap;align-items:center}
.day{border:1px solid var(--line);background:var(--input);color:var(--text);border-radius:8px;padding:5px 0;width:38px;cursor:pointer;font:inherit;font-size:13px}
.day.on{background:var(--accent);border-color:var(--accent);color:#fff}
.hint{color:var(--muted);font-size:12px;margin-left:6px}
.btn{border:1px solid var(--line);background:var(--input);color:var(--text);border-radius:8px;padding:6px 12px;cursor:pointer;font:inherit;font-size:13px}
.btn:hover{background:var(--hover)}
.btn.pri{background:var(--accent);border-color:var(--accent);color:#fff}
.btn.pri:hover{filter:brightness(1.1)}
.btn.del:hover{border-color:#dc3c3d;color:#dc3c3d}
.err{color:#dc3c3d;font-size:12.5px;margin-left:10px}
.task{display:flex;gap:12px;align-items:flex-start;padding:12px 0;border-top:1px solid var(--line)}
.task:first-child{border-top:0}
.task .body{flex:1;min-width:0}
.task .t{color:var(--strong);font-weight:600}
.task .m{color:var(--muted);font-size:12.5px;margin-top:2px}
.task .q{color:var(--text);font-size:13px;margin-top:6px;white-space:pre-wrap;overflow:hidden;display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical}
.task .acts{display:flex;gap:6px;flex-wrap:wrap;justify-content:flex-end}
.task.off .t,.task.off .q{opacity:.55}
.sw{position:relative;width:38px;height:22px;flex:none;margin-top:2px}
.sw input{opacity:0;position:absolute;inset:0;cursor:pointer;margin:0}
.sw span{position:absolute;inset:0;border-radius:11px;background:var(--hover);transition:.15s;pointer-events:none}
.sw span:after{content:"";position:absolute;left:3px;top:3px;width:16px;height:16px;border-radius:50%;background:#fff;transition:.15s}
.sw input:checked+span{background:var(--accent)}
.sw input:checked+span:after{left:19px}
.fav{width:16px;height:16px;border-radius:4px;background:#fff;vertical-align:-3px;margin-right:6px}
.chip{display:inline-block;font-size:11.5px;border-radius:999px;padding:1px 8px;margin-left:8px;border:1px solid var(--line);color:var(--muted);font-weight:400}
.chip.run{color:var(--accent);border-color:var(--accent)}
.chip.new{background:var(--accent);border-color:var(--accent);color:#fff}
.chip.bad{color:#dc3c3d;border-color:#dc3c3d}
.ans{border-top:1px solid var(--line);padding:12px 0 12px 12px;border-left:3px solid transparent}
.ans:first-of-type{border-top:0}
.ans.new{border-left-color:var(--accent)}
.ans .h{display:flex;gap:8px;align-items:baseline;flex-wrap:wrap}
.ans .h b{color:var(--strong)}
.ans .h .d{color:var(--muted);font-size:12.5px}
.ans .qq{color:var(--muted);font-size:12.5px;margin:4px 0;white-space:pre-wrap}
.ans .aa{white-space:pre-wrap;line-height:1.5;max-height:150px;overflow:hidden;position:relative;margin-top:6px;word-break:break-word}
.ans.open .aa{max-height:none}
.ans:not(.open) .aa.long:after{content:"";position:absolute;left:0;right:0;bottom:0;height:40px;background:linear-gradient(transparent,var(--card))}
.ans .st{color:var(--muted);margin-top:6px;font-size:13px}
.ans .acts{display:flex;gap:6px;margin-top:8px;flex-wrap:wrap}
.empty{color:var(--muted);padding:18px 4px;line-height:1.5}
.tip{color:var(--muted);font-size:12.5px;line-height:1.5}
.chatrow{display:flex;align-items:center;gap:8px;flex-wrap:wrap}
.chatinfo{flex:1;min-width:160px;padding:8px 10px;border-radius:8px;border:1px solid var(--line);background:var(--input);color:var(--muted)}
.chatinfo.set{color:var(--strong);border-color:var(--accent)}
#chathint{margin-top:6px}
.chip.chat{background:var(--hover);color:var(--text)}
</style></head><body><div class="wrap">
<h1>Расписание</h1>
<p class="sub">ИИ получит ваше сообщение в нужное время, а ответ сохранится ниже. Это как будто вы сами написали в чат.</p>

<div class="card">
  <h2>Новое задание</h2>
  <div class="row">
    <div><label class="f">Кому отправить</label><select id="site" onchange="clearChat()"></select></div>
    <div><label class="f">Во сколько</label><input type="time" id="time" value="09:00"></div>
  </div>
  <label class="f">В какой чат</label>
  <div class="chatrow">
    <span id="chatinfo" class="chatinfo">Каждый раз новый чат</span>
    <button type="button" class="btn" onclick="send('sched:geturl\n'+document.getElementById('site').value)">Взять открытый чат</button>
    <button type="button" class="btn" id="chatclr" style="display:none" onclick="clearChat()">Новый чат</button>
  </div>
  <div class="hint" id="chathint">Чтобы писать в уже начатый разговор: откройте нужный чат у этого ИИ, вернитесь сюда и нажмите «Взять открытый чат».</div>
  <label class="f">Когда повторять <span class="hint" id="dayhint">Ничего не выбрано — отправить один раз</span></label>
  <div class="days" id="days"></div>
  <label class="f">Название (необязательно)</label>
  <input type="text" id="title" maxlength="60" style="width:100%" placeholder="Например: Новости ИИ за сутки">
  <label class="f">Текст сообщения</label>
  <textarea id="text" placeholder="Например: Расскажи главные новости про нейросети за последние сутки. Коротко, по пунктам."></textarea>
  <div style="margin-top:12px"><button class="btn pri" onclick="addTask()">Добавить задание</button><span class="err" id="err"></span></div>
</div>

<div class="card">
  <h2>Задания</h2>
  <div id="tasks"></div>
  <p class="tip">Чтобы задание сработало: компьютер включён и не спит, программа запущена (можно в трее), в этом ИИ вы уже вошли в аккаунт.
  Если компьютер был выключен больше 2 часов после назначенного времени, программа пропустит запуск и напишет об этом в ответах.
  Не чаще одного запуска в 2 минуты. Не делайте слишком много заданий: сайты могут ограничить аккаунт за спам.</p>
</div>

<div class="card">
  <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:12px">
    <div><h2>Полученные ответы</h2><p class="sub" style="margin-bottom:6px">Новые сверху. Сам диалог остаётся и на сайте ИИ, в истории чатов.</p></div>
    <button class="btn del" id="clr" onclick="send('ans:clear')">Очистить всё</button>
  </div>
  <div id="answers"></div>
</div>
</div>
<script>
var D=__DATA__, days=0, chat='';
var WD=['Пн','Вт','Ср','Чт','Пт','Сб','Вс'], WDL=['понедельник','вторник','среду','четверг','пятницу','субботу','воскресенье'];
var MON=['янв','фев','мар','апр','мая','июн','июл','авг','сен','окт','ноя','дек'];
var ST={ok:['Ответ получен',''],empty:['Сообщение отправлено, но прочитать ответ не удалось — он в чате на сайте.',''],
  nofield:['Не удалось отправить: не нашёл поле ввода. Вы вошли в этот аккаунт? Откройте сайт и проверьте.','bad'],
  nosend:['Текст вставлен, но нажать «Отправить» не получилось. Проверьте чат на сайте.','bad'],
  timeout:['Ответ не дождался за 10 минут — смотрите чат на сайте.','bad'],
  missed:['Пропущено: компьютер или программа были выключены в это время.','bad']};
function send(m){window.ipc.postMessage(m)}
function setTheme(t){document.documentElement.setAttribute('data-theme',t)}
function esc(s){return String(s).replace(/[&<>"']/g,function(c){return '&#'+c.charCodeAt(0)+';'})}
function z(n){return (n<10?'0':'')+n}
function fd(d){return d.getFullYear()+'-'+z(d.getMonth()+1)+'-'+z(d.getDate())}
function site(id){for(var i=0;i<D.sites.length;i++) if(D.sites[i].id===id) return D.sites[i]; return null}
function sname(id){var s=site(id); return s?s.name:'(сайт убран)'}
function fav(id){var s=site(id); return s&&s.fav?'<img class="fav" src="'+esc(s.fav)+'" onerror="this.style.visibility=\'hidden\'">':''}
function fmt(ms){var d=new Date(ms); return d.getDate()+' '+MON[d.getMonth()]+', '+z(d.getHours())+':'+z(d.getMinutes())}
function daysText(m){
  if(!m) return 'один раз';
  if(m===127) return 'каждый день';
  if(m===31) return 'по будням';
  if(m===96) return 'по выходным';
  var o=[]; for(var i=0;i<7;i++) if(m>>i&1) o.push(WD[i]); return o.join(', ');
}
function nextRun(t){
  if(!t.on) return 'выключено';
  var hm=t.time.split(':'), now=new Date();
  for(var i=0;i<8;i++){
    var d=new Date(now.getFullYear(),now.getMonth(),now.getDate()+i,+hm[0],+hm[1]);
    var wd=(d.getDay()+6)%7;
    if(t.days&&!(t.days>>wd&1)) continue;
    if(fd(d)===t.last) continue;
    if(d.getTime()<now.getTime()-120*60000) continue;
    var w=i===0?'сегодня':i===1?'завтра':'в '+WDL[wd]+', '+d.getDate()+' '+MON[d.getMonth()];
    return 'следующий раз: '+w+' в '+t.time;
  }
  return 'ждёт';
}
function renderDays(){
  document.getElementById('days').innerHTML=WD.map(function(n,i){
    return '<button type="button" class="day'+(days>>i&1?' on':'')+'" onclick="togDay('+i+')">'+n+'</button>'}).join('')+
    '<button type="button" class="btn" style="margin-left:6px" onclick="setDays(127)">Каждый день</button>'+
    '<button type="button" class="btn" onclick="setDays(31)">Будни</button>';
  document.getElementById('dayhint').textContent=days?'':'Ничего не выбрано — отправить один раз';
}
function togDay(i){days^=1<<i;renderDays()}
function setDays(m){days=days===m?0:m;renderDays()}
function renderSites(){
  var sel=document.getElementById('site'), cur=sel.value;
  sel.innerHTML=D.sites.map(function(s){return '<option value="'+esc(s.id)+'">'+esc(s.name)+'</option>'}).join('');
  if(cur) sel.value=cur;
}
function clearChat(){
  chat=''; var i=document.getElementById('chatinfo'); i.textContent='Каждый раз новый чат'; i.className='chatinfo';
  document.getElementById('chatclr').style.display='none';
}
function setChat(code,url){
  var h=document.getElementById('chathint');
  if(code==='ok'){
    chat=url; var i=document.getElementById('chatinfo'); i.textContent='Выбранный чат: '+(url.length>60?url.slice(0,57)+'…':url); i.className='chatinfo set';
    document.getElementById('chatclr').style.display=''; h.textContent='Готово: сообщение будет уходить в этот чат.';
  } else if(code==='noview'){
    h.textContent='Этот ИИ ещё не открывался в программе. Откройте его, выберите нужный чат и вернитесь сюда.';
  } else {
    h.textContent='Сейчас у этого ИИ открыта стартовая страница, а не чат. Откройте в программе нужный разговор и нажмите кнопку снова.';
  }
}
function addTask(){
  var e=document.getElementById('err'); e.textContent='';
  var text=document.getElementById('text').value.trim(), time=document.getElementById('time').value, st=document.getElementById('site').value;
  if(!st){e.textContent='Выберите ИИ';return}
  if(!/^\d\d:\d\d$/.test(time)){e.textContent='Укажите время';return}
  if(!text){e.textContent='Напишите текст сообщения';return}
  send('sched:add\n'+st+'\n'+time+'\n'+days+'\n'+document.getElementById('title').value.trim().replace(/\n/g,' ')+'\n'+chat+'\n'+text);
  document.getElementById('text').value='';document.getElementById('title').value='';clearChat();document.getElementById('chathint').textContent='Чтобы писать в уже начатый разговор: откройте нужный чат у этого ИИ, вернитесь сюда и нажмите «Взять открытый чат».';
}
function tasks(){
  var el=document.getElementById('tasks');
  if(!D.tasks.length){el.innerHTML='<div class="empty">Заданий пока нет. Добавьте первое выше.</div>';return}
  el.innerHTML=D.tasks.map(function(t){
    var run=D.running.indexOf(t.id)>=0;
    return '<div class="task'+(t.on?'':' off')+'">'+
      '<label class="sw" title="Включить или выключить"><input type="checkbox"'+(t.on?' checked':'')+' onchange="send(\'sched:toggle:'+t.id+'\')"><span></span></label>'+
      '<div class="body"><div class="t">'+fav(t.site)+esc(t.title||'Без названия')+(run?'<span class="chip run">выполняется…</span>':'')+'</div>'+
      '<div class="m">'+esc(sname(t.site))+(t.chat?' (выбранный чат)':'')+' · '+t.time+' · '+daysText(t.days)+' · '+nextRun(t)+'</div>'+
      '<div class="q">'+esc(t.text)+'</div></div>'+
      '<div class="acts"><button class="btn"'+(run?' disabled':'')+' onclick="send(\'sched:run:'+t.id+'\')">Запустить сейчас</button>'+
      '<button class="btn del" onclick="send(\'sched:del:'+t.id+'\')">Удалить</button></div></div>';
  }).join('');
}
function answers(){
  var el=document.getElementById('answers');
  document.getElementById('clr').style.display=D.answers.length?'':'none';
  if(!D.answers.length){el.innerHTML='<div class="empty">Ответов пока нет. Они появятся здесь после первого запуска задания.</div>';return}
  el.innerHTML=D.answers.map(function(a,i){
    var st=ST[a.status]||[a.status,''], isNew=a.id>D.seen, long=a.a.length>420||a.a.split('\n').length>7;
    return '<div class="ans'+(isNew?' new':'')+'" id="a'+a.id+'"><div class="h"><b>'+fav(a.site)+esc(a.title||'Без названия')+'</b>'+
      (isNew?'<span class="chip new">новое</span>':'')+'<span class="d">'+esc(sname(a.site))+' · '+fmt(a.id)+'</span></div>'+
      '<div class="qq">Вы: '+esc(a.q.length>200?a.q.slice(0,200)+'…':a.q)+'</div>'+
      (a.a?'<div class="aa'+(long?' long':'')+'">'+esc(a.a)+'</div>':'')+
      (st[0]&&a.status!=='ok'?'<div class="st">'+esc(st[0])+'</div>':'')+
      '<div class="acts">'+(long?'<button class="btn" onclick="this.closest(\'.ans\').classList.toggle(\'open\');this.textContent=this.closest(\'.ans\').classList.contains(\'open\')?\'Свернуть\':\'Показать полностью\'">Показать полностью</button>':'')+
      (a.a?'<button class="btn" onclick="copyA('+i+',this)">Копировать</button>':'')+
      '<button class="btn" onclick="send(\'open:'+esc(a.site)+'\')">Открыть чат</button>'+
      '<button class="btn del" onclick="send(\'ans:del:'+a.id+'\')">Удалить</button></div></div>';
  }).join('');
}
function copyA(i,b){
  var t=D.answers[i].a;
  function ok(){var o=b.textContent;b.textContent='Скопировано';setTimeout(function(){b.textContent=o},1400)}
  function fb(){var x=document.createElement('textarea');x.value=t;x.style.position='fixed';x.style.opacity='0';document.body.appendChild(x);x.select();
    try{document.execCommand('copy');ok()}catch(e){}document.body.removeChild(x)}
  if(navigator.clipboard&&navigator.clipboard.writeText){navigator.clipboard.writeText(t).then(ok,fb)}else fb();
}
function update(d){D=d;renderSites();tasks();answers()}
renderDays();renderSites();tasks();answers();
setInterval(tasks,60000);
</script></body></html>"##;

// ============================ Каталог ============================

/// data — JSON: {"cache":"<текст сохранённого каталога или пусто>","busy":bool,"err":"текст"}
pub fn catalog_html(data: &str, dark: bool, accent: &str) -> String {
    page(CATALOG_TEMPLATE, dark, accent).replace("__DATA__", data)
}

const CATALOG_TEMPLATE: &str = r##"<!doctype html>
<html data-theme="__THEME__" style="--accent:__ACCENT__"><head><meta charset="utf-8"><style>
__THEME_CSS__
body{margin:0;background:var(--bg);color:var(--text);font:14px "Segoe UI",sans-serif}
.wrap{max-width:980px;margin:0 auto;padding:26px 24px 60px}
h1{color:var(--strong);font-size:24px;font-weight:600;margin:0 0 4px}
.sub{color:var(--muted);font-size:12.5px;margin:0 0 12px;line-height:1.5}
.bar{display:flex;gap:10px;align-items:center;margin-bottom:6px;position:sticky;top:0;background:var(--bg);padding:8px 0;z-index:5}
input[type=text],select{background:var(--input);color:var(--strong);border:1px solid var(--line);border-radius:9px;padding:8px 10px;font:inherit;box-sizing:border-box;outline:none}
input:focus,select:focus{border-color:var(--accent)}
#q{flex:1}
.pills{display:flex;gap:6px;flex-wrap:wrap;align-items:center;margin:2px 0 8px}
.pills .lb{color:var(--muted);font-size:12.5px;margin-right:2px}
.pill{border:1px solid var(--line);background:var(--input);color:var(--text);border-radius:999px;padding:4px 12px;cursor:pointer;font:inherit;font-size:12.5px}
.pill:hover{background:var(--hover)}
.pill.on{background:var(--accent);border-color:var(--accent);color:#fff}
.chk{color:var(--muted);font-size:12.5px;display:flex;gap:5px;align-items:center;cursor:pointer;margin-left:6px}
.state{color:var(--muted);font-size:12.5px;margin:2px 0 10px;line-height:1.5}
.state .err{color:#dc3c3d}
.card{background:var(--card);border:1px solid var(--line);border-radius:14px;padding:14px 18px;margin-bottom:12px}
.h{display:flex;gap:8px;align-items:center;flex-wrap:wrap}
.h b{color:var(--strong);font-size:15px;margin-right:2px;word-break:break-word}
.chip{display:inline-block;font-size:11.5px;border-radius:999px;padding:1px 8px;border:1px solid var(--line);color:var(--muted)}
.chip.ai{color:#fff;border-color:transparent}
.chip.claude{background:#c8693f}
.chip.gpt{background:#10a37f}
.chip.new{color:#fff;background:var(--accent);border-color:transparent}
.chip.warn{color:#d49a22;border-color:#d49a22}
.ds{margin-top:8px;line-height:1.5;word-break:break-word}
.orig{color:var(--muted);font-size:12.5px;margin-top:6px;line-height:1.45;word-break:break-word;max-height:4.4em;overflow:hidden}
.card.open .orig{max-height:none}
.acts{display:flex;gap:6px;flex-wrap:wrap;margin-top:10px}
.btn{border:1px solid var(--line);background:var(--input);color:var(--text);border-radius:8px;padding:6px 12px;cursor:pointer;font:inherit;font-size:13px}
.btn:hover{background:var(--hover)}
.btn.pri{background:var(--accent);border-color:var(--accent);color:#fff}
.btn:disabled{opacity:.55;cursor:default}
.inst{display:none;margin-top:10px;padding:10px 12px;border-left:3px solid var(--accent);background:var(--hover);border-radius:6px;font-size:13px;line-height:1.5}
.card.ins .inst{display:block}
.cmd{display:block;margin:6px 0;padding:7px 9px;background:var(--input);border:1px solid var(--line);border-radius:7px;font:12.5px Consolas,monospace;color:var(--strong);white-space:pre-wrap;word-break:break-all;user-select:all}
.empty{color:var(--muted);text-align:center;padding:40px 10px;line-height:1.6}
.foot{color:var(--muted);font-size:12.5px;line-height:1.55;margin-top:18px;padding:12px 14px;border:1px dashed var(--line);border-radius:12px}
mark{background:var(--accent);color:#fff;border-radius:3px;padding:0 2px}
</style></head><body><div class="wrap">
<h1>Каталог плагинов и скиллов</h1>
<p class="sub">Списки берутся из интернета: официальные плагины и скиллы Claude (Anthropic) и плагины OpenAI для ChatGPT и Codex. Описания в основном на английском — у известных есть готовый русский текст, остальные переводятся автоматически (машинный перевод, может быть неточным).</p>
<div class="bar"><input type="text" id="q" placeholder="Поиск: название, описание, тема…" oninput="shown=PAGE;render()"><button class="btn pri" id="ref" onclick="refresh()">Обновить</button></div>
<div class="pills" id="pAi"></div>
<div class="pills" id="pType"></div>
<div class="pills"><span class="lb">Тема:</span><select id="cat" onchange="shown=PAGE;render()"></select>
<label class="chk"><input type="checkbox" id="onlyNew" onchange="shown=PAGE;render()">только новые</label>
<label class="chk"><input type="checkbox" id="autoTr" onchange="setAuto(this.checked)">переводить автоматически</label></div>
<div class="state" id="state"></div>
<div id="list"></div>
<div class="foot"><b>Про ChatGPT:</b> приложения и коннекторы ChatGPT (подключения к сервисам вроде почты или календаря) выбираются прямо внутри ChatGPT — у OpenAI нет публичного списка, который можно скачать. Поэтому здесь показаны плагины OpenAI из их официального репозитория на GitHub. Точный путь установки зависит от версии приложения.</div>
</div>
<script>
var D=__DATA__, C=null, PAGE=40, shown=PAGE, fAi='', fType='', TR=D.tr||{}, AUTO=D.autotr!==false, tried={}, inflight={}, waiting=false, vis=[];
var RU={
 'docx':'Создание и правка документов Word (.docx).',
 'pdf':'Работа с PDF: чтение текста и таблиц, объединение, разделение, заполнение форм, распознавание сканов.',
 'pptx':'Презентации PowerPoint: создание и правка.',
 'xlsx':'Таблицы Excel: создание, правка, формулы, очистка данных.',
 'frontend-design':'Помогает делать красивые, не шаблонные интерфейсы и сайты.',
 'skill-creator':'Помогает создавать и улучшать свои собственные скиллы.',
 'mcp-builder':'Помогает создавать MCP-серверы (подключения ИИ к сервисам).',
 'webapp-testing':'Проверка и тестирование веб-приложений через браузер.',
 'theme-factory':'Готовые темы оформления для документов, презентаций и страниц.',
 'algorithmic-art':'Генеративное (алгоритмическое) искусство с помощью кода.',
 'canvas-design':'Создание постеров и других визуальных работ.',
 'brand-guidelines':'Применение фирменного стиля (цвета, шрифты) к материалам.',
 'doc-coauthoring':'Помощь в совместном написании документов.',
 'internal-comms':'Тексты для внутренних коммуникаций компании: новости, отчёты, объявления.',
 'slack-gif-creator':'Создание анимированных GIF для Slack.',
 'web-artifacts-builder':'Сборка сложных веб-страниц и мини-приложений.',
 'claude-api':'Помощь в создании приложений на Claude API.',
 'agent-sdk-dev':'Набор для разработки программ на Claude Agent SDK.',
 'notion':'Notion: планы из заданий, заметки по исследованиям, подготовка к встречам.',
 'figma':'Figma: перенос дизайна в код и обратно, правила дизайн-системы.',
 'linear':'Linear: задачи и проекты.',
 'build-ios-apps':'Создание приложений для iPhone (SwiftUI).',
 'build-macos-apps':'Создание приложений для macOS.',
 'build-web-apps':'Сайты и веб-приложения: публикация, интерфейс, платежи, базы данных.',
 'expo':'Мобильные приложения на React Native / Expo.',
 'netlify':'Публикация сайтов на Netlify.',
 'remotion':'Создание видео с помощью кода (Remotion).',
 'google-slides':'Google Презентации.'
};
var CAT={'development':'Разработка','developer tools':'Разработка','security':'Безопасность','design':'Дизайн','productivity':'Продуктивность','monitoring':'Мониторинг','database':'Базы данных','deployment':'Публикация','testing':'Тестирование','learning':'Обучение','automation':'Автоматизация','communication':'Общение','location':'Карты и места','math':'Математика','research':'Исследования','finance':'Финансы','marketing':'Маркетинг','media':'Медиа','business':'Бизнес'};
function send(m){window.ipc.postMessage(m)}
function setTheme(t){document.documentElement.setAttribute('data-theme',t)}
function esc(s){return String(s).replace(/[&<>"']/g,function(c){return '&#'+c.charCodeAt(0)+';'})}
function catName(c){return c?(CAT[c.toLowerCase()]||c):''}
function parse(){C=null;try{if(D.cache) C=JSON.parse(D.cache)}catch(e){C=null}}
function ago(ms){
  var m=Math.floor((Date.now()-ms)/60000);
  if(m<2) return 'только что'; if(m<60) return m+' мин. назад';
  var h=Math.floor(m/60); if(h<24) return h+' ч. назад';
  var d=Math.floor(h/24); return d+' дн. назад';
}
function isNew(x){return x.f>0&&Date.now()-x.f<7*86400000}
function pillsHtml(list,cur,fn){
  return list.map(function(p){return '<button class="pill'+(p[0]===cur?' on':'')+'" onclick="'+fn+'(\''+p[0]+'\')">'+p[1]+'</button>'}).join('');
}
function drawPills(){
  document.getElementById('pAi').innerHTML='<span class="lb">Для какого ИИ:</span>'+pillsHtml([['','Все'],['claude','Claude'],['gpt','ChatGPT']],fAi,'setAi');
  document.getElementById('pType').innerHTML='<span class="lb">Что это:</span>'+pillsHtml([['','Всё'],['skill','Скиллы'],['plugin','Плагины']],fType,'setType');
}
function setAi(v){fAi=v;shown=PAGE;drawPills();render()}
function setType(v){fType=v;shown=PAGE;drawPills();render()}
function fillCats(){
  var el=document.getElementById('cat'), cur=el.value, seen={}, arr=[];
  if(C) C.items.forEach(function(x){var n=catName(x.c); if(n&&!seen[n]){seen[n]=1;arr.push(n)}});
  arr.sort();
  el.innerHTML='<option value="">Все темы</option>'+arr.map(function(n){return '<option>'+esc(n)+'</option>'}).join('');
  el.value=seen[cur]?cur:'';
}
function words(){return document.getElementById('q').value.toLowerCase().split(/\s+/).filter(Boolean)}
function trOf(x){var t=TR[x.id];return t&&t.o===x.d?t.t:''}
function ruOf(x){return RU[x.k]||trOf(x)}
function text(x){return (x.n+' '+x.k+' '+ruOf(x)+' '+x.d+' '+catName(x.c)+' '+x.c).toLowerCase()}
function hit(x,ws){var t=text(x);for(var i=0;i<ws.length;i++) if(t.indexOf(ws[i])<0) return false;return true}
function mark(t,ws){
  var h=esc(t); ws.forEach(function(w){
    var e=esc(w).replace(/[.*+?^${}()|[\]\\]/g,'\\$&'); if(!e) return;
    h=h.replace(new RegExp('('+e+')(?![^<]*>)','gi'),'<mark>$1</mark>');
  }); return h;
}
function inst(x){
  var o='';
  if(x.a==='claude'&&x.t==='plugin'){
    o='Это плагин для Claude Code (Claude в терминале). Команда установки:<span class="cmd">/plugin install '+esc(x.k)+'@'+esc(x.m||'claude-plugins-official')+'</span>'+
      '<button class="btn" onclick="cpy(this)">Копировать команду</button>';
  } else if(x.a==='claude'){
    var set=/^(docx|pdf|pptx|xlsx)$/.test(x.k)?'document-skills':'example-skills';
    o='Примеры скиллов Anthropic уже доступны на платных тарифах Claude. Для Claude Code сначала добавьте каталог, потом поставьте набор (если такого скилла в наборе нет, смотрите страницу на GitHub):'+
      '<span class="cmd">/plugin marketplace add anthropics/skills</span><span class="cmd">/plugin install '+set+'@anthropic-agent-skills</span>'+
      '<button class="btn" onclick="cpy(this)">Копировать команды</button> '+
      '<button class="btn" onclick="send(\'ext:https://support.claude.com/en/articles/12512180-using-skills-in-claude\')">Справка Claude о скиллах</button>';
  } else {
    o='Плагины OpenAI работают в Codex'+(x.x?' (этот — <b>только в Codex</b>)':' и в ChatGPT')+'. Ставятся из каталога плагинов в самом приложении: найдите «'+esc(x.n)+'» в списке. Путь в меню зависит от версии приложения.'+
      '<div class="acts"><button class="btn" onclick="send(\'ext:https://learn.chatgpt.com/docs/build-skills\')">Документация OpenAI о скиллах и плагинах</button></div>';
  }
  return o;
}
function cpy(b){
  var t=Array.prototype.map.call(b.parentNode.querySelectorAll('.cmd'),function(e){return e.textContent}).join('\n');
  function ok(){var o=b.textContent;b.textContent='Скопировано';setTimeout(function(){b.textContent=o},1400)}
  function fb(){var x=document.createElement('textarea');x.value=t;x.style.position='fixed';x.style.opacity='0';document.body.appendChild(x);x.select();
    try{document.execCommand('copy');ok()}catch(e){}document.body.removeChild(x)}
  if(navigator.clipboard&&navigator.clipboard.writeText){navigator.clipboard.writeText(t).then(ok,fb)}else fb();
}
function tgl(i){document.getElementById('c'+i).classList.toggle('ins')}
function ext(i){var u=C.items[i].u;send((/^https:\/\/github\.com\//.test(u)?'gh:':'ext:')+u)}
function askTr(list){
  waiting=true;
  list.forEach(function(x){tried[x.id]=1;inflight[x.id]=1});
  send('tr:req\n'+list.map(function(x){return x.id+'\t'+x.d}).join('\n'));
  setTimeout(function(){if(waiting){waiting=false;inflight={};render()}},90000);
  render();
}
function autoTr(){
  if(!AUTO||waiting||D.trbusy||!C) return;
  var need=[];
  for(var k=0;k<vis.length&&need.length<10;k++){
    var x=C.items[vis[k]];
    if(x.d&&!RU[x.k]&&!trOf(x)&&!tried[x.id]) need.push(x);
  }
  if(need.length) askTr(need);
}
function trOne(i){var x=C.items[i]; if(waiting||D.trbusy) return; askTr([x])}
function trResult(asked,map){
  waiting=false; D.trbusy=false;
  asked.forEach(function(id){delete inflight[id]});
  for(var k in map) TR[k]=map[k];
  render();
}
function setAuto(v){AUTO=v;send('set:autotr='+(v?1:0));if(v)autoTr()}
function card(x,i,ws){
  var own=RU[x.k], tr=own?'':trOf(x), ru=own||tr, pretty=x.n;
  var chips='<span class="chip ai '+x.a+'">'+(x.a==='claude'?'Claude':'ChatGPT')+'</span>'+
    '<span class="chip">'+(x.t==='skill'?'Скилл':'Плагин')+'</span>'+
    (x.c?'<span class="chip">'+esc(catName(x.c))+'</span>':'')+
    (isNew(x)?'<span class="chip new">Новое</span>':'')+
    (x.x?'<span class="chip warn">Только Codex</span>':'')+
    (tr?'<span class="chip" title="Машинный перевод, может быть неточным">авто-перевод</span>':'');
  var body=ru?'<div class="ds">'+mark(ru,ws)+'</div>'+(x.d?'<div class="orig">'+mark(x.d,ws)+'</div>':''):
    (x.d?'<div class="ds">'+mark(x.d,ws)+'</div>':'<div class="ds" style="color:var(--muted)">Описания нет — откройте страницу, чтобы узнать подробнее.</div>');
  return '<div class="card" id="c'+i+'"><div class="h"><b>'+mark(pretty,ws)+'</b>'+chips+'</div>'+body+
    '<div class="acts"><button class="btn" onclick="tgl('+i+')">Как установить</button>'+
    '<button class="btn" onclick="ext('+i+')">Открыть страницу</button>'+
    (x.d&&!ru?(inflight[x.id]?'<span class="state" style="margin:0 0 0 4px">Перевожу…</span>':'<button class="btn" onclick="trOne('+i+')">Перевести</button>'):'')+'</div>'+
    '<div class="inst">'+inst(x)+'</div></div>';
}
function render(){
  var st=document.getElementById('state'), el=document.getElementById('list'), btn=document.getElementById('ref');
  btn.disabled=!!D.busy; btn.textContent=D.busy?'Обновляется…':'Обновить';
  var s='';
  if(C) s+='Обновлено: '+ago(C.updated)+'. Всего в каталоге: '+C.items.length+'. ';
  if(D.busy) s+='Загружаю свежие списки…';
  if(D.err) s+='<span class="err">'+esc(D.err)+'</span> ';
  if(C&&C.failed&&C.failed.length) s+='<span class="err">Часть списка не загрузилась ('+esc(C.failed.join(', '))+') — показаны прошлые данные.</span>';
  st.innerHTML=s;
  if(!C){el.innerHTML='<div class="empty">'+(D.busy?'Загружаю списки из интернета…':'Список ещё не загружен.<br>Нажмите «Обновить» (нужен интернет).')+'</div>';return}
  var ws=words(), cat=document.getElementById('cat').value, nw=document.getElementById('onlyNew').checked;
  var idx=[];
  C.items.forEach(function(x,i){
    if(fAi&&x.a!==fAi) return; if(fType&&x.t!==fType) return;
    if(cat&&catName(x.c)!==cat) return; if(nw&&!isNew(x)) return;
    if(!hit(x,ws)) return; idx.push(i);
  });
  idx.sort(function(a,b){var x=C.items[a],y=C.items[b]; if(isNew(x)!==isNew(y)) return isNew(x)?-1:1; return x.n.toLowerCase()<y.n.toLowerCase()?-1:1});
  if(!idx.length){el.innerHTML='<div class="empty">Ничего не найдено.</div>';return}
  vis=idx.slice(0,shown);
  var h=vis.map(function(i){return card(C.items[i],i,ws)}).join('');
  if(idx.length>shown) h+='<div class="acts" style="justify-content:center"><button class="btn" onclick="shown+=PAGE;render()">Показать ещё ('+(idx.length-shown)+')</button></div>';
  el.innerHTML=h;
  autoTr();
}
function refresh(){send('catalog:refresh')}
function update(d){D=d;if(d.tr) TR=d.tr;parse();fillCats();render()}
parse();drawPills();fillCats();document.getElementById('autoTr').checked=AUTO;render();
</script></body></html>"##;
