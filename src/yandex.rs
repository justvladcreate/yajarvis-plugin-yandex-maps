use reqwest::Client;
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;
use tokio::sync::Mutex;

const MAPS_HOME: &str = "https://yandex.ru/maps/";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";
const DEFAULT_LL: &str = "37.6173,55.7558";

#[derive(Clone, Debug)]
pub struct Settings {
    pub city: String,
    pub region: Option<u32>,
    pub fast: bool,
}

impl Settings {
    pub fn from_map(map: &serde_json::Map<String, Value>) -> Self {
        let text = |key: &str| {
            map.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let region = text("region").parse::<u32>().ok();
        Self {
            city: text("city"),
            region,
            fast: map.get("fast").and_then(Value::as_bool).unwrap_or(true),
        }
    }
}

pub struct Region {
    pub id: u32,
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub lon: f64,
    pub lat: f64,
}

static REGIONS: &[Region] = &[
    Region {
        id: 50,
        name: "Пермь",
        aliases: &[],
        lon: 56.229441,
        lat: 58.010454,
    },
    Region {
        id: 213,
        name: "Москва",
        aliases: &["мск"],
        lon: 37.6173,
        lat: 55.7558,
    },
    Region {
        id: 2,
        name: "Санкт-Петербург",
        aliases: &["петербург", "питер", "спб"],
        lon: 30.3351,
        lat: 59.9343,
    },
    Region {
        id: 54,
        name: "Екатеринбург",
        aliases: &["екб"],
        lon: 60.5975,
        lat: 56.8380,
    },
    Region {
        id: 65,
        name: "Новосибирск",
        aliases: &["нск"],
        lon: 82.9357,
        lat: 55.0084,
    },
    Region {
        id: 47,
        name: "Нижний Новгород",
        aliases: &["ннов", "нижний"],
        lon: 44.0059,
        lat: 56.3269,
    },
    Region {
        id: 43,
        name: "Казань",
        aliases: &[],
        lon: 49.1064,
        lat: 55.7961,
    },
    Region {
        id: 56,
        name: "Челябинск",
        aliases: &[],
        lon: 61.4368,
        lat: 55.1644,
    },
    Region {
        id: 66,
        name: "Омск",
        aliases: &[],
        lon: 73.3242,
        lat: 54.9885,
    },
    Region {
        id: 51,
        name: "Самара",
        aliases: &[],
        lon: 50.1002,
        lat: 53.1959,
    },
    Region {
        id: 39,
        name: "Ростов-на-Дону",
        aliases: &["ростов на дону", "ростов"],
        lon: 39.7015,
        lat: 47.2357,
    },
    Region {
        id: 172,
        name: "Уфа",
        aliases: &[],
        lon: 55.9721,
        lat: 54.7388,
    },
    Region {
        id: 62,
        name: "Красноярск",
        aliases: &[],
        lon: 92.8932,
        lat: 56.0153,
    },
    Region {
        id: 193,
        name: "Воронеж",
        aliases: &[],
        lon: 39.2003,
        lat: 51.6608,
    },
    Region {
        id: 38,
        name: "Волгоград",
        aliases: &[],
        lon: 44.5133,
        lat: 48.7080,
    },
    Region {
        id: 35,
        name: "Краснодар",
        aliases: &[],
        lon: 38.9753,
        lat: 45.0355,
    },
    Region {
        id: 194,
        name: "Саратов",
        aliases: &[],
        lon: 46.0343,
        lat: 51.5336,
    },
    Region {
        id: 55,
        name: "Тюмень",
        aliases: &[],
        lon: 65.5272,
        lat: 57.1522,
    },
    Region {
        id: 44,
        name: "Ижевск",
        aliases: &[],
        lon: 53.2045,
        lat: 56.8527,
    },
    Region {
        id: 197,
        name: "Барнаул",
        aliases: &[],
        lon: 83.7698,
        lat: 53.3548,
    },
];

fn norm_city(value: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for ch in value.trim().to_lowercase().replace('ё', "е").chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim().to_string()
}

pub fn find_region(city: &str) -> Option<&'static Region> {
    let key = norm_city(city);
    if key.is_empty() {
        return None;
    }
    for region in REGIONS {
        for alias in std::iter::once(region.name).chain(region.aliases.iter().copied()) {
            let alias = norm_city(alias);
            if key == alias || key.starts_with(&format!("{alias} ")) {
                return Some(region);
            }
        }
    }
    None
}

