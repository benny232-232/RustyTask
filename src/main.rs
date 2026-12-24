use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

mod monitor;
#[cfg(windows)]
mod gui;

const DEFAULT_FILE: &str = "tasks.tsv";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Priority {
    High,
    Normal,
    Low,
}

impl Priority {
    fn parse(value: &str) -> Option<Priority> {
        match value.to_lowercase().as_str() {
            "haute" | "high" => Some(Priority::High),
            "normale" | "normal" => Some(Priority::Normal),
            "basse" | "low" => Some(Priority::Low),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Priority::High => "haute",
            Priority::Normal => "normale",
            Priority::Low => "basse",
        }
    }

    fn rank(self) -> u8 {
        match self {
            Priority::High => 0,
            Priority::Normal => 1,
            Priority::Low => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Task {
    id: u32,
    done: bool,
    priority: Priority,
    due: Option<String>,
    title: String,
}

// ---------- Dates ----------

fn is_leap(year: u32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn valid_date(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    if !b
        .iter()
        .enumerate()
        .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let Ok(year) = value[0..4].parse::<u32>() else {
        return false;
    };
    let Ok(month) = value[5..7].parse::<u32>() else {
        return false;
    };
    let Ok(day) = value[8..10].parse::<u32>() else {
        return false;
    };
    year >= 1 && (1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month)
}

fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d) = civil_from_days((secs / 86400) as i64);
    format!("{:04}-{:02}-{:02}", y, m, d)
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

// ---------- Stockage ----------

fn store_path() -> PathBuf {
    match env::var("RUSTYTASK_FILE") {
        Ok(p) if !p.is_empty() => PathBuf::from(p),
        _ => PathBuf::from(DEFAULT_FILE),
    }
}

fn sanitize(text: &str) -> String {
    text.replace(['\t', '\n', '\r'], " ")
}

fn load(path: &Path) -> Result<Vec<Task>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(path)
        .map_err(|e| format!("impossible de lire {}: {}", path.display(), e))?;
    let mut tasks = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let line_no = n + 1;
        let parts: Vec<&str> = line.split('\t').collect();
        let id: u32 = parts
            .first()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("ligne {} : identifiant invalide", line_no))?;
        let done = parts.get(1).map(|s| *s == "1").unwrap_or(false);
        let task = match parts.len() {
            3 => Task {
                id,
                done,
                priority: Priority::Normal,
                due: None,
                title: parts[2].to_string(),
            },
            5 => {
                let priority = Priority::parse(parts[2])
                    .ok_or_else(|| format!("ligne {} : priorité invalide", line_no))?;
                let due = parse_due_field(parts[3])
                    .map_err(|_| format!("ligne {} : date invalide", line_no))?;
                Task {
                    id,
                    done,
                    priority,
                    due,
                    title: parts[4].to_string(),
                }
            }
            _ => return Err(format!("ligne {} : format invalide", line_no)),
        };
        tasks.push(task);
    }
    Ok(tasks)
}

fn parse_due_field(value: &str) -> Result<Option<String>, ()> {
    let value = value.trim();
    if value.is_empty() || value == "-" {
        Ok(None)
    } else if valid_date(value) {
        Ok(Some(value.to_string()))
    } else {
        Err(())
    }
}

fn write_atomic(path: &Path, content: &str) -> Result<(), String> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tasks.tsv".to_string());
    let tmp = path.with_file_name(format!(".{}.{}.tmp", file_name, process::id()));
    fs::write(&tmp, content).map_err(|e| {
        format!(
            "impossible d'écrire dans {}: {}",
            path.parent().unwrap_or(path).display(),
            e
        )
    })?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("impossible d'écrire {}: {}", path.display(), e));
    }
    Ok(())
}

fn save(path: &Path, tasks: &[Task]) -> Result<(), String> {
    let mut out = String::new();
    for t in tasks {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            t.id,
            if t.done { 1 } else { 0 },
            t.priority.as_str(),
            t.due.as_deref().unwrap_or("-"),
            sanitize(&t.title)
        ));
    }
    write_atomic(path, &out)
}

// ---------- CSV ----------

fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn to_csv(tasks: &[Task]) -> String {
    let mut out = String::from("id,done,priority,due,title\n");
    for t in tasks {
        out.push_str(&format!(
            "{},{},{},{},{}\n",
            t.id,
            if t.done { 1 } else { 0 },
            t.priority.as_str(),
            csv_field(t.due.as_deref().unwrap_or("-")),
            csv_field(&sanitize(&t.title))
        ));
    }
    out
}

