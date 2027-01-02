use crate::contrato::DictionaryTerm;
use fancy_regex::Regex;
use spellbook::Dictionary;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{LazyLock, Mutex},
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
use uuid::Uuid;

static COMUNES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    "que gran aqui para con como donde cuando porque desde sobre entre tienes tiene quiero puedes puedo tenemos estamos esta estas hacer tiempo correo trabajo cambiar cambios nada todos ahora siempre gracias tambien antes despues primero segundo clavillo mejor mensaje ejemplo manana prueba cuenta forma parte nuevo nueva punto equipo proyecto estaba mismo cosas mucho cuando"
        .split(' ')
        .collect()
});
static MULETILLAS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?<![\w-])[¿¡]?(?:eh+|em+m+|mmm+|uh+|uh?m+|er+)\b(?!-)[,?!\. ]*").unwrap()
});
static TROZOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\p{N}]+(?:/[\p{L}\p{N}]+)*").unwrap());
static LEXICO: Mutex<Option<Vec<Dictionary>>> = Mutex::new(None);

fn en_lexico(word: &str) -> bool {
    let mut g = LEXICO.lock().unwrap_or_else(|e| e.into_inner());
    let lista = g.get_or_insert_with(|| {
        [
            (include_str!("../lexico/es_ES.aff"), include_str!("../lexico/es_ES.dic")),
            (include_str!("../lexico/en_US.aff"), include_str!("../lexico/en_US.dic")),
        ]
        .into_iter()
        .filter_map(|(aff, dic)| Dictionary::new(aff, dic).ok())
        .collect()
    });
    lista.iter().any(|d| d.check(word))
}

pub fn vaciar() {
    if let Ok(mut g) = LEXICO.lock() {
        *g = None;
    }
}

pub fn handy() -> Vec<String> {
    leer_handy().unwrap_or_default()
}

fn leer_handy() -> Option<Vec<String>> {
    let archivo: PathBuf = dirs::data_dir()?.join("com.pais.handy/settings_store.json");
    let datos: serde_json::Value = serde_json::from_slice(&std::fs::read(archivo).ok()?).ok()?;
    let lista = datos.get("custom_words").or_else(|| datos.get("settings")?.get("custom_words"))?;
    Some(lista.as_array()?.iter().filter_map(|v| v.as_str().map(String::from)).collect())
}

pub fn pista(terms: &[DictionaryTerm]) -> String {
    let mut result = String::new();
    for term in por_uso(terms) {
        let word = term.term.trim();
        if word.is_empty() {
            continue;
        }
        let addition = if result.is_empty() { word.to_string() } else { format!(", {word}") };
        if result.len() + addition.len() + usize::from(!word.ends_with('.')) <= 224 {
            result += &addition;
        }
    }
    if !result.is_empty() && !result.ends_with('.') {
        result.push('.');
    }
    result
}

pub fn por_uso(terms: &[DictionaryTerm]) -> Vec<&DictionaryTerm> {
    let mut orden: Vec<_> = terms.iter().collect();
    orden.sort_by_key(|t| std::cmp::Reverse(t.uses));
    orden
}

pub fn clave(s: &str) -> String {
    s.to_lowercase().nfd().filter(|c| !is_combining_mark(*c) && c.is_alphanumeric()).collect()
}

pub fn sonido(s: &str) -> String {
    [
        ("tx", "ch"),
        ("ph", "f"),
        ("qu", "k"),
        ("ce", "se"),
        ("ci", "si"),
        ("c", "k"),
        ("v", "b"),
        ("z", "s"),
        ("x", "ks"),
        ("h", ""),
        ("ll", "y"),
        ("y", "i"),
        ("ii", "i"),
        ("mm", "m"),
        ("tt", "t"),
    ]
    .iter()
    .fold(s.to_string(), |s, (a, b)| if s.contains(a) { s.replace(a, b) } else { s })
}