pub fn find_region_by_id(id: u32) -> Option<&'static Region> {
    REGIONS.iter().find(|region| region.id == id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TravelMode {
    Driving,
    Walking,
    Transit,
    Bicycle,
    Scooter,
}

impl TravelMode {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "walking" | "walk" | "foot" | "pedestrian" | "пешком" => Self::Walking,
            "transit" | "masstransit" | "public" | "bus" | "транспорт" => Self::Transit,
            "bicycle" | "bike" | "велосипед" => Self::Bicycle,
            "scooter" | "самокат" => Self::Scooter,
            _ => Self::Driving,
        }
    }

    pub fn yandex_type(self) -> &'static str {
        match self {
            Self::Driving => "auto",
            Self::Walking => "pedestrian",
            Self::Transit => "masstransit",
            Self::Bicycle => "bicycle",
            Self::Scooter => "scooter",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Driving => "на машине",
            Self::Walking => "пешком",
            Self::Transit => "на общественном транспорте",
            Self::Bicycle => "на велосипеде",
            Self::Scooter => "на самокате",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub address: String,
    pub lon: f64,
    pub lat: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Traffic {
    pub title: String,
    pub level: i64,
    pub hint: String,
    pub time: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub from: String,
    pub to: String,
    pub distance_m: f64,
    pub duration_s: f64,
    pub in_traffic_s: Option<f64>,
    pub transfers: Option<u64>,
    pub mode: TravelMode,
}

pub struct Maps {
    http: Client,
    session: Mutex<Option<Session>>,
}

#[derive(Clone)]
struct Session {
    csrf: String,
    session_id: String,
}

fn clean_text(value: &str) -> String {
    value
        .replace('\u{a0}', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn net_error(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "сервис не ответил вовремя".into()
    } else if error.is_connect() {
        "не удалось подключиться".into()
    } else {
        "ошибка сети".into()
    }
}

fn json_string(text: &str, key: &str) -> Option<String> {
    let marker = format!("\"{key}\"");
    let start = text.find(&marker)? + marker.len();
    let rest = &text[start..];
    let rest = rest[rest.find(':')? + 1..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn encode_component(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        let ch = *byte as char;
        if byte.is_ascii_alphanumeric() || "-_.~'*()".contains(ch) {
            out.push(ch);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn djb2(value: &str) -> String {
    let mut hash: u32 = 5381;
    for byte in value.as_bytes() {
        hash = hash.wrapping_mul(33) ^ u32::from(*byte);
    }
    hash.to_string()
}

fn signed_query(params: &BTreeMap<String, String>) -> String {
    let query = params
        .iter()
        .map(|(key, value)| format!("{}={}", encode_component(key), encode_component(value)))
        .collect::<Vec<_>>()
        .join("&");
    format!("{query}&s={}", djb2(&query))
}

fn xml_between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let begin = text.find(start)? + start.len();
    let tail = &text[begin..];
    let finish = tail.find(end)?;
    Some(tail[..finish].trim())
}

pub fn parse_traffic_xml(body: &str) -> Result<Traffic, String> {
    let start = body
        .find("<traffic")
        .ok_or("Яндекс Карты не вернули данные о пробках.")?;
    let block = &body[start..];
    let title = xml_between(block, "<title>", "</title>")
        .map(clean_text)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "городе".into());
    let level = xml_between(block, "<level>", "</level>")
        .and_then(|value| value.parse::<i64>().ok())
        .ok_or("Яндекс Карты не вернули балл пробок.")?;
    let hint = xml_between(block, "<hint lang=\"ru\">", "</hint>")
        .or_else(|| xml_between(block, "<hint>", "</hint>"))
        .map(clean_text)
        .unwrap_or_default();
    let time = xml_between(block, "<time>", "</time>")
        .map(clean_text)
        .unwrap_or_default();
    Ok(Traffic {
        title,
        level,
        hint,
        time,
    })
}

fn plural<'a>(count: u64, one: &'a str, few: &'a str, many: &'a str) -> &'a str {
    let last_two = count % 100;
    let last = count % 10;
    if (11..=14).contains(&last_two) {
        many
    } else if last == 1 {
        one
    } else if (2..=4).contains(&last) {
        few
    } else {
        many
    }
}

pub fn format_traffic(traffic: &Traffic) -> String {
    let balls = plural(traffic.level.max(0) as u64, "балл", "балла", "баллов");
    let mut text = format!(
        "Пробки — {}: {} {} из 10.",
        traffic.title, traffic.level, balls
    );
    if !traffic.hint.is_empty() {
        text.push(' ');
        text.push_str(&traffic.hint);
        if !traffic.hint.ends_with('.') {
            text.push('.');
        }
    }
    if !traffic.time.is_empty() {
        text.push_str(&format!(" Данные Яндекс Карт на {}.", traffic.time));
    }
    text
}

fn format_minutes(seconds: f64) -> String {
    let total = ((seconds / 60.0).round() as u64).max(1);
    if total < 60 {
        let word = match total {
            1 => "минуту",
            2..=4 => "минуты",
            _ => "минут",
        };
        return format!("{total} {word}");
    }
    let hours = total / 60;
    let minutes = total % 60;
    let hour_word = plural(hours, "час", "часа", "часов");
    if minutes == 0 {
        format!("{hours} {hour_word}")
    } else {
        let minute_word = match minutes {
            1 => "минуту",
            2..=4 => "минуты",
            _ => "минут",
        };
        format!("{hours} {hour_word} {minutes} {minute_word}")
    }
}

fn format_distance(meters: f64) -> String {
    if meters < 1000.0 {
        let value = ((meters / 10.0).round() * 10.0).max(10.0) as u64;
        let word = plural(value, "метр", "метра", "метров");
        return format!("{value} {word}");
    }
    let km = (meters / 1000.0 * 10.0).round() / 10.0;
    if (km.fract()).abs() < 0.05 {
        let value = km.round() as u64;
        let word = plural(value, "километр", "километра", "километров");
        format!("{value} {word}")
    } else {
        format!("{} километра", format!("{km:.1}").replace('.', ","))
    }
}

pub fn format_route(route: &Route) -> String {
    let duration = if route.mode == TravelMode::Driving {
        route.in_traffic_s.unwrap_or(route.duration_s)
    } else {
        route.duration_s
    };
    let mut text = format!(
        "По Яндекс Картам из «{}» в «{}» {} примерно {}, {}.",
        clean_text(&route.from),
        clean_text(&route.to),
        route.mode.label(),
        format_minutes(duration),
        format_distance(route.distance_m)
    );
    if route.mode == TravelMode::Driving
        && let Some(in_traffic) = route.in_traffic_s
    {
        let extra = in_traffic - route.duration_s;
        if extra >= 60.0 {
            text.push_str(&format!(
                " Пробки добавляют примерно {}.",
                format_minutes(extra)
            ));
        }
    }
    if route.mode == TravelMode::Transit
        && let Some(transfers) = route.transfers
    {
        if transfers == 0 {
            text.push_str(" Без пересадок.");
        } else {
            let word = plural(transfers, "пересадка", "пересадки", "пересадок");
            text.push_str(&format!(" Пересадок: {transfers} {word}."));
        }
    }
    text
}

impl Maps {
    pub fn new() -> Result<Self, String> {
        let http = Client::builder()
            .cookie_store(true)
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(12))
            .connect_timeout(Duration::from_secs(6))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|error| format!("Не создать HTTP-клиент: {error}"))?;
        Ok(Self {
            http,
            session: Mutex::new(None),
        })
    }

    async fn bootstrap(&self) -> Result<Session, String> {
        let response = self
            .http
            .get(MAPS_HOME)
            .header(
                "Accept",
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            )
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .send()
            .await
            .map_err(|error| format!("Нет связи с Яндекс Картами: {}", net_error(&error)))?;
        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|error| format!("Не прочитать ответ Яндекс Карт: {}", net_error(&error)))?;
        if !status.is_success() {
            return Err(format!(
                "Яндекс Карты ответили ошибкой HTTP {}",
                status.as_u16()
            ));
        }
        let csrf = json_string(&body, "csrfToken").ok_or("Яндекс Карты не выдали csrfToken")?;
        let session_id =
            json_string(&body, "sessionId").ok_or("Яндекс Карты не выдали sessionId")?;
        Ok(Session { csrf, session_id })
    }

    async fn session(&self, refresh: bool) -> Result<Session, String> {
        let mut guard = self.session.lock().await;
        if !refresh && let Some(session) = guard.as_ref() {
            return Ok(session.clone());
        }
        let session = self.bootstrap().await?;
        *guard = Some(session.clone());
        Ok(session)
    }

    async fn call_signed(
        &self,
        path: &str,
        params: &BTreeMap<String, String>,
    ) -> Result<Value, String> {
        for attempt in 0..2 {
            let session = self.session(attempt == 1).await?;
            let mut params = params.clone();
            params.insert("csrfToken".into(), session.csrf.clone());
            params.insert("sessionId".into(), session.session_id.clone());
            let url = format!("https://yandex.ru{path}?{}", signed_query(&params));
            let response = self
                .http
                .get(&url)
                .header("Accept", "*/*")
                .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
                .header("Origin", "https://yandex.ru")
                .header("Referer", MAPS_HOME)
                .send()
                .await
                .map_err(|error| format!("Нет связи с Яндекс Картами: {}", net_error(&error)))?;
            let status = response.status();
            let body = response.text().await.map_err(|error| {
                format!("Не прочитать ответ Яндекс Карт: {}", net_error(&error))
            })?;
            if !status.is_success() {
                return Err(format!(
                    "Яндекс Карты ответили ошибкой HTTP {}",
                    status.as_u16()
                ));
            }
            let value: Value = serde_json::from_str(&body)
                .map_err(|_| "Яндекс Карты вернули некорректный ответ".to_string())?;
            if value.get("data").is_some() {
                return Ok(value);
            }
            if value.get("csrfToken").is_some() && attempt == 0 {
                continue;
            }
            if let Some(message) = value
                .pointer("/error/message")
                .and_then(Value::as_str)
                .or_else(|| value.get("message").and_then(Value::as_str))
            {
                return Err(format!("Яндекс Карты: {message}"));
            }
            return Err("Яндекс Карты не приняли запрос. Попробуйте позже.".into());
        }
        Err("Яндекс Карты не приняли сессию. Попробуйте позже.".into())
    }

    pub async fn search(&self, query: &str, ll: &str) -> Result<Place, String> {
        let mut params = BTreeMap::new();
        for (key, value) in [
            ("add_type", "direct"),
            ("ajax", "1"),
            ("direct_page_id", "670942"),
            ("lang", "ru_RU"),
            (
                "ll",
                if ll.trim().is_empty() {
                    DEFAULT_LL
                } else {
                    ll.trim()
                },
            ),
            ("mode", "uri"),
            ("origin", "maps-form"),
            ("results", "25"),
            (
                "snippets",
                "masstransit/2.x,panoramas/1.x,businessrating/1.x,photos/2.x",
            ),
            ("text", query.trim()),
            ("z", "9"),
        ] {
            params.insert(key.to_string(), value.to_string());
        }
        let value = self.call_signed("/maps/api/search", &params).await?;
        let items = value
            .pointer("/data/items")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for item in items {
            let Some(coords) = item.get("coordinates").and_then(Value::as_array) else {
                continue;
            };
            if coords.len() < 2 {
                continue;
            }
            let (Some(lon), Some(lat)) = (coords[0].as_f64(), coords[1].as_f64()) else {
                continue;
            };
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let description = item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let address = item
                .get("address")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let label = if !address.is_empty() {
                address.to_string()
            } else if !description.is_empty() {
                format!("{title}, {description}")
            } else {
                title.to_string()
            };
            let address = clean_text(&label);
            if address.is_empty() {
                continue;
            }
            return Ok(Place { address, lon, lat });
        }
        Err(format!("Не нашёл адрес «{}».", query.trim()))
    }

    pub async fn route(
        &self,
        from: &str,
        to: &str,
        mode: TravelMode,
        ll: &str,
    ) -> Result<Route, String> {
        let start = self.search(from, ll).await?;
        let finish = self.search(to, ll).await?;
        let rll = format!("{},{}~{},{}", start.lon, start.lat, finish.lon, finish.lat);
        let mut params = BTreeMap::new();
        for (key, value) in [
            ("ajax", "1"),
            ("isHDRoutesExperiment", "true"),
            ("isIntercityRoute", "true"),
            ("lang", "ru"),
            ("locale", "ru_RU"),
            ("mode", "best"),
            ("rll", rll.as_str()),
            ("type", mode.yandex_type()),
        ] {
            params.insert(key.to_string(), value.to_string());
        }
        let value = self
            .call_signed("/maps/api/router/buildRoute", &params)
            .await?;
        let route = value
            .pointer("/data/routes/0")
            .ok_or("Яндекс Карты не нашли маршрут.")?;
        let duration_s = route.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
        if duration_s <= 0.0 {
            return Err("Яндекс Карты не смогли рассчитать время маршрута.".into());
        }
        let distance_m = route
            .pointer("/distance/value")
            .and_then(Value::as_f64)
            .or_else(|| route.get("distance").and_then(Value::as_f64))
            .unwrap_or(0.0);
        let in_traffic_s = route.get("durationInTraffic").and_then(Value::as_f64);
        let transfers = route.get("transfersCount").and_then(Value::as_u64);
        Ok(Route {
            from: start.address,
            to: finish.address,
            distance_m,
            duration_s,
            in_traffic_s,
            transfers,
            mode,
        })
    }

    pub async fn traffic(&self, region: Option<u32>) -> Result<Traffic, String> {
        let url = match region {
            Some(id) => format!("https://export.yandex.ru/bar/reginfo.xml?region={id}"),
            None => "https://export.yandex.ru/bar/reginfo.xml".to_string(),
        };
        let response = self
            .http
            .get(&url)
            .header("Accept", "application/xml,text/xml,*/*")
            .header("Accept-Language", "ru-RU,ru;q=0.9")
            .send()
            .await
            .map_err(|error| format!("Нет связи с Яндекс Картами: {}", net_error(&error)))?;
        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|error| format!("Не прочитать ответ Яндекс Карт: {}", net_error(&error)))?;
        if !status.is_success() {
            return Err(format!(
                "Яндекс Карты ответили ошибкой HTTP {}",
                status.as_u16()
            ));
        }
        parse_traffic_xml(&body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_known_cities() {
        assert_eq!(find_region("Пермь").map(|r| r.id), Some(50));
        assert_eq!(
            find_region("  пермь, пермский край ").map(|r| r.id),
            Some(50)
        );
        assert_eq!(find_region("Санкт-Петербург").map(|r| r.id), Some(2));
        assert_eq!(find_region("Питер").map(|r| r.id), Some(2));
        assert_eq!(find_region("Ростов-на-Дону").map(|r| r.id), Some(39));
        assert!(find_region("Неизвестный город").is_none());
    }

    #[test]
    fn parses_yandex_traffic_xml() {
        let body = r#"<?xml version="1.0" encoding="utf-8"?>
        <info lang="ru"><region id="50"><title>Пермь</title></region>
        <traffic region="50"><region id="50">
        <url>https://yandex.ru/maps/50/perm/probki</url><level>4</level>
        <time>17:49</time><hint lang="ru">Местами затруднения</hint>
        </region><title>Пермь</title></traffic></info>"#;
        let traffic = parse_traffic_xml(body).unwrap();
        assert_eq!(traffic.title, "Пермь");
        assert_eq!(traffic.level, 4);
        assert_eq!(traffic.hint, "Местами затруднения");
        assert_eq!(traffic.time, "17:49");
        assert_eq!(
            format_traffic(&traffic),
            "Пробки — Пермь: 4 балла из 10. Местами затруднения. Данные Яндекс Карт на 17:49."
        );
    }

    #[test]
    fn formats_routes_for_voice() {
        let route = Route {
            from: "Пермь, улица Ленина, 50".into(),
            to: "Пермь, Комсомольский проспект, 50".into(),
            distance_m: 2226.5,
            duration_s: 322.2,
            in_traffic_s: Some(465.2),
            transfers: None,
            mode: TravelMode::Driving,
        };
        assert_eq!(
            format_route(&route),
            "По Яндекс Картам из «Пермь, улица Ленина, 50» в «Пермь, Комсомольский проспект, 50» на машине примерно 8 минут, 2,2 километра. Пробки добавляют примерно 2 минуты."
        );
        let walking = Route {
            mode: TravelMode::Walking,
            duration_s: 1088.0,
            distance_m: 1410.0,
            in_traffic_s: None,
            ..route
        };
        assert_eq!(
            format_route(&walking),
            "По Яндекс Картам из «Пермь, улица Ленина, 50» в «Пермь, Комсомольский проспект, 50» пешком примерно 18 минут, 1,4 километра."
        );
    }

    #[test]
    fn signs_query_like_yandex_maps() {
        let mut params = BTreeMap::new();
        params.insert("a".into(), "привет мир".into());
        params.insert("b".into(), "1".into());
        let query = signed_query(&params);
        assert!(
            query.starts_with("a=%D0%BF%D1%80%D0%B8%D0%B2%D0%B5%D1%82%20%D0%BC%D0%B8%D1%80&b=1&s=")
        );
    }

    #[test]
    fn distance_and_plural_helpers() {
        assert_eq!(format_distance(230.0), "230 метров");
        assert_eq!(format_distance(2226.5), "2,2 километра");
        assert_eq!(format_distance(1000.0), "1 километр");
        assert_eq!(format_distance(5000.0), "5 километров");
        assert_eq!(format_minutes(59.0), "1 минуту");
        assert_eq!(format_minutes(120.0), "2 минуты");
        assert_eq!(format_minutes(3600.0), "1 час");
        assert_eq!(format_minutes(3900.0), "1 час 5 минут");
    }

    #[tokio::test]
    #[ignore]
    async fn live_yandex_maps_search_route_and_traffic() {
        let maps = Maps::new().unwrap();
        let traffic = maps.traffic(Some(50)).await.unwrap();
        assert_eq!(traffic.title, "Пермь");
        assert!((0..=10).contains(&traffic.level));
        let route = maps
            .route(
                "Пермь, улица Ленина, 50",
                "Пермь, Комсомольский проспект, 50",
                TravelMode::Driving,
                "56.229441,58.010454",
            )
            .await
            .unwrap();
        assert!(route.distance_m > 1000.0);
        assert!(route.duration_s > 60.0);
        println!("{}", format_traffic(&traffic));
        println!("{}", format_route(&route));
    }
}
