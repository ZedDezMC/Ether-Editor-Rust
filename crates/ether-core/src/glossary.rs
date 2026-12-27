use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::paths::{
    exe_dir, read_text_strip_bom, replace_whole_word_ci, resolve_project_root, write_text_atomic,
};

const DEFAULT_PRIORITY_GLOSSARY_JSON: &str =
    include_str!("../../../data/priority_glossary.json");

#[derive(Debug, Clone)]
pub struct GlossaryService {
    glossary_path: PathBuf,
    /// category (lowercase: global, hsr, genshin, zzz, ...) -> { source -> target }
    categorized: BTreeMap<String, BTreeMap<String, String>>,
    /// flat lookup map (case-insensitive lookup via helper)
    flat: BTreeMap<String, String>,
}

impl GlossaryService {
    pub fn new(project_root: &Path) -> Self {
        let glossary_path = resolve_glossary_path(project_root);
        if !glossary_path.is_file() {
            let _ = write_text_atomic(&glossary_path, DEFAULT_PRIORITY_GLOSSARY_JSON);
        }
        let mut svc = Self {
            glossary_path,
            categorized: BTreeMap::new(),
            flat: BTreeMap::new(),
        };
        svc.reload();
        svc
    }

    pub fn path(&self) -> &Path {
        &self.glossary_path
    }

    pub fn reload(&mut self) {
        let mut categorized: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        for cat in ["global", "hsr", "genshin", "zzz"] {
            categorized.insert(cat.to_string(), BTreeMap::new());
        }

        let raw = read_text_strip_bom(&self.glossary_path)
            .unwrap_or_else(|_| DEFAULT_PRIORITY_GLOSSARY_JSON.to_string());
        if let Ok(Value::Object(root)) = serde_json::from_str::<Value>(&raw) {
            for (k, v) in root {
                let cat_key = k.to_lowercase();
                match v {
                    Value::Object(sub) => {
                        let entry = categorized.entry(cat_key).or_default();
                        if let Some(Value::Object(en_vi)) = sub.get("en_to_vi") {
                            for (tk, tv) in en_vi {
                                if let Some(s) = value_to_string(tv) {
                                    insert_ci(entry, tk.clone(), s);
                                }
                            }
                        } else {
                            for (tk, tv) in sub {
                                if let Some(s) = value_to_string(&tv) {
                                    insert_ci(entry, tk, s);
                                }
                            }
                        }
                    }
                    Value::String(s) => {
                        let entry = categorized.entry("global".to_string()).or_default();
                        insert_ci(entry, k, s);
                    }
                    _ => {}
                }
            }
        }

        let mut flat = BTreeMap::new();
        for terms in categorized.values() {
            for (k, v) in terms {
                insert_ci(&mut flat, k.clone(), v.clone());
            }
        }

        self.categorized = categorized;
        self.flat = flat;
    }

    pub fn categorized(&self) -> &BTreeMap<String, BTreeMap<String, String>> {
        &self.categorized
    }

    pub fn flat(&self) -> &BTreeMap<String, String> {
        &self.flat
    }

    pub fn lookup_ci(&self, key: &str) -> Option<&str> {
        if let Some(v) = self.flat.get(key) {
            return Some(v.as_str());
        }
        self.flat
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key) || k.to_lowercase() == key.to_lowercase())
            .map(|(_, v)| v.as_str())
    }

    pub fn add_term(&mut self, category: &str, source: &str, target: &str) {
        if source.is_empty() {
            return;
        }
        let cat = if category.is_empty() {
            "global".to_string()
        } else {
            category.to_lowercase()
        };
        let map = self.categorized.entry(cat).or_default();
        insert_ci(map, source.to_string(), target.to_string());
        insert_ci(&mut self.flat, source.to_string(), target.to_string());
    }

    pub fn remove_term(&mut self, category: Option<&str>, source: &str) {
        if source.is_empty() {
            return;
        }
        if let Some(cat) = category.filter(|c| !c.is_empty()) {
            if let Some(map) = self.categorized.get_mut(&cat.to_lowercase()) {
                remove_ci(map, source);
            }
        } else {
            for map in self.categorized.values_mut() {
                remove_ci(map, source);
            }
        }
        // Rebuild flat map so removing from one category preserves entries still in another
        self.flat.clear();
        for terms in self.categorized.values() {
            for (k, v) in terms {
                insert_ci(&mut self.flat, k.clone(), v.clone());
            }
        }
    }

    pub fn search_terms(&self, query: &str) -> Vec<(String, String)> {
        if query.is_empty() {
            return self
                .flat
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
        }
        let q = query.to_lowercase();
        self.flat
            .iter()
            .filter(|(k, v)| k.to_lowercase().contains(&q) || v.to_lowercase().contains(&q))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    pub fn save(&self) -> io::Result<()> {
        let mut root = Map::new();
        for (cat, terms) in &self.categorized {
            let mut en_to_vi = Map::new();
            for (k, v) in terms {
                en_to_vi.insert(k.clone(), Value::String(v.clone()));
            }
            let mut cat_obj = Map::new();
            cat_obj.insert("en_to_vi".to_string(), Value::Object(en_to_vi));
            cat_obj.insert("vi_to_en".to_string(), Value::Object(Map::new()));
            root.insert(cat.clone(), Value::Object(cat_obj));
        }

        let json = serde_json::to_string_pretty(&Value::Object(root))
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        write_text_atomic(&self.glossary_path, &json)
    }

    pub fn apply_glossary_replacement(&self, text: &str) -> String {
        if text.is_empty() || self.flat.is_empty() {
            return text.to_string();
        }
        let mut result = text.to_string();
        for (k, v) in &self.flat {
            if k.is_empty() {
                continue;
            }
            let (next, _) = replace_whole_word_ci(&result, k, v);
            result = next;
        }
        result
    }
}

fn resolve_glossary_path(project_root: &Path) -> PathBuf {
    let root = resolve_project_root(Some(project_root));
    let app_dir = exe_dir();
    let candidates = [
        root.join("data").join("priority_glossary.json"),
        root.join("priority_glossary.json"),
        app_dir.join("data").join("priority_glossary.json"),
        app_dir.join("priority_glossary.json"),
    ];
    for c in &candidates {
        if c.is_file() {
            return c.clone();
        }
    }
    root.join("data").join("priority_glossary.json")
}

fn value_to_string(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

fn insert_ci(map: &mut BTreeMap<String, String>, key: String, val: String) {
    let key_lower = key.to_lowercase();
    if let Some(existing_key) = map
        .keys()
        .find(|k| k.to_lowercase() == key_lower)
        .cloned()
    {
        if existing_key != key {
            map.remove(&existing_key);
        }
    }
    map.insert(key, val);
}

fn remove_ci(map: &mut BTreeMap<String, String>, key: &str) {
    let key_lower = key.to_lowercase();
    let matches: Vec<String> = map
        .keys()
        .filter(|k| k.to_lowercase() == key_lower)
        .cloned()
        .collect();
    for m in matches {
        map.remove(&m);
    }
}
