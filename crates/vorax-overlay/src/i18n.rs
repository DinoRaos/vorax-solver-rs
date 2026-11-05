//! The overlay's own words in the languages it can show. Each row of `TABLE` starts with the English, which is also how
//! it's looked up, so a text missing a row just stays English. Machine translations: the tray says so once (`NOTICE`).
//! Cards go by the names the game shows in each language where a recorded game showed them, by a machine's otherwise
//! (data/scan/cardNames.json). The debug log stays English, as "Your runs" reads it back.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Lang {
    #[default]
    En,
    De,
    Ru,
    ZhHans,
    ZhHant,
}

/// The languages as the tray offers them, with their buttons' labels (a Chinese label is drawn from a Chinese font).
pub const LANGS: [(Lang, &str); 5] = [(Lang::En, "EN"), (Lang::De, "DE"), (Lang::Ru, "RU"), (Lang::ZhHans, "简"), (Lang::ZhHant, "繁")];

static CURRENT: AtomicU8 = AtomicU8::new(0);

thread_local! {
    static ENGLISH_ONLY: Cell<bool> = const { Cell::new(false) };
}

pub fn set(l: Lang) {
    CURRENT.store(LANGS.iter().position(|x| x.0 == l).unwrap_or(0) as u8, Ordering::Relaxed);
}

pub fn current() -> Lang {
    if ENGLISH_ONLY.with(|e| e.get()) {
        return Lang::En;
    }
    LANGS[CURRENT.load(Ordering::Relaxed) as usize].0
}

/// `f`'s result with every text in English, whatever the language shown (for the debug log).
pub fn in_english<T>(f: impl FnOnce() -> T) -> T {
    ENGLISH_ONLY.with(|e| e.set(true));
    let out = f();
    ENGLISH_ONLY.with(|e| e.set(false));
    out
}

