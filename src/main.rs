#![forbid(unsafe_code)]
use jarvis_plugin_sdk::{Map, Plugin, Response, Value, json, process};
use std::sync::{Arc, RwLock};
mod yandex;

use yandex::{Maps, Settings, TravelMode, find_region, find_region_by_id, format_route};

const TOOL_ROUTE: &str = "get_route";

struct State {
    settings: Settings,
    info_city: String,
}

struct PluginState {
    state: Arc<RwLock<State>>,
    maps: Arc<Maps>,
}

impl PluginState {
    fn defaults(&self) -> (Settings, String) {
        let state = self.state.read().unwrap_or_else(|error| error.into_inner());
        (state.settings.clone(), state.info_city.clone())
    }

    fn default_city(&self) -> String {
        let (settings, info_city) = self.defaults();
        if settings.city.is_empty() {
            info_city
        } else {
            settings.city
        }
    }

    fn search_ll(&self) -> String {
        let (settings, _) = self.defaults();
        if let Some(region) = settings.region.and_then(find_region_by_id) {
            return format!("{},{}", region.lon, region.lat);
        }
        let city = self.default_city();
        if let Some(region) = find_region(&city) {
            return format!("{},{}", region.lon, region.lat);
        }
        "37.6173,55.7558".into()
    }

    async fn tool(&self, params: &Value) -> Result<Value, String> {
        let name = params.get("name").and_then(Value::as_str).unwrap_or("");
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        match name {
            TOOL_ROUTE => {
                let from = args
                    .get("from")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let to = args.get("to").and_then(Value::as_str).unwrap_or("").trim();
                if from.is_empty() || to.is_empty() {
                    return Ok(json!("Нужно назвать, откуда и куда ехать."));
                }
                if from.chars().count() > 250 || to.chars().count() > 250 {
                    return Ok(json!("Слишком длинный адрес."));
                }
                let mode =
                    TravelMode::parse(args.get("mode").and_then(Value::as_str).unwrap_or(""));
                let ll = self.search_ll();
                let answer = match self.maps.route(from, to, mode, &ll).await {
                    Ok(route) => format_route(&route),
                    Err(error) => format!("Не удалось построить маршрут: {error}"),
                };
                Ok(json!(answer))
            }
            _ => Err(format!("Неизвестный инструмент: {name}")),
        }
    }
}

impl Plugin for PluginState {
    fn tools(&self) -> Vec<Value> {
        vec![json!({
            "type": "function",
            "name": TOOL_ROUTE,
            "description": "Построить маршрут по Яндекс Картам между двумя адресами или местами: время в пути с учётом пробок и расстояние. Вызывай, когда просят объяснить, как добраться, доехать, дойти или доехать на транспорте от одного места до другого, или сколько времени займёт дорога.",
            "parameters": {
                "type": "object",
                "properties": {
                    "from": {
                        "type": "string",
                        "description": "Начальный адрес или место"
                    },
                    "to": {
                        "type": "string",
                        "description": "Конечный адрес или место"
                    },
                    "mode": {
                        "type": "string",
                        "enum": ["driving", "walking", "transit", "bicycle", "scooter"],
                        "description": "Как ехать: driving — на машине (по умолчанию), walking — пешком, transit — общественный транспорт, bicycle — велосипед, scooter — самокат"
                    }
                },
                "required": ["from", "to"]
            }
        })]
    }

    fn request(&self, method: &str, params: Value) -> Response<'_> {
        let method = method.to_owned();
        Box::pin(async move {
            match method.as_str() {
                "tool" => self.tool(&params).await,
                _ => Ok(Value::Null),
            }
        })
    }

    fn configure(&self, settings: Map<String, Value>) {
        if let Ok(mut state) = self.state.write() {
            state.settings = Settings::from_map(&settings);
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    process::serve(|init| {
        let info_city = init
            .info
            .get("city")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let _ = &init.settings;
        let maps = Maps::new()?;
        Ok(Box::new(PluginState {
            state: Arc::new(RwLock::new(State {
                settings: Settings::from_map(&init.settings),
                info_city,
            })),
            maps: Arc::new(maps),
        }))
    })
    .await
}