fn parse_csv(text: &str) -> Result<Vec<Vec<String>>, String> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' if field.is_empty() => in_quotes = true,
                ',' => row.push(std::mem::take(&mut field)),
                '\r' | '\n' => {
                    if c == '\r' && chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    if !(row.len() == 1 && row[0].is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                other => field.push(other),
            }
        }
    }
    if in_quotes {
        return Err("CSV invalide : guillemet non fermé".to_string());
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

fn from_csv(text: &str) -> Result<Vec<Task>, String> {
    let rows = parse_csv(text)?;
    let mut tasks = Vec::new();
    let mut seen: HashSet<u32> = HashSet::new();
    for (idx, row) in rows.iter().enumerate() {
        let line_no = idx + 1;
        if row.len() == 1 && row[0].trim().is_empty() {
            continue;
        }
        if idx == 0 && row[0].trim().eq_ignore_ascii_case("id") {
            continue;
        }
        if row.len() < 5 {
            return Err(format!(
                "ligne {} : il faut 5 colonnes (id, done, priority, due, title)",
                line_no
            ));
        }
        let id: u32 = row[0]
            .trim()
            .parse()
            .map_err(|_| format!("ligne {} : identifiant invalide", line_no))?;
        if !seen.insert(id) {
            return Err(format!("ligne {} : identifiant {} en double", line_no, id));
        }
        let done = match row[1].trim().to_lowercase().as_str() {
            "1" | "true" | "oui" | "yes" => true,
            "0" | "false" | "non" | "no" | "" => false,
            _ => return Err(format!("ligne {} : état invalide (1 ou 0)", line_no)),
        };
        let pr = row[2].trim();
        let priority = if pr.is_empty() || pr == "-" {
            Priority::Normal
        } else {
            Priority::parse(pr).ok_or_else(|| {
                format!("ligne {} : priorité invalide (haute, normale ou basse)", line_no)
            })?
        };
        let due = parse_due_field(&row[3]).map_err(|_| {
            format!("ligne {} : date invalide (format AAAA-MM-JJ)", line_no)
        })?;
        let title = sanitize(&row[4..].join(",")).trim().to_string();
        if title.is_empty() {
            return Err(format!("ligne {} : titre vide", line_no));
        }
        tasks.push(Task {
            id,
            done,
            priority,
            due,
            title,
        });
    }
    Ok(tasks)
}

// ---------- JSON ----------

fn json_escape(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn to_json(tasks: &[Task]) -> String {
    if tasks.is_empty() {
        return "[]\n".to_string();
    }
    let mut out = String::from("[\n");
    for (i, t) in tasks.iter().enumerate() {
        let due = match &t.due {
            Some(d) => format!("\"{}\"", json_escape(d)),
            None => "null".to_string(),
        };
        out.push_str(&format!(
            "  {{\n    \"id\": {},\n    \"done\": {},\n    \"priority\": \"{}\",\n    \"due\": {},\n    \"title\": \"{}\"\n  }}",
            t.id,
            t.done,
            t.priority.as_str(),
            due,
            json_escape(&sanitize(&t.title))
        ));
        if i + 1 < tasks.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("]\n");
    out
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn new(src: &str) -> Self {
        JsonParser {
            chars: src.chars().collect(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, c: char) -> Result<(), String> {
        self.skip_ws();
        if self.peek() == Some(c) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("JSON invalide : '{}' attendu à la position {}", c, self.pos))
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, String> {
        let mut value = 0u32;
        for _ in 0..4 {
            let Some(c) = self.peek() else {
                return Err("JSON invalide : code unicode incomplet".to_string());
            };
            self.pos += 1;
            let digit = c
                .to_digit(16)
                .ok_or_else(|| "JSON invalide : code unicode invalide".to_string())?;
            value = value * 16 + digit;
        }
        Ok(value)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut out = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err("JSON invalide : chaîne non fermée".to_string());
            };
            self.pos += 1;
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let Some(e) = self.peek() else {
                        return Err("JSON invalide : chaîne non fermée".to_string());
                    };
                    self.pos += 1;
                    match e {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'b' => out.push('\u{0008}'),
                        'f' => out.push('\u{000c}'),
                        'u' => {
                            let cp = self.parse_hex4()?;
                            let ch = if (0xD800..=0xDBFF).contains(&cp) {
                                if self.peek() == Some('\\')
                                    && self.chars.get(self.pos + 1) == Some(&'u')
                                {
                                    self.pos += 2;
                                    let low = self.parse_hex4()?;
                                    if (0xDC00..=0xDFFF).contains(&low) {
                                        let v = 0x10000 + ((cp - 0xD800) << 10) + (low - 0xDC00);
                                        char::from_u32(v).ok_or_else(|| {
                                            "JSON invalide : caractère unicode invalide".to_string()
                                        })?
                                    } else {
                                        return Err(
                                            "JSON invalide : paire de substitution incorrecte"
                                                .to_string(),
                                        );
                                    }
                                } else {
                                    return Err(
                                        "JSON invalide : paire de substitution incorrecte".to_string()
                                    );
                                }
                            } else {
                                char::from_u32(cp).ok_or_else(|| {
                                    "JSON invalide : caractère unicode invalide".to_string()
                                })?
                            };
                            out.push(ch);
                        }
                        _ => return Err(format!("JSON invalide : échappement inconnu \\{}", e)),
                    }
                }
                c => out.push(c),
            }
        }
    }

    fn parse_number(&mut self) -> Result<i64, String> {
        self.skip_ws();
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.pos == start || (self.pos == start + 1 && self.chars[start] == '-') {
            return Err(format!("JSON invalide : nombre attendu à la position {}", start));
        }
        if self.peek() == Some('.') || matches!(self.peek(), Some('e' | 'E')) {
            return Err("JSON invalide : nombre entier attendu".to_string());
        }
        let s: String = self.chars[start..self.pos].iter().collect();
        s.parse::<i64>()
            .map_err(|_| format!("JSON invalide : nombre invalide '{}'", s))
    }

    fn parse_literal(&mut self, word: &str) -> Result<(), String> {
        for expected in word.chars() {
            if self.peek() != Some(expected) {
                return Err(format!("JSON invalide : '{}' attendu", word));
            }
            self.pos += 1;
        }
        Ok(())
    }

    fn skip_value(&mut self) -> Result<(), String> {
        self.skip_ws();
        match self.peek() {
            Some('"') => {
                self.parse_string()?;
                Ok(())
            }
            Some('{') => {
                self.pos += 1;
                self.skip_ws();
                if self.peek() == Some('}') {
                    self.pos += 1;
                    return Ok(());
                }
                loop {
                    self.parse_string()?;
                    self.expect(':')?;
                    self.skip_value()?;
                    self.skip_ws();
                    match self.peek() {
                        Some(',') => self.pos += 1,
                        Some('}') => {
                            self.pos += 1;
                            return Ok(());
                        }
                        _ => return Err("JSON invalide : ',' ou '}' attendu".to_string()),
                    }
                }
            }
            Some('[') => {
                self.pos += 1;
                self.skip_ws();
                if self.peek() == Some(']') {
                    self.pos += 1;
                    return Ok(());
                }
                loop {
                    self.skip_value()?;
                    self.skip_ws();
                    match self.peek() {
                        Some(',') => self.pos += 1,
                        Some(']') => {
                            self.pos += 1;
                            return Ok(());
                        }
                        _ => return Err("JSON invalide : ',' ou ']' attendu".to_string()),
                    }
                }
            }
            Some('t') => self.parse_literal("true"),
            Some('f') => self.parse_literal("false"),
            Some('n') => self.parse_literal("null"),
            Some(c) if c == '-' || c.is_ascii_digit() => {
                self.parse_number()?;
                Ok(())
            }
            _ => Err(format!("JSON invalide : valeur attendue à la position {}", self.pos)),
        }
    }
}

fn from_json(text: &str) -> Result<Vec<Task>, String> {
    let mut p = JsonParser::new(text);
    let mut tasks = Vec::new();
    let mut seen: HashSet<u32> = HashSet::new();

    p.expect('[')?;
    p.skip_ws();
    if p.peek() == Some(']') {
        p.pos += 1;
    } else {
        loop {
            p.expect('{')?;
            let mut id: Option<u32> = None;
            let mut done: Option<bool> = None;
            let mut priority: Option<Priority> = None;
            let mut due: Option<String> = None;
            let mut title: Option<String> = None;

            p.skip_ws();
            if p.peek() == Some('}') {
                p.pos += 1;
            } else {
                loop {
                    let key = p.parse_string()?;
                    p.expect(':')?;
                    match key.as_str() {
                        "id" => {
                            let n = p.parse_number()?;
                            if !(0..=u32::MAX as i64).contains(&n) {
                                return Err(format!("JSON invalide : identifiant hors limites ({})", n));
                            }
                            id = Some(n as u32);
                        }
                        "done" => {
                            p.skip_ws();
                            match p.peek() {
                                Some('t') => {
                                    p.parse_literal("true")?;
                                    done = Some(true);
                                }
                                Some('f') => {
                                    p.parse_literal("false")?;
                                    done = Some(false);
                                }
                                _ => {
                                    return Err("JSON invalide : 'done' doit être true ou false".to_string())
                                }
                            }
                        }
                        "priority" => {
                            let s = p.parse_string()?;
                            priority = Some(
                                Priority::parse(&s)
                                    .ok_or_else(|| format!("priorité invalide : {}", s))?,
                            );
                        }
                        "due" => {
                            p.skip_ws();
                            if p.peek() == Some('n') {
                                p.parse_literal("null")?;
                                due = None;
                            } else {
                                let s = p.parse_string()?;
                                due = parse_due_field(&s)
                                    .map_err(|_| format!("date invalide : {}", s))?;
                            }
                        }
                        "title" => title = Some(p.parse_string()?),
                        _ => p.skip_value()?,
                    }
                    p.skip_ws();
                    match p.peek() {
                        Some(',') => p.pos += 1,
                        Some('}') => {
                            p.pos += 1;
                            break;
                        }
                        _ => return Err("JSON invalide : ',' ou '}' attendu".to_string()),
                    }
                }
            }

            let id = id.ok_or_else(|| "JSON invalide : champ 'id' manquant".to_string())?;
            if !seen.insert(id) {
                return Err(format!("identifiant {} en double", id));
            }
            let title = title.ok_or_else(|| "JSON invalide : champ 'title' manquant".to_string())?;
            let title = sanitize(&title).trim().to_string();
            if title.is_empty() {
                return Err(format!("tâche {} : titre vide", id));
            }
            tasks.push(Task {
                id,
                done: done.unwrap_or(false),
                priority: priority.unwrap_or(Priority::Normal),
                due,
                title,
            });

            p.skip_ws();
            match p.peek() {
                Some(',') => p.pos += 1,
                Some(']') => {
                    p.pos += 1;
                    break;
                }
                _ => return Err("JSON invalide : ',' ou ']' attendu".to_string()),
            }
        }
    }

    p.skip_ws();
    if p.pos != p.chars.len() {
        return Err("JSON invalide : contenu en trop après le tableau".to_string());
    }
    Ok(tasks)
}

fn is_json(path: &str) -> bool {
    Path::new(path)
        .extension()
        .map(|e| e.eq_ignore_ascii_case("json"))
        .unwrap_or(false)
}

// ---------- Options et affichage ----------

struct TaskOpts {
    title_parts: Vec<String>,
    due: Option<Option<String>>,
    priority: Option<Priority>,
}

fn parse_task_opts(args: &[String], allow_clear_due: bool) -> Result<TaskOpts, String> {
    let mut opts = TaskOpts {
        title_parts: Vec::new(),
        due: None,
        priority: None,
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--due" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "valeur manquante après --due".to_string())?;
                if value == "none" || value == "aucune" {
                    if !allow_clear_due {
                        return Err(format!(
                            "date invalide : {} (format attendu : AAAA-MM-JJ)",
                            value
                        ));
                    }
                    opts.due = Some(None);
                } else if valid_date(value) {
                    opts.due = Some(Some(value.clone()));
                } else {
                    return Err(format!(
                        "date invalide : {} (format attendu : AAAA-MM-JJ)",
                        value
                    ));
                }
                i += 2;
            }
            "--priority" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "valeur manquante après --priority".to_string())?;
                let priority = Priority::parse(value).ok_or_else(|| {
                    format!("priorité invalide : {} (haute, normale ou basse)", value)
                })?;
                opts.priority = Some(priority);
                i += 2;
            }
            other if other.starts_with("--") => {
                return Err(format!("option inconnue : {}", other))
            }
            other => {
                opts.title_parts.push(other.to_string());
                i += 1;
            }
        }
    }
    Ok(opts)
}

