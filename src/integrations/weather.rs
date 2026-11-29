use std::sync::Arc;
use std::time::Duration;

use crate::config::WeatherCfg;
use crate::http;
use crate::json::{n, obj, parse, s, Value};
use crate::timeutil::{iso_utc, now_unix};

use super::IntegrationError;

#[derive(Debug, Clone, PartialEq)]
pub struct WeatherReport {
    pub provider: String,
    pub observed_at: String,
    pub temperature_c: f64,
    pub feels_like_c: f64,
    pub humidity_percent: f64,
    pub wind_speed_kmh: f64,
    pub precipitation_mm: f64,
    pub weather_code: i64,
    pub summary: String,
}

impl WeatherReport {
    pub fn to_json(&self) -> Value {
        obj(vec![
            ("provider", s(&self.provider)),
            ("observed_at", s(&self.observed_at)),
            ("temperature_c", n(self.temperature_c)),
            ("feels_like_c", n(self.feels_like_c)),
            ("humidity_percent", n(self.humidity_percent)),
            ("wind_speed_kmh", n(self.wind_speed_kmh)),
            ("precipitation_mm", n(self.precipitation_mm)),
            ("weather_code", n(self.weather_code as f64)),
            ("summary", s(&self.summary)),
        ])
    }
}

/// Libellé des codes météo WMO.
pub fn wmo_summary(code: i64) -> &'static str {
    match code {
        0 => "ciel dégagé",
        1 => "plutôt dégagé",
        2 => "partiellement nuageux",
        3 => "couvert",
        45 | 48 => "brouillard",
        51 | 53 | 55 | 56 | 57 => "bruine",
        61 | 63 | 65 | 66 | 67 => "pluie",
        71 | 73 | 75 | 77 => "neige",
        80..=82 => "averses",
        85 | 86 => "averses de neige",
        95 => "orage",
        96 | 99 => "orage avec grêle",
        _ => "inconnu",
    }
}

pub trait WeatherProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn current(&self) -> Result<WeatherReport, IntegrationError>;
}

/// Parse une réponse Open-Meteo (fonction pure, testable hors réseau).
pub fn parse_open_meteo(provider: &str, body: &str) -> Result<WeatherReport, IntegrationError> {
    let v = parse(body)
        .map_err(|e| IntegrationError::InvalidResponse(provider.to_string(), e.to_string()))?;
    let current = v.get("current").ok_or_else(|| {
        IntegrationError::InvalidResponse(
            provider.to_string(),
            "champ 'current' absent".to_string(),
        )
    })?;
    let num = |k: &str| -> Result<f64, IntegrationError> {
        current.get(k).and_then(Value::as_f64).ok_or_else(|| {
            IntegrationError::InvalidResponse(provider.to_string(), format!("champ '{k}' absent"))
        })
    };
    let code = num("weather_code")? as i64;
    Ok(WeatherReport {
        provider: provider.to_string(),
        observed_at: current
            .get("time")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        temperature_c: num("temperature_2m")?,
        feels_like_c: num("apparent_temperature")?,
        humidity_percent: num("relative_humidity_2m")?,
        wind_speed_kmh: num("wind_speed_10m")?,
        precipitation_mm: num("precipitation")?,
        weather_code: code,
        summary: wmo_summary(code).to_string(),
    })
}

/// Fournisseur Open-Meteo (https://open-meteo.com), sans clé API. Appel sortant via le client HTTP interne.
pub struct OpenMeteoProvider {
    latitude: f64,
    longitude: f64,
    timeout: Duration,
}

impl OpenMeteoProvider {
    pub fn new(latitude: f64, longitude: f64, timeout: Duration) -> Self {
        OpenMeteoProvider {
            latitude,
            longitude,
            timeout,
        }
    }
}

impl WeatherProvider for OpenMeteoProvider {
    fn name(&self) -> &'static str {
        "open-meteo"
    }

    fn current(&self) -> Result<WeatherReport, IntegrationError> {
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,apparent_temperature,relative_humidity_2m,precipitation,weather_code,wind_speed_10m&timezone=auto",
            self.latitude, self.longitude
        );
        let body = http::http_request("GET", &url, &[], None, self.timeout)
            .map_err(|e| IntegrationError::Unavailable(self.name().to_string(), e.to_string()))?;
        parse_open_meteo(self.name(), &body)
    }
}

/// Fournisseur statique embarqué (démos et tests hors réseau).
pub struct StaticWeatherProvider;

impl WeatherProvider for StaticWeatherProvider {
    fn name(&self) -> &'static str {
        "static"
    }

    fn current(&self) -> Result<WeatherReport, IntegrationError> {
        Ok(WeatherReport {
            provider: self.name().to_string(),
            observed_at: iso_utc(now_unix()),
            temperature_c: 21.5,
            feels_like_c: 20.8,
            humidity_percent: 55.0,
            wind_speed_kmh: 12.0,
            precipitation_mm: 0.0,
            weather_code: 2,
            summary: wmo_summary(2).to_string(),
        })
    }
}

pub fn build_weather(cfg: &WeatherCfg) -> Option<Arc<dyn WeatherProvider>> {
    if !cfg.enabled {
        return None;
    }
    match cfg.provider.as_str() {
        "static" => Some(Arc::new(StaticWeatherProvider)),
        "open-meteo" => cfg.latitude.zip(cfg.longitude).map(|(lat, lon)| {
            Arc::new(OpenMeteoProvider::new(lat, lon, Duration::from_secs(10)))
                as Arc<dyn WeatherProvider>
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "current": {
            "time": "2026-11-28T16:00",
            "temperature_2m": 8.4,
            "apparent_temperature": 5.1,
            "relative_humidity_2m": 81.0,
            "precipitation": 0.2,
            "weather_code": 61,
            "wind_speed_10m": 18.5
        }
    }"#;

    #[test]
    fn parse_open_meteo_valide() {
        let report = parse_open_meteo("open-meteo", SAMPLE).expect("parse OK");
        assert_eq!(report.provider, "open-meteo");
        assert_eq!(report.temperature_c, 8.4);
        assert_eq!(report.weather_code, 61);
        assert_eq!(report.summary, "pluie");
        assert_eq!(report.humidity_percent, 81.0);
    }

    #[test]
    fn parse_open_meteo_invalide() {
        assert!(matches!(
            parse_open_meteo("open-meteo", "pas du json"),
            Err(IntegrationError::InvalidResponse(_, _))
        ));
        assert!(matches!(
            parse_open_meteo("open-meteo", r#"{"current":{}}"#),
            Err(IntegrationError::InvalidResponse(_, _))
        ));
    }

    #[test]
    fn wmo_summary_couvre_les_codes() {
        assert_eq!(wmo_summary(0), "ciel dégagé");
        assert_eq!(wmo_summary(95), "orage");
        assert_eq!(wmo_summary(9999), "inconnu");
    }

    #[test]
    fn static_provider_retourne_un_rapport() {
        let report = StaticWeatherProvider.current().expect("rapport");
        assert_eq!(report.provider, "static");
        assert!((0.0..=100.0).contains(&report.humidity_percent));
    }

    #[test]
    fn build_weather_desactive_retourne_none() {
        let cfg = WeatherCfg {
            enabled: false,
            provider: "static".to_string(),
            latitude: None,
            longitude: None,
        };
        assert!(build_weather(&cfg).is_none());
    }
}
