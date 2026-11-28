use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::WeatherCfg;

use super::{BoxFuture, IntegrationError};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    fn current(&self) -> BoxFuture<'_, Result<WeatherReport, IntegrationError>>;
}

#[derive(Debug, Deserialize)]
struct OpenMeteoResponse {
    current: OpenMeteoCurrent,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoCurrent {
    time: String,
    temperature_2m: f64,
    apparent_temperature: f64,
    relative_humidity_2m: f64,
    precipitation: f64,
    weather_code: i64,
    wind_speed_10m: f64,
}

/// Parse une réponse Open-Meteo (fonction pure, testable hors réseau).
pub fn parse_open_meteo(provider: &str, body: &str) -> Result<WeatherReport, IntegrationError> {
    let parsed: OpenMeteoResponse = serde_json::from_str(body)
        .map_err(|e| IntegrationError::InvalidResponse(provider.to_string(), e.to_string()))?;
    let c = parsed.current;
    Ok(WeatherReport {
        provider: provider.to_string(),
        observed_at: c.time,
        temperature_c: c.temperature_2m,
        feels_like_c: c.apparent_temperature,
        humidity_percent: c.relative_humidity_2m,
        wind_speed_kmh: c.wind_speed_10m,
        precipitation_mm: c.precipitation,
        weather_code: c.weather_code,
        summary: wmo_summary(c.weather_code).to_string(),
    })
}

/// Fournisseur Open-Meteo (https://open-meteo.com), sans clé API.
pub struct OpenMeteoProvider {
    client: reqwest::Client,
    latitude: f64,
    longitude: f64,
}

impl OpenMeteoProvider {
    pub fn new(latitude: f64, longitude: f64, timeout: Duration) -> Self {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        OpenMeteoProvider {
            client,
            latitude,
            longitude,
        }
    }
}

impl WeatherProvider for OpenMeteoProvider {
    fn name(&self) -> &'static str {
        "open-meteo"
    }

    fn current(&self) -> BoxFuture<'_, Result<WeatherReport, IntegrationError>> {
        Box::pin(async move {
            let url = format!(
                "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,apparent_temperature,relative_humidity_2m,precipitation,weather_code,wind_speed_10m&timezone=auto",
                self.latitude, self.longitude
            );
            let body = self
                .client
                .get(&url)
                .send()
                .await
                .map_err(|e| IntegrationError::Unavailable(self.name().to_string(), e.to_string()))?
                .error_for_status()
                .map_err(|e| IntegrationError::Unavailable(self.name().to_string(), e.to_string()))?
                .text()
                .await
                .map_err(|e| {
                    IntegrationError::Unavailable(self.name().to_string(), e.to_string())
                })?;
            parse_open_meteo(self.name(), &body)
        })
    }
}

/// Fournisseur statique embarqué (démos et tests hors réseau).
pub struct StaticWeatherProvider;

impl WeatherProvider for StaticWeatherProvider {
    fn name(&self) -> &'static str {
        "static"
    }

    fn current(&self) -> BoxFuture<'_, Result<WeatherReport, IntegrationError>> {
        Box::pin(async move {
            Ok(WeatherReport {
                provider: self.name().to_string(),
                observed_at: "static".to_string(),
                temperature_c: 21.5,
                feels_like_c: 20.8,
                humidity_percent: 55.0,
                wind_speed_kmh: 12.0,
                precipitation_mm: 0.0,
                weather_code: 2,
                summary: wmo_summary(2).to_string(),
            })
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
    }

    #[test]
    fn wmo_summary_couvre_les_codes() {
        assert_eq!(wmo_summary(0), "ciel dégagé");
        assert_eq!(wmo_summary(95), "orage");
        assert_eq!(wmo_summary(9999), "inconnu");
    }

    #[tokio::test]
    async fn static_provider_retourne_un_rapport() {
        let report = StaticWeatherProvider.current().await.expect("rapport");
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