fn parse_id(raw: Option<&String>) -> Result<u32, String> {
    let raw = raw.ok_or_else(|| "identifiant manquant".to_string())?;
    raw.parse::<u32>()
        .map_err(|_| format!("identifiant invalide : {}", raw))
}

fn due_cmp(a: &Task, b: &Task) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (&a.due, &b.due) {
        (Some(x), Some(y)) => x.cmp(y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn list_lines(tasks: &[Task], status: &str, sort: &str, grep: Option<&str>, today: &str) -> Vec<String> {
    let needle = grep.map(|g| g.to_lowercase());
    let mut shown: Vec<&Task> = tasks
        .iter()
        .filter(|t| match status {
            "all" => true,
            "done" => t.done,
            _ => !t.done,
        })
        .filter(|t| match &needle {
            Some(n) => t.title.to_lowercase().contains(n.as_str()),
            None => true,
        })
        .collect();

    match sort {
        "due" => shown.sort_by(|a, b| {
            due_cmp(a, b)
                .then(a.priority.rank().cmp(&b.priority.rank()))
                .then(a.id.cmp(&b.id))
        }),
        "priority" => shown.sort_by(|a, b| {
            a.priority
                .rank()
                .cmp(&b.priority.rank())
                .then(due_cmp(a, b))
                .then(a.id.cmp(&b.id))
        }),
        _ => shown.sort_by(|a, b| a.id.cmp(&b.id)),
    }

    let mut lines = Vec::new();
    for t in shown {
        let mut line = format!(
            "{:>3} [{}] {}",
            t.id,
            if t.done { 'x' } else { ' ' },
            t.title
        );
        if t.priority != Priority::Normal {
            line.push_str(&format!(" [{}]", t.priority.as_str()));
        }
        if let Some(due) = &t.due {
            if !t.done && due.as_str() < today {
                line.push_str(&format!(" [EN RETARD {}]", due));
            } else {
                line.push_str(&format!(" [échéance {}]", due));
            }
        }
        lines.push(line);
    }
    lines
}

fn print_help() {
    println!("rustytask - gestionnaire de tâches en ligne de commande");
    println!();
    println!("Usage :");
    println!("  rustytask add <titre> [--due AAAA-MM-JJ] [--priority haute|normale|basse]");
    println!("  rustytask list [all|todo|done] [--sort id|due|priority] [--grep <mot>]");
    println!("  rustytask edit <id> [<nouveau titre>] [--due AAAA-MM-JJ|none] [--priority ...]");
    println!("  rustytask done <id>        marque une tâche comme terminée");
    println!("  rustytask undone <id>      remet une tâche à faire");
    println!("  rustytask remove <id>      supprime une tâche");
    println!("  rustytask clear            supprime les tâches terminées");
    println!("  rustytask export <fichier> exporte vers un fichier .csv ou .json");
    println!("  rustytask import <fichier> remplace la liste par un fichier .csv ou .json");
    println!("  rustytask monitor [--once] [--interval s] [--top n]  moniteur systeme");
    println!("  rustytask gui                                      fenetre du moniteur systeme");
    println!("  rustytask help             affiche cette aide");
    println!();
    println!("Fichier de stockage : {} (modifiable avec RUSTYTASK_FILE).", DEFAULT_FILE);
}

// ---------- Commandes ----------

fn run(args: &[String], path: &Path) -> Result<(), String> {
    let Some(cmd) = args.first() else {
        print_help();
        return Ok(());
    };
    let rest = &args[1..];

    match cmd.as_str() {
        "add" => {
            let opts = parse_task_opts(rest, false)?;
            let title = sanitize(&opts.title_parts.join(" ")).trim().to_string();
            if title.is_empty() {
                return Err("titre manquant".to_string());
            }
            let mut tasks = load(path)?;
            let id = tasks.iter().map(|t| t.id).max().unwrap_or(0) + 1;
            tasks.push(Task {
                id,
                done: false,
                priority: opts.priority.unwrap_or(Priority::Normal),
                due: opts.due.flatten(),
                title: title.clone(),
            });
            save(path, &tasks)?;
            println!("Tâche {} ajoutée : {}", id, title);
        }
        "list" => {
            let mut status = String::from("todo");
            let mut sort = String::from("id");
            let mut grep: Option<String> = None;
            let mut i = 0;
            while i < rest.len() {
                let arg = rest[i].as_str();
                match arg {
                    "all" | "todo" | "done" => {
                        status = arg.to_string();
                        i += 1;
                    }
                    "--sort" => {
                        let value = rest
                            .get(i + 1)
                            .ok_or_else(|| "valeur manquante après --sort".to_string())?;
                        if !matches!(value.as_str(), "id" | "due" | "priority") {
                            return Err(format!("tri invalide : {} (id, due ou priority)", value));
                        }
                        sort = value.clone();
                        i += 2;
                    }
                    "--grep" => {
                        let value = rest
                            .get(i + 1)
                            .ok_or_else(|| "mot manquant après --grep".to_string())?;
                        grep = Some(value.clone());
                        i += 2;
                    }
                    other => return Err(format!("option invalide pour list : {}", other)),
                }
            }
            let tasks = load(path)?;
            let lines = list_lines(&tasks, &status, &sort, grep.as_deref(), &today());
            if lines.is_empty() {
                println!("Aucune tâche.");
            } else {
                for line in lines {
                    println!("{}", line);
                }
            }
        }
        "edit" => {
            let id = parse_id(rest.first())?;
            let opts = parse_task_opts(&rest[1..], true)?;
            let title = sanitize(&opts.title_parts.join(" ")).trim().to_string();
            if title.is_empty() && opts.due.is_none() && opts.priority.is_none() {
                return Err("rien à modifier : donnez un titre, --due ou --priority".to_string());
            }
            let mut tasks = load(path)?;
            let pos = tasks
                .iter()
                .position(|t| t.id == id)
                .ok_or_else(|| format!("tâche {} introuvable", id))?;
            if !title.is_empty() {
                tasks[pos].title = title;
            }
            if let Some(due) = opts.due {
                tasks[pos].due = due;
            }
            if let Some(priority) = opts.priority {
                tasks[pos].priority = priority;
            }
            save(path, &tasks)?;
            println!("Tâche {} modifiée.", id);
        }
        "done" | "undone" | "remove" => {
            let id = parse_id(rest.first())?;
            let mut tasks = load(path)?;
            let Some(pos) = tasks.iter().position(|t| t.id == id) else {
                return Err(format!("tâche {} introuvable", id));
            };
            match cmd.as_str() {
                "done" => {
                    tasks[pos].done = true;
                    save(path, &tasks)?;
                    println!("Tâche {} terminée.", id);
                }
                "undone" => {
                    tasks[pos].done = false;
                    save(path, &tasks)?;
                    println!("Tâche {} remise à faire.", id);
                }
                _ => {
                    tasks.remove(pos);
                    save(path, &tasks)?;
                    println!("Tâche {} supprimée.", id);
                }
            }
        }
        "clear" => {
            let mut tasks = load(path)?;
            let before = tasks.len();
            tasks.retain(|t| !t.done);
            let removed = before - tasks.len();
            save(path, &tasks)?;
            println!("{} tâche(s) terminée(s) supprimée(s).", removed);
        }
        "export" => {
            let target = rest
                .first()
                .ok_or_else(|| "nom de fichier manquant".to_string())?;
            let tasks = load(path)?;
            let content = if is_json(target) {
                to_json(&tasks)
            } else {
                to_csv(&tasks)
            };
            write_atomic(Path::new(target), &content)?;
            println!("{} tâche(s) exportée(s) vers {}.", tasks.len(), target);
        }
        "import" => {
            let source = rest
                .first()
                .ok_or_else(|| "nom de fichier manquant".to_string())?;
            let text = fs::read_to_string(source)
                .map_err(|e| format!("impossible de lire {}: {}", source, e))?;
            let tasks = if is_json(source) {
                from_json(&text)?
            } else {
                from_csv(&text)?
            };
            save(path, &tasks)?;
            println!("{} tâche(s) importée(s). La liste a été remplacée.", tasks.len());
        }
                    "monitor" | "top" => monitor::run(rest)?,
            "gui" => {
                #[cfg(windows)]
                unsafe { gui::run()?; }
                #[cfg(not(windows))]
                return Err("interface graphique disponible uniquement sur Windows".to_string());
            },
        "help" | "-h" | "--help" => print_help(),
        other => return Err(format!("commande inconnue : {}", other)),
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();

    // Double-clic sur rustytask.exe (pas de console parente) : on ouvre la
    // fenetre du moniteur systeme au lieu d'afficher l'aide.
    #[cfg(windows)]
    if args.is_empty() {
        use windows::Win32::System::Console::AttachConsole;
        let has_console = unsafe { AttachConsole(0x0fff_ffff).is_ok() };
        if !has_console {
            if let Err(err) = unsafe { gui::run() } {
                unsafe {
                    use windows::Win32::UI::WindowsAndMessaging::MessageBoxW;
                    use windows::core::HSTRING;
                    let _ = MessageBoxW(
                        None,
                        &HSTRING::from(err),
                        &HSTRING::from("RustyTask"),
                        windows::Win32::UI::WindowsAndMessaging::MB_OK
                            | windows::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
                    );
                }
            }
            return;
        }
    }

    let path = store_path();
    if let Err(err) = run(&args, &path) {
        eprintln!("Erreur : {}", err);
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        env::temp_dir().join(format!("rustytask_test_{}_{}.tsv", process::id(), name))
    }

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|s| s.to_string()).collect()
    }

    fn sample() -> Vec<Task> {
        vec![
            Task {
                id: 1,
                done: false,
                priority: Priority::Normal,
                due: None,
                title: "Acheter du pain".into(),
            },
            Task {
                id: 2,
                done: true,
                priority: Priority::High,
                due: Some("2027-01-15".into()),
                title: "Finir, le \"rapport\"".into(),
            },
            Task {
                id: 3,
                done: false,
                priority: Priority::Low,
                due: Some("2020-01-01".into()),
                title: "Réparer le vélo".into(),
            },
        ]
    }

    #[test]
    fn dates_are_validated() {
        assert!(valid_date("2027-01-15"));
        assert!(valid_date("2024-02-29"));
        assert!(!valid_date("2025-02-29"));
        assert!(!valid_date("2027-13-01"));
        assert!(!valid_date("2027-1-5"));
        assert!(!valid_date("2027/01/15"));
        assert!(!valid_date("abcd-01-15"));
    }

    #[test]
    fn converts_days_to_date() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(59), (1970, 3, 1));
        assert_eq!(civil_from_days(20089), (2025, 1, 1));
    }

    #[test]
    fn tsv_roundtrip_and_old_format() {
        let path = tmp("tsv");
        let _ = fs::remove_file(&path);
        save(&path, &sample()).unwrap();
        assert_eq!(load(&path).unwrap(), sample());

        let leftover = path.with_file_name(format!(
            ".{}.{}.tmp",
            path.file_name().unwrap().to_string_lossy(),
            process::id()
        ));
        assert!(!leftover.exists());

        fs::write(&path, "7\t1\tAncienne tâche\n").unwrap();
        let tasks = load(&path).unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].id, 7);
        assert!(tasks[0].done);
        assert_eq!(tasks[0].priority, Priority::Normal);
        assert_eq!(tasks[0].due, None);
        assert_eq!(tasks[0].title, "Ancienne tâche");
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn csv_roundtrip() {
        let tasks = sample();
        let csv = to_csv(&tasks);
        assert!(csv.contains("\"Finir, le \"\"rapport\"\"\""));
        assert_eq!(from_csv(&csv).unwrap(), tasks);
    }

    #[test]
    fn json_roundtrip() {
        let tasks = sample();
        let json = to_json(&tasks);
        assert!(json.contains("\"due\": null"));
        assert_eq!(from_json(&json).unwrap(), tasks);
    }

    #[test]
    fn json_handles_escapes() {
        let src = r#"[{"id": 1, "done": false, "priority": "haute", "due": "2027-01-15", "title": "Caf\u00e9 \"cr\u00e8me\""}]"#;
        let tasks = from_json(src).unwrap();
        assert_eq!(tasks[0].title, "Café \"crème\"");
        assert_eq!(tasks[0].priority, Priority::High);
        assert_eq!(tasks[0].due.as_deref(), Some("2027-01-15"));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(from_csv("id,done,priority,due,title\nx,0,normale,-,Titre\n").is_err());
        assert!(from_csv("id,done,priority,due,title\n1,0,normale,2027-99-01,Titre\n").is_err());
        assert!(from_csv("id,done,priority,due,title\n1,2,normale,-,Titre\n").is_err());
        assert!(from_csv("id,done,priority,due,title\n1,0,normale,-,\n").is_err());
        assert!(from_csv("1,0\n").is_err());
        assert!(from_json("[{\"id\": 1}]").is_err());
        assert!(from_json("[{\"id\": 1, \"title\": \"a\"}").is_err());
        assert!(from_json("[{\"id\": 1, \"title\": \"a\", \"due\": \"demain\"}]").is_err());
        assert!(from_json("[{\"id\": 1, \"title\": \"a\"}] x").is_err());
    }

    #[test]
    fn lists_sort_and_filter() {
        let tasks = sample();
        let today = "2026-12-24";

        let by_id = list_lines(&tasks, "all", "id", None, today);
        assert_eq!(
            by_id,
            vec![
                "  1 [ ] Acheter du pain".to_string(),
                "  2 [x] Finir, le \"rapport\" [haute] [échéance 2027-01-15]".to_string(),
                "  3 [ ] Réparer le vélo [basse] [EN RETARD 2020-01-01]".to_string(),
            ]
        );

        let by_due = list_lines(&tasks, "all", "due", None, today);
        assert!(by_due[0].starts_with("  3"));
        assert!(by_due[1].starts_with("  2"));
        assert!(by_due[2].starts_with("  1"));

        let by_priority = list_lines(&tasks, "all", "priority", None, today);
        assert!(by_priority[0].starts_with("  2"));
        assert!(by_priority[1].starts_with("  1"));
        assert!(by_priority[2].starts_with("  3"));

        assert_eq!(list_lines(&tasks, "todo", "id", None, today).len(), 2);
        assert_eq!(list_lines(&tasks, "done", "id", None, today).len(), 1);

        let found = list_lines(&tasks, "all", "id", Some("RAPPORT"), today);
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with("  2"));
        assert!(list_lines(&tasks, "all", "id", Some("introuvable"), today).is_empty());
    }

    #[test]
    fn commands_work_end_to_end() {
        let path = tmp("e2e");
        let _ = fs::remove_file(&path);

        run(&args(&["add", "Acheter", "du", "pain"]), &path).unwrap();
        run(
            &args(&[
                "add", "Finir", "le", "rapport", "--due", "2027-01-15", "--priority", "haute",
            ]),
            &path,
        )
        .unwrap();
        run(&args(&["list", "all"]), &path).unwrap();

        let tasks = load(&path).unwrap();
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[1].title, "Finir le rapport");
        assert_eq!(tasks[1].due.as_deref(), Some("2027-01-15"));
        assert_eq!(tasks[1].priority, Priority::High);

        run(&args(&["edit", "1", "Acheter", "du", "pain", "complet"]), &path).unwrap();
        assert_eq!(load(&path).unwrap()[0].title, "Acheter du pain complet");

        run(&args(&["edit", "1", "--due", "2027-02-01"]), &path).unwrap();
        assert_eq!(load(&path).unwrap()[0].due.as_deref(), Some("2027-02-01"));
        run(&args(&["edit", "1", "--due", "none"]), &path).unwrap();
        assert_eq!(load(&path).unwrap()[0].due, None);

        run(&args(&["done", "2"]), &path).unwrap();
        assert!(load(&path).unwrap()[1].done);
        run(&args(&["undone", "2"]), &path).unwrap();
        assert!(!load(&path).unwrap()[1].done);

        run(&args(&["done", "2"]), &path).unwrap();
        run(&args(&["clear"]), &path).unwrap();
        assert_eq!(load(&path).unwrap().len(), 1);

        run(&args(&["remove", "1"]), &path).unwrap();
        assert!(load(&path).unwrap().is_empty());

        assert!(run(&args(&["edit", "5", "Titre"]), &path).is_err());
        assert!(run(&args(&["edit", "5"]), &path).is_err());
        assert!(run(&args(&["add", "Titre", "--priority", "urgent"]), &path).is_err());
        assert!(run(&args(&["add", "Titre", "--due", "2027-02-30"]), &path).is_err());
        assert!(run(&args(&["add", "Titre", "--inconnue"]), &path).is_err());
        assert!(run(&args(&["list", "--sort", "titre"]), &path).is_err());
        assert!(run(&args(&["list", "fini"]), &path).is_err());
        assert!(run(&args(&["done", "abc"]), &path).is_err());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn export_and_import_roundtrip() {
        let path = tmp("store");
        let json_path = tmp("export.json");
        let csv_path = tmp("export.csv");
        for p in [&path, &json_path, &csv_path] {
            let _ = fs::remove_file(p);
        }
        save(&path, &sample()).unwrap();

        let json_arg = json_path.to_string_lossy().into_owned();
        let csv_arg = csv_path.to_string_lossy().into_owned();
        run(&["export".to_string(), json_arg.clone()], &path).unwrap();
        run(&["export".to_string(), csv_arg.clone()], &path).unwrap();

        save(&path, &[]).unwrap();
        run(&["import".to_string(), csv_arg.clone()], &path).unwrap();
        assert_eq!(load(&path).unwrap(), sample());

        save(&path, &[]).unwrap();
        run(&["import".to_string(), json_arg.clone()], &path).unwrap();
        assert_eq!(load(&path).unwrap(), sample());

        let missing = tmp("absent.csv").to_string_lossy().into_owned();
        assert!(run(&["import".to_string(), missing], &path).is_err());
        assert!(run(&args(&["export"]), &path).is_err());

        for p in [&path, &json_path, &csv_path] {
            let _ = fs::remove_file(p);
        }
    }
}
