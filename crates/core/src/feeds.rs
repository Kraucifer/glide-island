//! Parsers for the few things that come from the network, and for Steam's own files.
use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Town {
    pub name: String,
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}

/// Open-Meteo's geocoding answer: every town of that name, so the user can pick.
pub fn towns(json: &str) -> Vec<Town> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let region = [s(t, "admin1"), s(t, "country")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
            Some(Town { name: s(t, "name"), region, lat: t["latitude"].as_f64()?, lon: t["longitude"].as_f64()? })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

pub fn sky(code: i64) -> Sky {
    match code {
        0 | 1 => Sky::Clear,
        2 => Sky::Partly,
        45 | 48 => Sky::Fog,
        51..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95.. => Sky::Storm,
        _ => Sky::Cloudy,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub temp: f32,
    pub feels: f32,
    pub wind: f32,
    pub humidity: f32,
    pub sky: Sky,
    pub day: bool,
    /// Local hour, temperature, sky, chance of rain.
    pub hours: Vec<(u8, f32, Sky, f32)>,
    /// Date, low, high, sky.
    pub days: Vec<(Date, f32, f32, Sky)>,
    /// For each of these days: the chance of rain in percent, and how much of it in millimetres.
    pub rain: Vec<(f32, f32)>,
    /// What only a large panel has room for.
    pub more: Option<More>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct More {
    pub gusts: f32,
    /// Where the wind comes from, in degrees from the north.
    pub from: f32,
    /// Of the air at the height of the town, and as if it were at the sea, in hectopascals.
    pub pressure: f32,
    pub sea: f32,
    pub clouds: f32,
    pub dew: f32,
    /// How far one can see, in metres.
    pub sight: f32,
    /// The highest of today.
    pub uv: f32,
    /// Minutes after midnight; the same where the sun does not rise or set today.
    pub sunrise: u16,
    pub sunset: u16,
}
impl More {
    /// 0 low, 1 moderate, 2 high, 3 very high.
    pub fn uv_level(&self) -> usize {
        [3.0, 6.0, 8.0].iter().take_while(|m| self.uv.round() >= **m).count()
    }
    /// The way the wind blows, as an arrow on a map.
    pub fn arrow(&self) -> char {
        ['\u{2193}', '\u{2199}', '\u{2190}', '\u{2196}', '\u{2191}', '\u{2197}', '\u{2192}', '\u{2198}'][(self.from.rem_euclid(360.0) / 45.0).round() as usize % 8]
    }
}

pub fn weather(json: &str) -> Option<Weather> {
    let v: Value = serde_json::from_str(json).ok()?;
    let c = v.get("current")?;
    let f = |x: &Value| x.as_f64().unwrap_or(0.0) as f32;
    let now = c["time"].as_str()?;
    let h = &v["hourly"];
    let hours = h["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter(|(_, t)| t.as_str().is_some_and(|t| t >= now.get(..13).unwrap_or(now)))
        .take(24)
        .filter_map(|(i, t)| Some((t.as_str()?.get(11..13)?.parse().ok()?, f(&h["temperature_2m"][i]), sky(h["weather_code"][i].as_i64()?), f(&h["precipitation_probability"][i]))))
        .collect();
    let d = &v["daily"];
    let minutes = |x: &Value| {
        let (h, m) = x.as_str()?.get(11..16)?.split_once(':')?;
        Some(h.parse::<u16>().ok()? * 60 + m.parse::<u16>().ok()?)
    };
    let more = c["surface_pressure"].as_f64().map(|p| More {
        gusts: f(&c["wind_gusts_10m"]),
        from: f(&c["wind_direction_10m"]),
        pressure: p as f32,
        sea: f(&c["pressure_msl"]),
        clouds: f(&c["cloud_cover"]),
        dew: f(&c["dew_point_2m"]),
        sight: f(&c["visibility"]),
        uv: f(&d["uv_index_max"][0]),
        sunrise: minutes(&d["sunrise"][0]).unwrap_or(0),
        sunset: minutes(&d["sunset"][0]).unwrap_or(0),
    });
    let days = d["time"].as_array()?.iter().enumerate().filter_map(|(i, t)| {
        let day = (Date::parse(t.as_str()?)?, f(&d["temperature_2m_min"][i]), f(&d["temperature_2m_max"][i]), sky(d["weather_code"][i].as_i64()?));
        Some((day, (f(&d["precipitation_probability_max"][i]), f(&d["precipitation_sum"][i]))))
    });
    let (days, rain) = days.unzip();
    Some(Weather {
        temp: f(&c["temperature_2m"]),
        feels: f(&c["apparent_temperature"]),
        wind: f(&c["wind_speed_10m"]),
        humidity: f(&c["relative_humidity_2m"]),
        sky: sky(c["weather_code"].as_i64()?),
        day: c["is_day"].as_i64() != Some(0),
        hours,
        days,
        rain,
        more,
    })
}

/// How clean the air is, as IQAir has it for the city nearest to the town.
#[derive(Clone, Debug, PartialEq)]
pub struct Air {
    /// The index of the US, 0 to 500.
    pub aqi: u32,
    /// What there is the most of: `PM2.5`, `O₃`; empty when unknown.
    pub main: &'static str,
    pub city: String,
    /// When it was measured, in UTC seconds.
    pub at: i64,
}
/// What is in the air around the town, as the model of Open-Meteo has it, in micrograms per cubic metre.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AirMore {
    /// PM2.5, PM10, ozone, nitrogen dioxide, sulphur dioxide and carbon monoxide; none where the model has no number.
    pub parts: [Option<f32>; 6],
    /// The index of the US over the last 24 hours, on average.
    pub day: Option<u32>,
}
impl AirMore {
    pub const NAMES: [&str; 6] = ["PM2.5", "PM10", "O\u{2083}", "NO\u{2082}", "SO\u{2082}", "CO"];
    /// What the WHO advises to stay under within a day, or within 8 hours for ozone (2021).
    pub const NORMS: [f32; 6] = [15.0, 45.0, 100.0, 25.0, 40.0, 4000.0];
}
pub fn air_more(json: &str) -> Option<AirMore> {
    let v: Value = serde_json::from_str(json).ok()?;
    let now = &v["current"];
    let parts = ["pm2_5", "pm10", "ozone", "nitrogen_dioxide", "sulphur_dioxide", "carbon_monoxide"].map(|k| now[k].as_f64().map(|n| n as f32).filter(|n| n.is_finite() && *n >= 0.0));
    // The hours come in the time of the town, and so does the one that is now.
    let (hours, index) = (v["hourly"]["time"].as_array()?, v["hourly"]["us_aqi"].as_array()?);
    let until = hours.iter().position(|h| h.as_str().is_some() && h.as_str() == now["time"].as_str()).map_or(0, |n| n + 1).min(index.len());
    let last: Vec<f64> = index[until.saturating_sub(24)..until].iter().filter_map(Value::as_f64).collect();
    let day = (last.len() >= 12).then(|| (last.iter().sum::<f64>() / last.len() as f64).round() as u32);
    (day.is_some() || parts.iter().any(Option::is_some)).then_some(AirMore { parts, day })
}
/// Why there is nothing to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirTrouble {
    /// The key is wrong, or has run out.
    Key,
    /// Asked more often than the plan allows.
    Often,
    /// No network, or an answer that makes no sense.
    Silent,
}
impl AirTrouble {
    pub fn of(http: Option<u16>) -> Self {
        match http {
            Some(401 | 403) => Self::Key,
            Some(429) => Self::Often,
            _ => Self::Silent,
        }
    }
}
impl Air {
    /// 0 good, 1 moderate, 2 bad for some, 3 bad, 4 very bad, 5 dangerous.
    pub fn level(&self) -> usize {
        [50, 100, 150, 200, 300].iter().take_while(|m| self.aqi > **m).count()
    }
}
/// A key of IQAir in what was copied: groups of 8, 4, 4, 4 and 12 hexadecimal digits and nothing else.
pub fn air_key(copied: &str) -> Option<String> {
    let t = copied.trim();
    let hex = |p: &str| p.bytes().all(|b| b.is_ascii_hexdigit());
    (t.split('-').map(str::len).eq([8, 4, 4, 4, 12]) && t.split('-').all(hex)).then(|| t.to_string())
}
pub fn air(json: &str) -> Option<Air> {
    let v: Value = serde_json::from_str(json).ok()?;
    if v["status"].as_str() != Some("success") {
        return None;
    }
    let d = &v["data"];
    let p = &d["current"]["pollution"];
    let ts = p["ts"].as_str()?;
    let n = |r: std::ops::Range<usize>| ts.get(r).and_then(|s| s.parse::<i64>().ok());
    let main = match p["mainus"].as_str().unwrap_or("") {
        "p2" => "PM2.5",
        "p1" => "PM10",
        "o3" => "O\u{2083}",
        "n2" => "NO\u{2082}",
        "s2" => "SO\u{2082}",
        "co" => "CO",
        _ => "",
    };
    Some(Air { aqi: p["aqius"].as_u64()?.min(999) as u32, main, city: d["city"].as_str().unwrap_or("").into(), at: Date::parse(ts.get(..10)?)?.at(n(11..13)? * 60 + n(14..16)?) })
}

/// The public contributions calendar of a GitHub profile: `(date, level 0-4, count)`, oldest first.
pub fn contributions(html: &str) -> Vec<(Date, u8, u32)> {
    let attr = |tag: &str, k: &str| -> Option<String> {
        let s = tag.find(&format!("{k}=\""))? + k.len() + 2;
        Some(tag[s..].split('"').next()?.to_string())
    };
    let mut counts = std::collections::HashMap::new();
    for t in html.split("<tool-tip").skip(1) {
        let (Some(id), Some(text)) = (attr(t.split('>').next().unwrap_or(""), "for"), t.split('>').nth(1)) else { continue };
        let n = text.trim_start().split(' ').next().unwrap_or("").replace(',', "").parse::<u32>().unwrap_or(0);
        counts.insert(id, n);
    }
    let mut out: Vec<_> = html
        .split("<td")
        .skip(1)
        .filter_map(|t| {
            let tag = t.split('>').next()?;
            let date = Date::parse(&attr(tag, "data-date")?)?;
            let n = attr(tag, "id").and_then(|id| counts.get(&id).copied()).unwrap_or(0);
            Some((date, attr(tag, "data-level")?.parse().ok()?, n))
        })
        .collect();
    out.sort();
    out
}

/// From what Steam keeps for a user: when each game was played last, and for how many minutes in all.
pub fn playtimes(text: &str) -> std::collections::HashMap<String, (i64, u32)> {
    let mut out = std::collections::HashMap::new();
    let mut path: Vec<String> = vec![];
    let mut name = String::new();
    for l in text.lines().map(str::trim) {
        match l {
            "{" => path.push(std::mem::take(&mut name)),
            "}" => drop(path.pop()),
            _ => {
                let mut q = l.split('"').skip(1).step_by(2);
                let (Some(k), v) = (q.next(), q.next()) else { continue };
                let Some(v) = v else {
                    name = k.to_ascii_lowercase();
                    continue;
                };
                // …/software/valve/steam/apps/<number>
                let [.., steam, apps, app] = path.as_slice() else { continue };
                if steam != "steam" || apps != "apps" {
                    continue;
                }
                let e: &mut (i64, u32) = out.entry(app.clone()).or_default();
                match k.to_ascii_lowercase().as_str() {
                    "lastplayed" => e.0 = v.parse().unwrap_or(0),
                    "playtime" => e.1 = v.parse().unwrap_or(0),
                    _ => {}
                }
            }
        }
    }
    out
}

/// A game of Epic, as its launcher describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Epic {
    pub name: String,
    /// What starts it through the launcher.
    pub link: String,
    pub place: String,
    pub exe: String,
    pub size: u64,
    pub ready: bool,
}
pub fn epic(json: &str) -> Option<Epic> {
    let j: serde_json::Value = serde_json::from_str(json).ok()?;
    let get = |k: &str| j[k].as_str().unwrap_or("").to_string();
    // Additions and tools of the makers have manifests too.
    if j["AppCategories"].as_array().is_some_and(|a| !a.iter().any(|c| c == "games")) || !get("MainGameAppName").is_empty() && get("MainGameAppName") != get("AppName") {
        return None;
    }
    let link = format!("com.epicgames.launcher://apps/{}%3A{}%3A{}?action=launch&silent=true", get("CatalogNamespace"), get("CatalogItemId"), get("AppName"));
    Some(Epic {
        name: Some(get("DisplayName")).filter(|n| !n.is_empty())?,
        link: (!get("AppName").is_empty()).then_some(link)?,
        place: get("InstallLocation"),
        exe: get("LaunchExecutable"),
        size: j["InstallSize"].as_u64().unwrap_or(0),
        ready: !j["bIsIncompleteInstall"].as_bool().unwrap_or(false),
    })
}
/// The value of an attribute of the first such tag in an XML file.
pub fn attr(xml: &str, tag: &str, name: &str) -> Option<String> {
    let mut rest = xml;
    while let Some(i) = rest.find(&format!("<{tag}")) {
        rest = &rest[i + 1 + tag.len()..];
        if !rest.starts_with(|c: char| c.is_whitespace()) {
            continue;
        }
        let inner = &rest[..rest.find('>')?];
        let at = inner.match_indices(name).find(|(i, _)| inner[..*i].ends_with(char::is_whitespace) && inner[i + name.len()..].trim_start().starts_with('='));
        if let Some((i, _)) = at {
            let v = inner[i + name.len()..].trim_start()[1..].trim_start();
            let q = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            return v[1..].split(q).next().map(|v| v.replace("&amp;", "&").replace("&apos;", "'").replace("&quot;", "\""));
        }
    }
    None
}
/// The text of the first such tag in an XML file.
pub fn inside(xml: &str, tag: &str) -> Option<String> {
    let from = &xml[xml.find(&format!("<{tag}>"))? + tag.len() + 2..];
    Some(from[..from.find('<')?].trim().to_string()).filter(|t| !t.is_empty())
}

/// `"key" "value"` pairs anywhere in a Valve KeyValues file.
pub fn vdf<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    text.lines()
        .filter_map(|l| {
            let mut q = l.split('"');
            q.next()?;
            let k = q.next()?;
            q.next()?;
            let v = q.next()?;
            k.eq_ignore_ascii_case(key).then_some(v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_key_is_told_from_other_text() {
        let k = "0a1b2c3d-1111-4222-8333-0123456789ab";
        assert_eq!(air_key(&format!(" {k}\r\n")).as_deref(), Some(k));
        for no in ["", "hello", "0a1b2c3d-1111-4222-8333-0123456789a", "0a1b2c3d-1111-4222-8333-0123456789ag", "0a1b2c3d111142228333-0123456789ab", &format!("key {k}")] {
            assert_eq!(air_key(no), None, "{no}");
        }
    }
    #[test]
    fn picks_a_london() {
        let t = towns(
            r#"{"results":[{"name":"London","admin1":"England","country":"United Kingdom","latitude":51.5,"longitude":-0.1},{"name":"London","admin1":"Ontario","country":"Canada","latitude":42.9,"longitude":-81.2}]}"#,
        );
        assert_eq!(t[1].region, "Ontario, Canada");
        assert!(towns("{}").is_empty() && towns("x").is_empty());
    }
    #[test]
    fn reads_what_is_in_the_air() {
        let hours: Vec<String> = (0..48).map(|h| format!("\"2026-12-{}T{:02}:00\"", 29 + h / 24, h % 24)).collect();
        // Until now 10 in the hours before the last day, then 40; what is still to come does not count.
        let index: Vec<String> = (0..48)
            .map(|h| {
                if h < 17 {
                    "10"
                } else if h <= 40 {
                    "40"
                } else {
                    "300"
                }
                .to_string()
            })
            .collect();
        let json = format!(
            r#"{{"current":{{"time":"2026-12-30T16:00","pm2_5":4.0,"pm10":5.9,"ozone":52,"nitrogen_dioxide":14.2,"sulphur_dioxide":null}},"hourly":{{"time":[{}],"us_aqi":[{}]}}}}"#,
            hours.join(","),
            index.join(",")
        );
        let a = air_more(&json).unwrap();
        assert_eq!((a.parts, a.day), ([Some(4.0), Some(5.9), Some(52.0), Some(14.2), None, None], Some(40)));
        assert!(air_more("{}").is_none() && air_more("<html>").is_none());
    }
    #[test]
    fn reads_the_air() {
        let a = air(r#"{"status":"success","data":{"city":"Port Harcourt","state":"Rivers","country":"Nigeria","current":{"pollution":{"ts":"2026-12-24T03:30:00.000Z","aqius":151,"mainus":"p2","aqicn":76,"maincn":"p2"},"weather":{"tp":26}}}}"#).unwrap();
        assert_eq!((a.aqi, a.main, a.city.as_str(), a.level()), (151, "PM2.5", "Port Harcourt", 3));
        assert_eq!(a.at, Date::parse("2026-12-24").unwrap().at(210));
        let level = |aqi| Air { aqi, ..a.clone() }.level();
        assert_eq!([0, 50, 51, 100, 101, 200, 201, 300, 301, 500].map(level), [0, 0, 1, 1, 2, 3, 4, 4, 5, 5]);
        assert!(air(r#"{"status":"fail","data":{"message":"Forbidden"}}"#).is_none() && air("x").is_none());
        assert_eq!([Some(403), Some(429), Some(500), None].map(AirTrouble::of), [AirTrouble::Key, AirTrouble::Often, AirTrouble::Silent, AirTrouble::Silent]);
    }
    #[test]
    fn reads_weather() {
        let w = weather(
            r#"{"current":{"time":"2026-12-24T11:15","temperature_2m":5.1,"apparent_temperature":2.0,"wind_speed_10m":9,"relative_humidity_2m":80,"weather_code":61,"is_day":1},
          "hourly":{"time":["2026-12-24T10:00","2026-12-24T11:00","2026-12-24T12:00"],"temperature_2m":[4,5,6],"weather_code":[3,61,0],"precipitation_probability":[1,2,3]},
          "daily":{"time":["2026-12-24"],"temperature_2m_min":[1],"temperature_2m_max":[7],"weather_code":[95]}}"#,
        )
        .unwrap();
        assert_eq!((w.sky, w.hours.len(), w.hours[0].0, w.days[0].3), (Sky::Rain, 2, 11, Sky::Storm));
        assert!(weather("{}").is_none());
        assert!(w.more.is_none());
        let w = weather(
            r#"{"current":{"time":"2026-12-24T11:15","temperature_2m":5.1,"weather_code":61,"surface_pressure":988.0,"pressure_msl":1019.7,"wind_gusts_10m":14.4,"wind_direction_10m":286,"dew_point_2m":2.8,"visibility":23260.0,"cloud_cover":70},
            "hourly":{"time":[]},"daily":{"time":["2026-12-24"],"weather_code":[61],"temperature_2m_max":[7],"temperature_2m_min":[1],"sunrise":["2026-12-24T07:58"],"sunset":["2026-12-24T16:04"],"uv_index_max":[6.2],"precipitation_sum":[2.4],"precipitation_probability_max":[40]}}"#,
        )
        .unwrap();
        let m = w.more.unwrap();
        assert_eq!((m.sunrise, m.sunset, m.uv_level(), m.arrow()), (478, 964, 2, '\u{2192}'));
        assert_eq!((w.rain, m.pressure, m.sight), (vec![(40.0, 2.4)], 988.0, 23260.0));
        assert_eq!((More { from: 350.0, ..m }.arrow(), More { from: 90.0, ..m }.arrow()), ('\u{2193}', '\u{2190}'));
    }
    #[test]
    fn reads_contributions() {
        let h = r#"<td data-date="2026-12-24" id="d-0-1" data-level="3" role="x"></td><td data-date="2026-12-23" id="d-0-0" data-level="0"></td>
          <tool-tip id="t1" for="d-0-1" x>13 contributions on December 24th.</tool-tip><tool-tip for="d-0-0">No contributions on December 23rd.</tool-tip>"#;
        assert_eq!(contributions(h), [(Date::new(2026, 12, 23), 0, 0), (Date::new(2026, 12, 24), 3, 13)]);
    }
    #[test]
    fn reads_games_of_other_launchers() {
        let j = r#"{"DisplayName":"Alan Wake","AppName":"Heron","CatalogNamespace":"n","CatalogItemId":"i","MainGameAppName":"Heron","AppCategories":["public","games"],"InstallLocation":"D:\\Epic\\AW","LaunchExecutable":"AW.exe","InstallSize":7,"bIsIncompleteInstall":false}"#;
        let e = epic(j).unwrap();
        assert_eq!((e.name.as_str(), e.place.as_str(), e.size, e.ready), ("Alan Wake", r"D:\Epic\AW", 7, true));
        assert_eq!(e.link, "com.epicgames.launcher://apps/n%3Ai%3AHeron?action=launch&silent=true");
        assert_eq!(epic(&j.replace(r#""MainGameAppName":"Heron""#, r#""MainGameAppName":"Other""#)), None);
        assert_eq!(epic(&j.replace("games", "engines")), None);
        assert_eq!(epic("{}"), None);
        let x = r#"<Game><IdentityX Name="no"/><Identity Name="Mojang.Mine" Publisher="CN=1"/><ExecutableList><Executable Name="M.exe"
            Id = 'Game'/></ExecutableList><ShellVisuals DefaultDisplayName="Tom &amp; Co"/><contentID> 105 </contentID></Game>"#;
        assert_eq!(attr(x, "Identity", "Name").as_deref(), Some("Mojang.Mine"));
        assert_eq!(attr(x, "Executable", "Id").as_deref(), Some("Game"));
        assert_eq!(attr(x, "ShellVisuals", "DefaultDisplayName").as_deref(), Some("Tom & Co"));
        assert_eq!((attr(x, "Identity", "Id"), attr("<Identity Name=", "Identity", "Name")), (None, None));
        assert_eq!((inside(x, "contentID").as_deref(), inside(x, "other")), (Some("105"), None));
    }
    #[test]
    fn reads_the_hours_of_steam() {
        let t = r#""UserLocalConfigStore"
        {
            "Software"
            {
                "Valve"
                {
                    "Steam"
                    {
                        "apps"
                        {
                            "500"
                            {
                                "LastPlayed"		"17"
                                "playTime"		"120"
                                "cloud"
                                {
                                    "playTime"		"9"
                                }
                            }
                        }
                    }
                }
            }
            "apps"
            {
                "500"
                {
                    "playTime"		"1"
                }
            }
        }"#;
        let p = playtimes(t);
        assert_eq!((p.len(), p["500"]), (1, (17, 120)));
        assert!(playtimes("}\n}\n{\n\"").is_empty());
    }
    #[test]
    fn reads_steam() {
        assert_eq!(vdf("\"AppState\"\n{\n\t\"appid\"\t\t\"322170\"\n\t\"name\"\t\t\"Geometry Dash\"\n}", "name"), ["Geometry Dash"]);
    }
}