pub fn cerca(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let corto = a.len().min(b.len());
    if corto < 6 || a.len().abs_diff(b.len()) > 2 || a[0] != b[0] {
        return false;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    let mut next = vec![0; b.len() + 1];
    for (i, c) in a.iter().enumerate() {
        next[0] = i + 1;
        for (j, d) in b.iter().enumerate() {
            next[j + 1] = (row[j] + usize::from(c != d)).min(row[j + 1] + 1).min(next[j] + 1);
        }
        std::mem::swap(&mut row, &mut next);
    }
    row[b.len()] <= if corto >= 9 { 2 } else { 1 }
}

fn mayuscula(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_uppercase)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub fn corregir(text: &str, terms: &[DictionaryTerm], fillers: bool) -> (String, HashSet<Uuid>) {
    let mut result =
        if fillers { MULETILLAS.replace_all(text, "").into_owned() } else { text.to_string() };
    if mayuscula(text) && result.chars().next().is_some_and(char::is_lowercase) {
        result = capital(&result);
    }
    if terms.is_empty() {
        return (result.trim().into(), HashSet::new());
    }
    let mut cache: HashMap<String, bool> = HashMap::new();
    let mut conocida = |s: &str| -> bool {
        let word = s.to_lowercase();
        *cache
            .entry(word)
            .or_insert_with_key(|w| COMUNES.contains(clave(w).as_str()) || en_lexico(w))
    };
    let spans: Vec<(usize, usize)> =
        TROZOS.find_iter(&result).flatten().map(|m| (m.start(), m.end())).collect();
    let rules: Vec<_> = terms
        .iter()
        .map(|t| {
            let k = clave(&t.term);
            let s = sonido(&k);
            (t, k, t.sounds_like.iter().map(|a| a.to_lowercase()).collect::<Vec<_>>(), s)
        })
        .collect();
    let mut used = HashSet::new();
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut i = 0;
    while i < spans.len() {
        let mut best = 0;
        let mut end = i + 1;
        let mut found: Option<&DictionaryTerm> = None;
        for j in i..(i + 6).min(spans.len()) {
            if j > i && !result[spans[j - 1].1..spans[j].0].chars().all(|c| c == ' ') {
                break;
            }
            let original = &result[spans[i].0..spans[j].1];
            let lower = original.to_lowercase();
            let k = clave(original);
            let phonetic = sonido(&k);
            let largo = k.chars().count();
            let elegible = largo >= 5
                && !COMUNES.contains(k.as_str())
                && (j == i
                    || original
                        .split(' ')
                        .filter(|p| !p.is_empty())
                        .all(|p| !COMUNES.contains(clave(p).as_str()) && p.chars().count() >= 2));
            for (t, target, aliases, s) in &rules {
                let mut score = 0;
                if original == t.term || aliases.iter().any(|a| a == &lower) {
                    score = 4;
                } else if elegible {
                    if k == *target {
                        score = 3;
                    } else if phonetic == *s {
                        score = 2;
                    } else if j - i <= 1 && cerca(&phonetic, s) {
                        score = 1;
                    }
                }
                let proper = score == 2
                    && j == i
                    && i > 0
                    && largo >= 7
                    && mayuscula(original)
                    && mayuscula(&t.term)
                    && !result[spans[i - 1].1..spans[i].0].contains(['.', '!', '?']);
                if !proper
                    && (1..4).contains(&score)
                    && original.split(' ').filter(|p| !p.is_empty()).all(&mut conocida)
                {
                    continue;
                }
                if score > 0 && score >= best {
                    best = score;
                    found = Some(t);
                    end = j + 1;
                }
            }
        }
        if let Some(t) = found {
            let (a, b) = (spans[i].0, spans[end - 1].1);
            let inicio = i == 0 || result[spans[i - 1].1..a].contains(['.', '!', '?']);
            let texto = if mayuscula(&result[a..b]) && inicio { capital(&t.term) } else { t.term.clone() };
            edits.push((a, b, texto));
            used.insert(t.id);
        }
        i = end;
    }
    for (a, b, s) in edits.into_iter().rev() {
        result.replace_range(a..b, &s);
    }
    (result.trim().into(), used)
}
