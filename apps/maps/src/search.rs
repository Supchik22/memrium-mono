//! Place search through Nominatim: only when Enter is pressed (no searching while typing), at most one request a
//! second, on a worker thread, with the program's User-Agent.

use crate::net;
use serde_json::Value;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const NOMINATIM: &str = "https://nominatim.openstreetmap.org/search";

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    /// the rest of the display name (town, country)
    pub detail: String,
    pub lon: f64,
    pub lat: f64,
    /// south, north, west, east
    pub bbox: Option<[f64; 4]>,
    pub kind: String,
}

pub fn parse(json: &str) -> Result<Vec<Place>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let arr = v.as_array().ok_or("not a list")?;
    let num = |v: &Value| v.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| v.as_f64());
    Ok(arr
        .iter()
        .filter_map(|r| {
            let lat = num(r.get("lat")?)?;
            let lon = num(r.get("lon")?)?;
            let display = r.get("display_name").and_then(|d| d.as_str()).unwrap_or("").to_string();
            let name = r.get("name").and_then(|d| d.as_str()).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| display.split(',').next().unwrap_or("").trim().to_string());
            let detail = display.split_once(',').map(|(first, rest)| if first.trim() == name { rest.trim().to_string() } else { display.clone() }).unwrap_or_default();
            let bbox = r.get("boundingbox").and_then(|b| b.as_array()).and_then(|b| {
                let v: Vec<f64> = b.iter().filter_map(num).collect();
                (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
            });
            let kind = r.get("type").and_then(|d| d.as_str()).unwrap_or("").replace('_', " ");
            Some(Place { name, detail, lon, lat, bbox, kind })
        })
        .collect())
}

pub enum State {
    Idle,
    Busy(String),
    Done(Vec<Place>),
    Failed(String),
}

pub struct Search {
    pub state: State,
    tx: Sender<(String, Option<[f64; 4]>)>,
    rx: Receiver<Result<Vec<Place>, String>>,
    waker: Arc<Mutex<Option<chebrium::app::Waker>>>,
}

impl Search {
    pub fn new() -> Search {
        let (tx, worker_rx) = channel::<(String, Option<[f64; 4]>)>();
        let (reply, rx) = channel();
        let waker: Arc<Mutex<Option<chebrium::app::Waker>>> = Arc::new(Mutex::new(None));
        let w2 = waker.clone();
        std::thread::Builder::new()
            .name("maps-search".into())
            .spawn(move || {
                let mut last: Option<Instant> = None;
                while let Ok((mut q, mut area)) = worker_rx.recv() {
                    // only the newest of several quick Enters is asked
                    while let Ok(newer) = worker_rx.try_recv() {
                        (q, area) = newer;
                    }
                    // the policy: no more than one request a second
                    if let Some(t) = last {
                        let gap = Duration::from_millis(1100);
                        if t.elapsed() < gap {
                            std::thread::sleep(gap - t.elapsed());
                        }
                    }
                    last = Some(Instant::now());
                    // (an area: only what lies in it, west, north, east, south)
                    let bound = area.map(|a| format!("&viewbox={},{},{},{}&bounded=1", a[0], a[1], a[2], a[3])).unwrap_or_default();
                    let url = format!("{NOMINATIM}?format=jsonv2&limit=8&q={}{bound}", net::url_encode(&q));
                    let r = net::fetch(&url, None, Duration::from_secs(15)).map_err(|e| e.msg).and_then(|b| parse(&String::from_utf8_lossy(&b)));
                    let _ = reply.send(r);
                    if let Some(w) = w2.lock().unwrap().as_ref() {
                        w.wake();
                    }
                }
            })
            .ok();
        Search { state: State::Idle, tx, rx, waker }
    }

    pub fn set_waker(&mut self, w: chebrium::app::Waker) {
        *self.waker.lock().unwrap() = Some(w);
    }

    pub fn ask(&mut self, q: &str) {
        self.ask_in(q, None);
    }

    /// The same, only for places inside `area` (west, north, east, south, degrees).
    pub fn ask_in(&mut self, q: &str, area: Option<[f64; 4]>) {
        let q = q.trim();
        if q.is_empty() {
            self.state = State::Idle;
            return;
        }
        self.state = State::Busy(q.to_string());
        let _ = self.tx.send((q.to_string(), area));
    }

    /// True when an answer arrived.
    pub fn collect(&mut self) -> bool {
        let mut any = false;
        while let Ok(r) = self.rx.try_recv() {
            self.state = match r {
                Ok(p) => State::Done(p),
                Err(e) => State::Failed(e),
            };
            any = true;
        }
        any
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn nominatim_answers_are_read() {
        let j = r#"[{"place_id":1,"lat":"50.4501","lon":"30.5234","name":"Maidan Nezalezhnosti","display_name":"Maidan Nezalezhnosti, Kyiv, Ukraine","type":"square","boundingbox":["50.449","50.451","30.522","30.525"]},
                   {"lat":"48.8584","lon":"2.2945","display_name":"Eiffel Tower, Paris, France","type":"attraction"}]"#;
        let p = super::parse(j).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].name, "Maidan Nezalezhnosti");
        assert_eq!(p[0].detail, "Kyiv, Ukraine");
        assert_eq!(p[0].bbox, Some([50.449, 50.451, 30.522, 30.525]));
        assert_eq!(p[1].name, "Eiffel Tower");
        assert!((p[1].lon - 2.2945).abs() < 1e-9);
        assert!(super::parse("{}").is_err());
    }
}