fn look_up(l: Lang, en: &'static str) -> &'static str {
    let Some(row) = TABLE.iter().find(|r| r[0] == en) else { return en };
    match l {
        Lang::En => en,
        Lang::De => row[1],
        Lang::Ru => row[2],
        Lang::ZhHans => row[3],
        Lang::ZhHant => row[4],
    }
}

/// A text in the language shown.
pub fn t(en: &'static str) -> &'static str {
    look_up(current(), en)
}

/// A text with its `{}` filled in, in order.
pub fn tf(en: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::new();
    let mut parts = t(en).split("{}");
    if let Some(first) = parts.next() {
        out.push_str(first);
    }
    for (i, part) in parts.enumerate() {
        if let Some(a) = args.get(i) {
            out.push_str(&a.to_string());
        }
        out.push_str(part);
    }
    out
}

#[derive(serde::Deserialize)]
struct CardNames {
    names: HashMap<String, String>,
}

fn card_names() -> &'static HashMap<String, CardNames> {
    static NAMES: OnceLock<HashMap<String, CardNames>> = OnceLock::new();
    NAMES.get_or_init(|| serde_json::from_str(include_str!("../../../data/scan/cardNames.json")).expect("cardNames.json"))
}

/// A card's name in the language shown.
pub fn card(en: &str) -> &str {
    let lang = match current() {
        Lang::En => return en,
        Lang::De => "de",
        Lang::Ru => "ru",
        Lang::ZhHans => "zh-Hans",
        Lang::ZhHant => "zh-Hant",
    };
    card_names().get(lang).and_then(|c| c.names.get(en)).map_or(en, |n| n.as_str())
}

/// A move as the debug log has it ("Xeno-Hormone  →  tanks 2 + 5"), in the language shown.
pub fn logged_move(mv: &str) -> String {
    if mv == "(nothing to advise)" || mv == "Reroll" {
        return TABLE.iter().find(|r| r[0] == mv).map_or_else(|| mv.to_string(), |r| t(r[0]).to_string());
    }
    let Some((name, tanks)) = mv.split_once("  →  ") else { return card(mv).to_string() };
    match tanks.strip_prefix("tanks ") {
        Some(several) => tf("{}  →  tanks {}", &[&card(name), &several]),
        None => tf("{}  →  tank {}", &[&card(name), &tanks.strip_prefix("tank ").unwrap_or(tanks)]),
    }
}

/// What the tray says the first time another language is chosen: its title, the line under it and the text.
pub const NOTICE: [&str; 3] = [
    "Translated by AI",
    "English is the original",
    "These translations were made by AI, so expect some mistakes. Cards go by the game's own names where we've seen them, by AI's otherwise: the highlighted card is the one to take.",
];

/// English, German, Russian, Simplified Chinese, Traditional Chinese.
const TABLE: &[[&str; 5]] = &[
    // the marks over the game
    ["Reroll", "Neu würfeln", "Перебросить", "刷新", "刷新"],
    ["always take it", "immer nehmen", "брать всегда", "必选", "必選"],
    // the share comes first: the pill colours it apart
    ["{}% reach {}k", "{}% erreichen {}k", "{}% достигают {}k", "{}% 达到 {}k", "{}% 達到 {}k"],
    ["{}  →  tank {}", "{}  →  Tank {}", "{}  →  ёмкость {}", "{}  →  容器 {}", "{}  →  容器 {}"],
    ["{}  →  tanks {}", "{}  →  Tanks {}", "{}  →  ёмкости {}", "{}  →  容器 {}", "{}  →  容器 {}"],
    ["Card {}", "Karte {}", "Карта {}", "卡牌 {}", "卡牌 {}"],
    ["Card {} not read: the advice can't count it", "Karte {} nicht gelesen: der Rat kann sie nicht mitzählen", "Карта {} не прочитана: совет её не учитывает", "卡牌 {} 未读取：建议无法计入", "卡牌 {} 未讀取：建議無法計入"],
    ["Cards {} not read: the advice can't count them", "Karten {} nicht gelesen: der Rat kann sie nicht mitzählen", "Карты {} не прочитаны: совет их не учитывает", "卡牌 {} 未读取：建议无法计入", "卡牌 {} 未讀取：建議無法計入"],
    ["No card read: no advice for this board", "Keine Karte gelesen: kein Rat für dieses Spielfeld", "Карты не прочитаны: совета нет", "未读取到卡牌：此局面没有建议", "未讀取到卡牌：此局面沒有建議"],
    // the tray
    ["v{} · update available: v{}", "v{} · Update verfügbar: v{}", "v{} · доступно обновление: v{}", "v{} · 有可用更新：v{}", "v{} · 有可用更新：v{}"],
    ["Updating to v{}… {}%", "Update auf v{}… {}%", "Обновление до v{}… {}%", "正在更新到 v{}… {}%", "正在更新到 v{}… {}%"],
    ["Update to v{}", "Update auf v{}", "Обновить до v{}", "更新到 v{}", "更新到 v{}"],
    ["what's new", "Neuerungen", "что нового", "更新内容", "更新內容"],
    ["Game log on: boards are read by themselves", "Spiel-Log an: Felder werden selbst gelesen", "Журнал игры включён: поле читается само", "游戏日志已开启：自动读取局面", "遊戲日誌已開啟：自動讀取局面"],
    ["Game log off: boards aren't read by themselves", "Spiel-Log aus: Felder werden nicht selbst gelesen", "Журнал игры выключен: поле само не читается", "游戏日志已关闭：不会自动读取局面", "遊戲日誌已關閉：不會自動讀取局面"],
    ["How to turn the game's log on", "So schaltest du das Spiel-Log ein", "Как включить журнал игры", "如何开启游戏日志", "如何開啟遊戲日誌"],
    ["The game's log (UE_game.log) wasn't found", "Das Spiel-Log (UE_game.log) wurde nicht gefunden", "Журнал игры (UE_game.log) не найден", "未找到游戏日志 (UE_game.log)", "未找到遊戲日誌 (UE_game.log)"],
    ["What to do", "Was tun", "Что делать", "如何处理", "如何處理"],
    ["Game log: checking…", "Spiel-Log: wird geprüft…", "Журнал игры: проверка…", "游戏日志：检查中…", "遊戲日誌：檢查中…"],
    ["Game log: waiting for the game", "Spiel-Log: wartet auf das Spiel", "Журнал игры: ожидание игры", "游戏日志：等待游戏", "遊戲日誌：等待遊戲"],
    ["Card names read with the {} text reader", "Kartennamen mit der Texterkennung {} gelesen", "Названия карт читает распознавание {}", "用 {} 文字识别读取卡牌名称", "用 {} 文字辨識讀取卡牌名稱"],
    ["No Windows text reader: cards read by their pictures", "Keine Windows-Texterkennung: Karten nach Bild", "Нет распознавания Windows: карты по картинкам", "没有 Windows 文字识别：按图片读取卡牌", "沒有 Windows 文字辨識：按圖片讀取卡牌"],
    ["Add English text recognition", "Texterkennung hinzufügen", "Добавить английский OCR", "添加英文文字识别", "新增英文文字辨識"],
    ["reads better", "liest besser", "читает лучше", "读取更准", "讀取更準"],
    ["Show overlay", "Overlay anzeigen", "Показывать оверлей", "显示覆盖层", "顯示覆蓋層"],
    ["Warn about unread cards", "Vor ungelesenen Karten warnen", "Предупреждения о картах", "提示未读取的卡牌", "提示未讀取的卡牌"],
    ["Read the board now", "Spielfeld jetzt lesen", "Прочитать поле сейчас", "立即读取局面", "立即讀取局面"],
    ["Instrument rerolls: {}", "Instr.-Rerolls: {}", "Перебросы: {}", "器械刷新次数：{}", "器械刷新次數：{}"],
    ["Marker colour", "Markierungsfarbe", "Цвет меток", "标记颜色", "標記顏色"],
    ["Cyan", "Cyan", "Голубой", "青色", "青色"],
    ["Green", "Grün", "Зелёный", "绿色", "綠色"],
    ["Magenta", "Magenta", "Пурпурный", "品红", "洋紅"],
    ["White", "Weiß", "Белый", "白色", "白色"],
    ["Gold", "Gold", "Золотой", "金色", "金色"],
    ["Language", "Sprache", "Язык", "语言", "語言"],
    ["English", "Englisch", "Английский", "英语", "英語"],
    ["German", "Deutsch", "Немецкий", "德语", "德語"],
    ["Russian", "Russisch", "Русский", "俄语", "俄語"],
    ["Simplified Chinese", "Chinesisch (vereinfacht)", "Китайский (упрощённый)", "简体中文", "簡體中文"],
    ["Traditional Chinese", "Chinesisch (traditionell)", "Китайский (традиционный)", "繁体中文", "繁體中文"],
    ["Your runs", "Deine Runs", "Ваши забеги", "你的记录", "你的紀錄"],
    ["the log", "das Log", "журнал", "日志", "日誌"],
    ["Quit", "Beenden", "Выход", "退出", "結束"],
    ["OK", "OK", "OK", "确定", "確定"],
    ["Translated by AI", "Von KI übersetzt", "Перевод сделан ИИ", "由 AI 翻译", "由 AI 翻譯"],
    ["English is the original", "Englisch ist das Original", "Оригинал на английском", "英文为原版", "英文為原版"],
    [
        "These translations were made by AI, so expect some mistakes. Cards go by the game's own names where we've seen them, by AI's otherwise: the highlighted card is the one to take.",
        "Diese Übersetzungen stammen von einer KI, rechne also mit Fehlern. Karten tragen die Namen aus dem Spiel, soweit wir sie gesehen haben, sonst die der KI: Nimm die markierte Karte.",
        "Эти переводы сделаны ИИ, поэтому возможны ошибки. Названия карт взяты из игры там, где мы их видели, остальные перевел ИИ: берите выделенную карту.",
        "这些翻译由 AI 完成，可能存在错误。卡牌名称凡已见过的均取自游戏，其余由 AI 翻译：选择高亮的卡牌即可。",
        "這些翻譯由 AI 完成，可能存在錯誤。卡牌名稱凡已見過的均取自遊戲，其餘由 AI 翻譯：選擇標示的卡牌即可。",
    ],
    // the tray's cards
    ["Game log not found", "Spiel-Log nicht gefunden", "Журнал игры не найден", "未找到游戏日志", "未找到遊戲日誌"],
    ["Boards aren't read by themselves", "Spielfelder werden nicht von selbst gelesen", "Поле само не читается", "不会自动读取局面", "不會自動讀取局面"],
    [
        "The overlay looks for UE_game.log in the game's Saved\\Logs folder. Start the game, or start the overlay with --log <path>.",
        "Das Overlay sucht UE_game.log im Ordner Saved\\Logs des Spiels. Starte das Spiel oder das Overlay mit --log <Pfad>.",
        "Оверлей ищет UE_game.log в папке игры Saved\\Logs. Запустите игру или оверлей с --log <путь>.",
        "覆盖层会在游戏的 Saved\\Logs 文件夹中查找 UE_game.log。请启动游戏，或用 --log <路径> 启动覆盖层。",
        "覆蓋層會在遊戲的 Saved\\Logs 資料夾中尋找 UE_game.log。請啟動遊戲，或用 --log <路徑> 啟動覆蓋層。",
    ],
    ["Meanwhile Ctrl+Alt+X reads the board.", "Bis dahin liest Strg+Alt+X das Spielfeld.", "Пока что поле читает Ctrl+Alt+X.", "在此之前可按 Ctrl+Alt+X 读取局面。", "在此之前可按 Ctrl+Alt+X 讀取局面。"],
    ["Turn the game's log on", "Spiel-Log einschalten", "Включите журнал игры", "开启游戏日志", "開啟遊戲日誌"],
    ["Until then boards aren't read by themselves", "Bis dahin werden Felder nicht selbst gelesen", "До тех пор поле само не читается", "在此之前不会自动读取局面", "在此之前不會自動讀取局面"],
    ["1.  In the game, press Esc", "1.  Drücke im Spiel Esc", "1.  В игре нажмите Esc", "1.  在游戏中按 Esc", "1.  在遊戲中按 Esc"],
    ["2.  Open Account Related", "2.  Öffne das Konto-Menü (Account Related)", "2.  Откройте аккаунт (Account Related)", "2.  打开账号相关 (Account Related)", "2.  開啟帳號相關 (Account Related)"],
    ["3.  Click Enable Log", "3.  Klicke auf Log aktivieren (Enable Log)", "3.  Нажмите включение журнала (Enable Log)", "3.  点击启用日志 (Enable Log)", "3.  點擊啟用日誌 (Enable Log)"],
    ["4.  Log out and back in", "4.  Ab- und wieder anmelden", "4.  Выйдите и войдите снова", "4.  退出并重新登录", "4.  登出並重新登入"],
    ["Update available", "Update verfügbar", "Доступно обновление", "有可用更新", "有可用更新"],
    ["v{} is out · you have v{}", "v{} ist da · du hast v{}", "вышла v{} · у вас v{}", "v{} 已发布 · 当前为 v{}", "v{} 已發布 · 目前為 v{}"],
    ["What's new", "Neuerungen", "Что нового", "更新内容", "更新內容"],
    ["Later", "Später", "Позже", "稍后", "稍後"],
    ["What's new in v{}", "Neu in v{}", "Что нового в v{}", "v{} 更新内容", "v{} 更新內容"],
    ["You have v{}", "Du hast v{}", "У вас v{}", "当前为 v{}", "目前為 v{}"],
    ["The release on GitHub", "Die Version auf GitHub", "Выпуск на GitHub", "GitHub 上的发布页", "GitHub 上的發布頁"],
    ["open", "öffnen", "открыть", "打开", "開啟"],
    ["Update now", "Jetzt updaten", "Обновить сейчас", "立即更新", "立即更新"],
    ["Updating to v{}", "Update auf v{}", "Обновление до v{}", "正在更新到 v{}", "正在更新到 v{}"],
    ["Downloading from github.com/{}", "Lädt von github.com/{}", "Загрузка с github.com/{}", "正在从 github.com/{} 下载", "正在從 github.com/{} 下載"],
    ["{}% · then it checks the file and restarts", "{}% · danach Dateiprüfung und Neustart", "{}% · затем проверка файла и перезапуск", "{}% · 之后校验文件并重启", "{}% · 之後校驗檔案並重新啟動"],
    ["Update failed", "Update fehlgeschlagen", "Обновление не удалось", "更新失败", "更新失敗"],
    ["The overlay keeps v{}", "Das Overlay bleibt auf v{}", "Оверлей остаётся на v{}", "覆盖层保持 v{}", "覆蓋層保持 v{}"],
    ["English text recognition", "Englische Texterkennung", "Распознавание английского", "英文文字识别", "英文文字辨識"],
    ["Card names are read more reliably", "Kartennamen werden zuverlässiger gelesen", "Названия карт читаются надёжнее", "更可靠地读取卡牌名称", "更可靠地讀取卡牌名稱"],
    [
        "With the game in English, Windows reads card names best with its English text recognition. Windows Settings → Time & language → Language & region → Add a language → English (United States).",
        "Bei englischem Spiel liest Windows Kartennamen am besten mit seiner englischen Texterkennung. Windows-Einstellungen → Zeit und Sprache → Sprache und Region → Sprache hinzufügen → Englisch (USA).",
        "Если игра на английском, Windows лучше читает названия карт с английским распознаванием. Параметры Windows → Время и язык → Язык и регион → Добавить язык → Английский (США).",
        "游戏为英文时，Windows 使用英文文字识别读取卡牌名称效果最好。Windows 设置 → 时间和语言 → 语言和区域 → 添加语言 → 英语（美国）。",
        "遊戲為英文時，Windows 使用英文文字辨識讀取卡牌名稱效果最好。Windows 設定 → 時間與語言 → 語言與地區 → 新增語言 → 英文（美國）。",
    ],
    ["Or, in PowerShell as administrator:", "Oder in PowerShell als Administrator:", "Или в PowerShell от администратора:", "或者以管理员身份在 PowerShell 中运行：", "或者以系統管理員身分在 PowerShell 中執行："],
    [
        "Never paste a command into PowerShell you don't understand. This one only adds Windows' own English text recognition.",
        "Füge nie einen Befehl in PowerShell ein, den du nicht verstehst. Dieser fügt nur die englische Texterkennung von Windows hinzu.",
        "Не вставляйте в PowerShell команды, которых не понимаете. Эта только добавляет английское распознавание Windows.",
        "切勿在 PowerShell 中粘贴你不理解的命令。此命令只会添加 Windows 自带的英文文字识别。",
        "切勿在 PowerShell 中貼上你不理解的命令。此命令只會新增 Windows 內建的英文文字辨識。",
    ],
    ["Then start the overlay again.", "Starte danach das Overlay neu.", "Затем снова запустите оверлей.", "然后重新启动覆盖层。", "然後重新啟動覆蓋層。"],
    // your runs
    ["Raw log", "Roh-Log", "Журнал", "原始日志", "原始日誌"],
    ["No runs yet: they show up here once the overlay has read a game.", "Noch keine Runs: Sie erscheinen, sobald das Overlay ein Spiel gelesen hat.", "Забегов пока нет: они появятся, когда оверлей прочитает игру.", "暂无记录：覆盖层读取游戏后会显示在这里。", "暫無紀錄：覆蓋層讀取遊戲後會顯示在這裡。"],
    ["Today · {}", "Heute · {}", "Сегодня · {}", "今天 · {}", "今天 · {}"],
    ["Yesterday · {}", "Gestern · {}", "Вчера · {}", "昨天 · {}", "昨天 · {}"],
    ["{}% reach 840k", "{}% erreichen 840k", "{}% достигают 840k", "{}% 达到 840k", "{}% 達到 840k"],
    ["Round {} · last read {} · {} boards{}", "Runde {} · zuletzt gelesen {} · {} Spielfelder{}", "Раунд {} · последнее чтение {} · полей: {}{}", "第 {} 回合 · 最后读取 {} · {} 个局面{}", "第 {} 回合 · 最後讀取 {} · {} 個局面{}"],
    ["no instruments read", "keine Instrumente gelesen", "инструменты не прочитаны", "未读取到器械", "未讀取到器械"],
    ["Instrument", "Instrument", "Инструмент", "器械", "器械"],
    ["Protocol", "Protokoll", "Протокол", "手术方案", "手術方案"],
    ["Potion", "Trank", "Зелье", "药剂", "藥劑"],
    ["(nothing to advise)", "(kein Rat)", "(совета нет)", "（无建议）", "（無建議）"],
    ["Instruments: {}", "Instrumente: {}", "Инструменты: {}", "器械：{}", "器械：{}"],
    [
        "Runs read by the overlay: {} · newest first · click a run for its boards",
        "Gelesene Runs: {} · neueste zuerst · Run anklicken für seine Spielfelder",
        "Прочитано забегов: {} · сначала новые · нажмите на забег, чтобы увидеть поля",
        "覆盖层读取的记录：{} · 最新在前 · 点击记录查看局面",
        "覆蓋層讀取的紀錄：{} · 最新在前 · 點擊紀錄查看局面",
    ],
    // a tank's family and rarity, short
    ["Bone", "Knochen", "Страж", "骨卫兵", "骨衛兵"],
    ["Aem", "Aem", "Чужой", "异魔", "異魔"],
    ["Agi", "Agi", "Агито", "觉醒者", "覺醒者"],
    ["Pest", "Parasit", "Паразит", "蛊虫", "蠱蟲"],
    ["N", "N", "Об", "普通", "普通"],
    ["M", "M", "Маг", "魔法", "魔法"],
    ["R", "S", "Ред", "稀有", "稀有"],
    ["B", "B", "Босс", "首领", "首領"],
    // a day of a month and a time
    ["Jan {} · {}", "{}. Jan · {}", "{} янв · {}", "1月{}日 · {}", "1月{}日 · {}"],
    ["Feb {} · {}", "{}. Feb · {}", "{} фев · {}", "2月{}日 · {}", "2月{}日 · {}"],
    ["Mar {} · {}", "{}. Mär · {}", "{} мар · {}", "3月{}日 · {}", "3月{}日 · {}"],
    ["Apr {} · {}", "{}. Apr · {}", "{} апр · {}", "4月{}日 · {}", "4月{}日 · {}"],
    ["May {} · {}", "{}. Mai · {}", "{} мая · {}", "5月{}日 · {}", "5月{}日 · {}"],
    ["Jun {} · {}", "{}. Jun · {}", "{} июн · {}", "6月{}日 · {}", "6月{}日 · {}"],
    ["Jul {} · {}", "{}. Jul · {}", "{} июл · {}", "7月{}日 · {}", "7月{}日 · {}"],
    ["Aug {} · {}", "{}. Aug · {}", "{} авг · {}", "8月{}日 · {}", "8月{}日 · {}"],
    ["Sep {} · {}", "{}. Sep · {}", "{} сен · {}", "9月{}日 · {}", "9月{}日 · {}"],
    ["Oct {} · {}", "{}. Okt · {}", "{} окт · {}", "10月{}日 · {}", "10月{}日 · {}"],
    ["Nov {} · {}", "{}. Nov · {}", "{} ноя · {}", "11月{}日 · {}", "11月{}日 · {}"],
    ["Dec {} · {}", "{}. Dez · {}", "{} дек · {}", "12月{}日 · {}", "12月{}日 · {}"],
    // the tray icon's tip
    ["Vorax overlay (Ctrl+Alt+V show/hide)", "Vorax-Overlay (Ctrl+Alt+V ein/aus)", "Оверлей Vorax (Ctrl+Alt+V показать/скрыть)", "Vorax 覆盖层（Ctrl+Alt+V 显示/隐藏）", "Vorax 覆蓋層（Ctrl+Alt+V 顯示/隱藏）"],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_fills_in_the_same_places() {
        for row in TABLE {
            for text in &row[1..] {
                assert_eq!(text.matches("{}").count(), row[0].matches("{}").count(), "{}", row[0]);
                assert!(!text.is_empty(), "{}", row[0]);
            }
        }
    }

    #[test]
    fn every_text_has_one_row() {
        for (i, row) in TABLE.iter().enumerate() {
            assert!(TABLE[i + 1..].iter().all(|r| r[0] != row[0]), "{}", row[0]);
        }
    }

    #[test]
    fn the_odds_come_first_in_every_language() {
        for l in [Lang::De, Lang::Ru, Lang::ZhHans, Lang::ZhHant] {
            assert!(look_up(l, "{}% reach {}k").starts_with("{}% "));
        }
    }

    #[test]
    fn every_card_has_its_name_in_every_language() {
        let names: serde_json::Value = serde_json::from_str(include_str!("../../../data/scan/names.json")).unwrap();
        for kind in ["potion", "instrument"] {
            for card in names[kind].as_array().unwrap() {
                let card = card.as_str().unwrap();
                for lang in ["de", "ru", "zh-Hans", "zh-Hant"] {
                    assert!(card_names()[lang].names.contains_key(card), "{lang}: {card}");
                }
            }
        }
    }

    #[test]
    fn a_logged_move_reads_back() {
        assert_eq!(logged_move("Xeno-Hormone  →  tanks 2 + 5"), "Xeno-Hormone  →  tanks 2 + 5");
        assert_eq!(logged_move("Twin Hormone - Pest  →  tank 1"), "Twin Hormone - Pest  →  tank 1");
        assert_eq!(logged_move("Reroll"), "Reroll");
        assert_eq!(logged_move("Incubation Sac"), "Incubation Sac");
    }

    #[test]
    fn a_text_without_a_row_stays_english() {
        assert_eq!(look_up(Lang::Ru, "Intern Shelley"), "Intern Shelley");
    }

    #[test]
    fn every_text_in_the_code_has_a_row() {
        for source in [include_str!("draw.rs"), include_str!("app/window.rs"), include_str!("app/menu.rs"), include_str!("app/logview.rs")] {
            for call in ["t(\"", "tf(\""] {
                for (at, _) in source.match_indices(call) {
                    // a call to `t`, not a word's end
                    if source[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let en = source[at + call.len()..].split('"').next().unwrap();
                    assert!(TABLE.iter().any(|r| r[0].replace('\\', "\\\\") == en), "no row for {en:?}");
                }
            }
        }
    }
}
