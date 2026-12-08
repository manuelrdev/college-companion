use super::{Theme, ThemeColors};
use crate::error::{AppError, Result};
use futures_util::StreamExt;
use regex::Regex;
use reqwest::{redirect::Policy, Url};
use scraper::{Html, Selector};
use std::{
    io::Cursor,
    net::{IpAddr, SocketAddr},
    time::Duration,
};

fn failed(message: &str) -> AppError {
    AppError::new("school_palette", message)
}
pub fn public_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let o = ip.octets();
            !(o[0] == 0
                || o[0] == 10
                || o[0] == 127
                || o[0] >= 224
                || o[..2] == [169, 254]
                || o[..2] == [192, 168]
                || (o[0] == 172 && (16..=31).contains(&o[1]))
                || (o[0] == 100 && (64..=127).contains(&o[1]))
                || (o[0] == 192 && o[1] == 0)
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19 || o[1] == 51))
                || (o[0] == 203 && o[1] == 0 && o[2] == 113))
        }
        IpAddr::V6(ip) => ip
            .to_ipv4_mapped()
            .map(|v| public_address(v.into()))
            .unwrap_or_else(|| {
                let o = ip.octets();
                o[0] & 0xe0 == 0x20 && !(o[..4] == [0x20, 0x01, 0x0d, 0xb8])
            }),
    }
}
fn check_url(url: &Url) -> Result<()> {
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port_or_known_default() != Some(443)
    {
        return Err(failed(
            "Use a public HTTPS school website without credentials or a custom port.",
        ));
    }
    Ok(())
}
async fn fetch(mut url: Url, max: usize, budget: &mut usize) -> Result<(Url, Vec<u8>)> {
    for _ in 0..4 {
        if *budget == 0 {
            return Err(failed("The school page needs too many resources. Try its main home page or choose colors manually."));
        }
        *budget -= 1;
        check_url(&url)?;
        let host = url.host_str().unwrap().to_string();
        let addresses: Vec<SocketAddr> = tokio::time::timeout(
            Duration::from_secs(3),
            tokio::net::lookup_host((host.as_str(), 443)),
        )
        .await
        .map_err(|_| failed("The school website could not be resolved."))?
        .map_err(|_| failed("The school website could not be resolved."))?
        .collect();
        if addresses.is_empty() || addresses.iter().any(|a| !public_address(a.ip())) {
            return Err(failed("Only public school websites can be used. Local and private network addresses are blocked."));
        }
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .resolve_to_addrs(&host, &addresses)
            .timeout(Duration::from_secs(10))
            .user_agent("CollegeCompanion-SchoolColors/1.0")
            .build()
            .map_err(|_| failed("Website access could not start."))?;
        let response = client.get(url.clone()).send().await.map_err(|_| {
            failed("This school website could not be reached. You can choose colors manually.")
        })?;
        if response.status().is_redirection() {
            let target = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| failed("The school website returned an invalid redirect."))?;
            url = url
                .join(target)
                .map_err(|_| failed("The school website returned an invalid redirect."))?;
            continue;
        }
        if !response.status().is_success() {
            return Err(failed("This website blocks automated access. Choose its home page or enter colors manually."));
        }
        if response.content_length().is_some_and(|n| n > max as u64) {
            return Err(failed(
                "A school website resource is too large. Choose colors manually.",
            ));
        }
        let mut bytes = vec![];
        let mut stream = response.bytes_stream();
        while let Some(part) = stream.next().await {
            let part =
                part.map_err(|_| failed("A website resource did not finish downloading."))?;
            if bytes.len() + part.len() > max {
                return Err(failed("A website resource is too large."));
            }
            bytes.extend_from_slice(&part);
        }
        return Ok((url, bytes));
    }
    Err(failed("The school website redirects too many times. Choose its home page or enter colors manually."))
}
fn parse_color(text: &str) -> Option<String> {
    let text = text.trim();
    let hex = Regex::new(r"(?i)^#([0-9a-f]{6}|[0-9a-f]{3})(?:$|[^0-9a-f])").unwrap();
    if let Some(c) = hex.captures(text) {
        let value = &c[1];
        return Some(if value.len() == 3 {
            format!(
                "#{}{}{}{}{}{}",
                &value[0..1],
                &value[0..1],
                &value[1..2],
                &value[1..2],
                &value[2..3],
                &value[2..3]
            )
        } else {
            format!("#{value}").to_lowercase()
        });
    }
    if text.starts_with("rgb") {
        let numbers = Regex::new(r"[0-9.]+")
            .unwrap()
            .find_iter(text)
            .take(3)
            .filter_map(|m| m.as_str().parse::<f64>().ok())
            .collect::<Vec<_>>();
        if numbers.len() == 3 {
            return Some(format!(
                "#{:02x}{:02x}{:02x}",
                numbers[0].clamp(0., 255.) as u8,
                numbers[1].clamp(0., 255.) as u8,
                numbers[2].clamp(0., 255.) as u8
            ));
        }
    }
    None
}
fn css_colors(css: &str) -> Vec<String> {
    let mut result = vec![];
    let vars = Regex::new(
        r"(?i)--[a-z0-9_-]*(?:primary|brand|school|accent|secondary)[a-z0-9_-]*\s*:\s*([^;}]+)",
    )
    .unwrap();
    for captures in vars.captures_iter(css).take(80) {
        if let Some(c) = parse_color(&captures[1]) {
            result.push(c);
        }
    }
    let blocks = Regex::new(r"(?is)(?:header|nav|button)[^{}]*\{([^}]{1,4000})\}").unwrap();
    let colors = Regex::new(r"(?i)(?:background(?:-color)?|color)\s*:\s*([^;}]+)").unwrap();
    for block in blocks.captures_iter(css).take(20) {
        for c in colors.captures_iter(&block[1]).take(8) {
            if let Some(c) = parse_color(&c[1]) {
                result.push(c);
            }
        }
    }
    result
}
fn icon_colors(data: &[u8]) -> Vec<String> {
    let Ok(reader) = image::ImageReader::new(Cursor::new(data)).with_guessed_format() else {
        return vec![];
    };
    let Ok((width, height)) = reader.into_dimensions() else {
        return vec![];
    };
    if width > 2048 || height > 2048 {
        return vec![];
    }
    let Ok(reader) = image::ImageReader::new(Cursor::new(data)).with_guessed_format() else {
        return vec![];
    };
    let Ok(image) = reader.decode() else {
        return vec![];
    };
    let image = image.thumbnail(64, 64).to_rgba8();
    let mut buckets = std::collections::BTreeMap::<[u8; 3], u32>::new();
    for pixel in image.pixels() {
        let [r, g, b, a] = pixel.0;
        if a < 200 || r.max(g).max(b) - r.min(g).min(b) < 25 {
            continue;
        }
        *buckets
            .entry([r / 24 * 24, g / 24 * 24, b / 24 * 24])
            .or_default() += 1;
    }
    let mut buckets = buckets.into_iter().collect::<Vec<_>>();
    buckets.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    buckets
        .into_iter()
        .take(3)
        .map(|(c, _)| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
        .collect()
}
pub async fn extract(value: String) -> Result<Theme> {
    if value.len() > 2048 {
        return Err(failed("The school URL is too long."));
    }
    let url = Url::parse(value.trim())
        .map_err(|_| failed("Enter the school website as an HTTPS URL."))?;
    let mut budget = 12;
    let (url, bytes) = fetch(url, 2_000_000, &mut budget).await?;
    // Scraper trees are not Send: collect only bounded owned resource references before awaiting.
    let (mut candidates, manifest, styles, icons) = {
        let document = Html::parse_document(&String::from_utf8_lossy(&bytes));
        let meta = Selector::parse("meta[name=theme-color]").unwrap();
        let links = Selector::parse("link[href]").unwrap();
        let mut candidates = vec![];
        for el in document.select(&meta).take(4) {
            if let Some(c) = el.value().attr("content").and_then(parse_color) {
                candidates.push(c);
            }
        }
        let mut manifest = None;
        let mut styles = vec![];
        let mut icons = vec![];
        for el in document.select(&links).take(100) {
            let rel = el.value().attr("rel").unwrap_or("").to_lowercase();
            let href = el.value().attr("href").unwrap_or("");
            if rel.split_whitespace().any(|r| r == "manifest") {
                manifest = Some(href.to_string());
            }
            if rel.split_whitespace().any(|r| r == "stylesheet") && styles.len() < 4 {
                styles.push(href.to_string());
            }
            if (rel.contains("icon")) && icons.len() < 2 {
                icons.push(href.to_string());
            }
        }
        let style = Selector::parse("style").unwrap();
        for el in document.select(&style).take(4) {
            let css = el.text().collect::<String>();
            if css.len() < 500_000 {
                candidates.extend(css_colors(&css));
            }
        }
        (candidates, manifest, styles, icons)
    };
    let mut confidence = if candidates.is_empty() {
        "medium"
    } else {
        "high"
    };
    if let Some(path) = manifest {
        if let Ok(target) = url.join(&path) {
            if let Ok((_, data)) = fetch(target, 100_000, &mut budget).await {
                if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&data) {
                    for key in ["theme_color", "background_color"] {
                        if let Some(c) =
                            json.get(key).and_then(|v| v.as_str()).and_then(parse_color)
                        {
                            candidates.push(c);
                        }
                    }
                }
            }
        }
    }
    for path in styles {
        if let Ok(target) = url.join(&path) {
            if let Ok((_, data)) = fetch(target, 500_000, &mut budget).await {
                candidates.extend(css_colors(&String::from_utf8_lossy(&data)));
            }
        }
    }
    if candidates.len() < 2 {
        confidence = "low";
        for path in icons {
            if let Ok(target) = url.join(&path) {
                if let Ok((_, data)) = fetch(target, 2_000_000, &mut budget).await {
                    candidates.extend(icon_colors(&data));
                }
            }
        }
    }
    candidates.dedup();
    school_theme(&candidates, url.to_string(), confidence)
}
fn school_theme(candidates: &[String], url: String, confidence: &str) -> Result<Theme> {
    // A white browser toolbar is a surface, not the school's primary brand color.
    // Published brand values take precedence over generic framework variables.
    // Source: https://www.pittstate.edu/office/university-marketing/psu-brand-guide-online-revised-jan24.pdf
    let verified = Url::parse(&url).ok().and_then(|url| {
        url.host_str()
            .filter(|host| *host == "pittstate.edu" || host.ends_with(".pittstate.edu"))
            .map(|_| ("#cc0c2f", "#fcd116"))
    });
    let primary = verified
        .map(|brand| brand.0.to_string())
        .or_else(|| {
            candidates
                .iter()
                .find(|color| {
                    super::rgb(color).is_ok_and(|rgb| {
                        let min = rgb.iter().copied().fold(f64::INFINITY, f64::min);
                        let max = rgb.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                        max - min >= 0.15
                    })
                })
                .or_else(|| candidates.first())
                .cloned()
        })
        .ok_or_else(|| {
            failed(
            "No reliable school colors were found. Choose primary and secondary swatches manually.",
        )
        })?;
    let p = super::rgb(&primary)?;
    let secondary = verified
        .map(|brand| brand.1.to_string())
        .or_else(|| {
            candidates
                .iter()
                .find(|c| {
                    super::rgb(c).is_ok_and(|c| {
                        let min = c.iter().copied().fold(f64::INFINITY, f64::min);
                        let max = c.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                        max - min >= 0.18
                            && c.iter().zip(p).map(|(a, b)| (a - b).abs()).sum::<f64>() > 0.6
                    })
                })
                .cloned()
        })
        .unwrap_or_else(|| primary.clone());
    Ok(Theme {
        id: "school".into(),
        name: "School colors".into(),
        preferred_mode: "light".into(),
        colors: ThemeColors {
            primary: primary.clone(),
            secondary: secondary.clone(),
            canvas: "#ffffff".into(),
            surface: "#ffffff".into(),
            graph_glow: primary.clone(),
            sidebar: Some(primary),
            action: Some(secondary),
        },
        source_url: Some(url),
        confidence: Some(
            if verified.is_some() {
                "high"
            } else {
                confidence
            }
            .into(),
        ),
    })
}
pub fn apply(context: &crate::workspace::Context, theme: Theme) -> Result<super::Appearance> {
    theme.validate()?;
    if theme.id != "school" {
        return Err(failed("Use the school theme preview."));
    }
    if let Some(url) = &theme.source_url {
        check_url(&Url::parse(url).map_err(|_| failed("The school URL is invalid."))?)?;
    }
    let mut settings = context.settings()?;
    settings.school_theme = Some(serde_json::to_value(&theme)?);
    context.save_settings(&settings)?;
    let mut profile: crate::records::Profile = crate::storage::read_json_versions(
        &crate::storage::safe_join(&context.root, "profile.json")?,
        &[1, 2],
    )?;
    let expected = profile.revision_id;
    profile.school_website_url = theme.source_url.clone();
    profile.revision_id = uuid::Uuid::new_v4();
    profile.parent_revision_ids = vec![expected];
    profile.schema_version = 2;
    profile.updated_at = chrono::Utc::now();
    profile.writer_device_id = context.device;
    crate::storage::write_revision(&context.root, "profile.json", &profile, Some(expected))?;
    super::apply(context, "school", &theme.preferred_mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn school_palette_uses_white_surfaces_and_chromatic_brand_color() {
        let theme = school_theme(
            &["#ffffff".into(), "#c20000".into(), "#c1c3ce".into()],
            "https://www.example.edu/".into(),
            "high",
        )
        .unwrap();
        assert_eq!(theme.preferred_mode, "light");
        assert_eq!(theme.colors.primary, "#c20000");
        assert_eq!(theme.colors.canvas, "#ffffff");
        let light = super::super::tokens(&theme, "light").unwrap();
        for background in ["--bg-canvas", "--bg-surface", "--bg-elevated"] {
            assert!(super::super::luminance(super::super::rgb(&light[background]).unwrap()) > 0.8);
            assert!(
                super::super::contrast(&light["--text-primary"], &light[background]).unwrap()
                    >= 4.5
            );
            assert!(
                super::super::contrast(&light["--accent-primary"], &light[background]).unwrap()
                    >= 4.5
            );
        }
        assert_eq!(light["--bg-sidebar"], "#c20000");
        assert!(
            super::super::contrast(&light["--sidebar-text"], &light["--bg-sidebar"]).unwrap()
                >= 4.5
        );
    }
    #[test]
    fn pitt_state_uses_published_crimson_and_gold_instead_of_framework_gray() {
        let theme = school_theme(
            &["#c20000".into(), "#c1c3ce".into()],
            "https://www.pittstate.edu/index.html".into(),
            "medium",
        )
        .unwrap();
        assert_eq!(theme.colors.primary, "#cc0c2f");
        assert_eq!(theme.colors.sidebar.as_deref(), Some("#cc0c2f"));
        assert_eq!(theme.colors.action.as_deref(), Some("#fcd116"));
        assert_eq!(theme.colors.canvas, "#ffffff");
        let other = school_theme(
            &["#123456".into(), "#00cc66".into()],
            "https://pittstate.edu.example.com/".into(),
            "medium",
        )
        .unwrap();
        assert_eq!(other.colors.primary, "#123456");
        assert_eq!(other.colors.action.as_deref(), Some("#00cc66"));
    }
    #[test]
    fn rejects_private_and_mapped_addresses_and_parses_brand_styles() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "169.254.169.254",
            "100.64.0.1",
            "::1",
            "::ffff:192.168.1.1",
            "fe80::1",
            "fc00::1",
        ] {
            assert!(!public_address(ip.parse().unwrap()));
        }
        assert!(public_address("8.8.8.8".parse().unwrap()));
        assert_eq!(
            css_colors(":root{--school-primary:#abc;--secondary:rgb(10, 20, 30);}"),
            vec!["#aabbcc", "#0a141e"]
        );
    }
}
