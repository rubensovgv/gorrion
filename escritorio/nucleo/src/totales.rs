use crate::contrato::{DayStat, EngineID, HistoryEntry, Stats};
use chrono::{DateTime, Datelike, Local, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Dia {
    local: u64,
    cloud: u64,
    count: u64,
    seconds: f64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Totales {
    days: BTreeMap<String, Dia>,
}

pub fn dia(fecha: DateTime<Utc>) -> NaiveDate {
    fecha.with_timezone(&Local).date_naive()
}

impl Totales {
    pub fn sumar(&mut self, e: &HistoryEntry) {
        let words = e.text.split_whitespace().count() as u64;
        if words == 0 {
            return;
        }
        let d = self.days.entry(dia(e.created).format("%Y-%m-%d").to_string()).or_default();
        if e.engine.is_some_and(EngineID::is_cloud) {
            d.cloud += words;
        } else {
            d.local += words;
        }
        d.count += 1;
        d.seconds += e.duration;
    }

    pub fn resumen(&self) -> Stats {
        self.resumen_a(Local::now().date_naive())
    }

    pub fn resumen_a(&self, hoy: NaiveDate) -> Stats {
        let mut r = Stats::default();
        let mut last: Option<NaiveDate> = None;
        let mut streak = 0;
        for (clave, d) in &self.days {
            let Ok(day) = NaiveDate::parse_from_str(clave, "%Y-%m-%d") else { continue };
            let words = d.local + d.cloud;
            r.days.push(DayStat { day, words, seconds: d.seconds, dictations: d.count });
            r.words_total += words;
            r.words_local += d.local;
            r.words_cloud += d.cloud;
            r.seconds_total += d.seconds;
            r.dictations_total += d.count;
            if day == hoy {
                r.words_today += words;
            }
            if (day.year(), day.month()) == (hoy.year(), hoy.month()) {
                r.words_month += words;
            }
            streak = if last.is_some_and(|l| (day - l).num_days() == 1) { streak + 1 } else { 1 };
            r.best_streak = r.best_streak.max(streak);
            last = Some(day);
        }
        if last.is_some_and(|l| (0..=1).contains(&(hoy - l).num_days())) {
            r.current_streak = streak;
        }
        r.seconds_saved = (r.words_total as f64 * 1.5 - r.seconds_total).max(0.0);
        if r.seconds_total > 0.0 {
            r.words_per_minute = (r.words_total as f64 * 60.0 / r.seconds_total) as u64;
        }
        r
    }
}
