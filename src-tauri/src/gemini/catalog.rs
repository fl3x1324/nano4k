//! Static knowledge about Nano Banana models: supported sizes, aspect ratios and
//! list prices. The live `models.list` result decides *which* models are shown;
//! this table only enriches them. Unknown models get conservative defaults.

use std::collections::BTreeMap;

use serde::Serialize;

use super::types::ApiModel;

pub const DEFAULT_MODEL: &str = "gemini-3-pro-image";

const BASE_RATIOS: &[&str] = &[
    "1:1", "2:3", "3:2", "3:4", "4:3", "4:5", "5:4", "9:16", "16:9", "21:9",
];
const EXTENDED_RATIOS: &[&str] = &[
    "1:1", "2:3", "3:2", "3:4", "4:3", "4:5", "5:4", "9:16", "16:9", "21:9", "1:4", "4:1", "1:8",
    "8:1",
];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    /// Bare id, e.g. `gemini-3-pro-image` (no `models/` prefix).
    pub id: String,
    pub display_name: String,
    pub description: String,
    /// Sizes accepted by `response_format.image_size`. Empty = omit the field.
    pub sizes: Vec<String>,
    pub aspect_ratios: Vec<String>,
    pub max_reference_images: u32,
    /// Whether this entry was confirmed by the live models list.
    pub live: bool,
    /// Known USD list price per output image, keyed by size.
    pub prices: BTreeMap<String, f64>,
}

struct Known {
    id: &'static str,
    name: &'static str,
    sizes: &'static [&'static str],
    ratios: &'static [&'static str],
    max_refs: u32,
    /// (size, usd) per output image.
    prices: &'static [(&'static str, f64)],
}

const KNOWN: &[Known] = &[
    Known {
        id: "gemini-3-pro-image",
        name: "Nano Banana Pro",
        sizes: &["1K", "2K", "4K"],
        ratios: BASE_RATIOS,
        max_refs: 14,
        prices: &[("1K", 0.134), ("2K", 0.134), ("4K", 0.24)],
    },
    Known {
        id: "gemini-nano-banana-3",
        name: "Nano Banana 3",
        sizes: &["1K", "2K", "4K", "8K"],
        ratios: EXTENDED_RATIOS,
        max_refs: 14,
        prices: &[
            ("1K", 0.0336),
            ("2K", 0.0504),
            ("4K", 0.113),
            ("8K", 0.3402),
        ],
    },
    Known {
        id: "gemini-nano-banana-2.1",
        name: "Nano Banana 2.1",
        sizes: &["1K", "2K", "4K"],
        ratios: EXTENDED_RATIOS,
        max_refs: 14,
        prices: &[("1K", 0.0336), ("2K", 0.0504), ("4K", 0.113)],
    },
    Known {
        id: "gemini-3.1-flash-image",
        name: "Nano Banana 2",
        sizes: &["512", "1K", "2K", "4K"],
        ratios: EXTENDED_RATIOS,
        max_refs: 14,
        prices: &[("512", 0.045), ("1K", 0.067), ("2K", 0.101), ("4K", 0.151)],
    },
    Known {
        id: "gemini-3.1-flash-lite-image",
        name: "Nano Banana 2 Lite",
        sizes: &["1K"],
        ratios: BASE_RATIOS,
        max_refs: 14,
        prices: &[("1K", 0.0336)],
    },
    Known {
        id: "gemini-2.5-flash-image",
        name: "Nano Banana (legacy)",
        sizes: &[],
        ratios: BASE_RATIOS,
        max_refs: 3,
        prices: &[("1K", 0.039)],
    },
];

fn strip_prefix(name: &str) -> &str {
    name.strip_prefix("models/").unwrap_or(name)
}

/// Match a live id to a known entry, tolerating `-preview` / dated suffixes.
fn lookup(id: &str) -> Option<&'static Known> {
    KNOWN
        .iter()
        .filter(|k| id == k.id || id.starts_with(&format!("{}-", k.id)))
        // longest id first so `gemini-3.1-flash-image` doesn't swallow `-lite-`
        .max_by_key(|k| k.id.len())
}

fn info_from_known(k: &Known, id: &str, live: bool) -> ModelInfo {
    ModelInfo {
        id: id.to_string(),
        display_name: k.name.to_string(),
        description: String::new(),
        sizes: k.sizes.iter().map(|s| s.to_string()).collect(),
        aspect_ratios: k.ratios.iter().map(|s| s.to_string()).collect(),
        max_reference_images: k.max_refs,
        live,
        prices: k.prices.iter().map(|(s, p)| (s.to_string(), *p)).collect(),
    }
}

/// Fallback list used when the API can't be reached (or no key yet).
pub fn fallback_models() -> Vec<ModelInfo> {
    KNOWN
        .iter()
        .map(|k| info_from_known(k, k.id, false))
        .collect()
}

/// Is this a Gemini image-output model? The Interactions API isn't reflected in
/// `supportedGenerationMethods`, so we go by name and exclude the known
/// non-generators (Imagen uses `:predict`; embedding models only embed).
pub fn is_image_model(m: &ApiModel) -> bool {
    let id = strip_prefix(&m.name).to_ascii_lowercase();
    let imageish = id.contains("image") || id.contains("nano-banana");
    let embed_only = !m.supported_generation_methods.is_empty()
        && m.supported_generation_methods.iter().all(|g| {
            let g = g.to_ascii_lowercase();
            g.starts_with("embed") || g == "predict" || g == "counttokens"
        });
    imageish && !id.starts_with("imagen") && !id.contains("embedding") && !embed_only
}

/// Turn a raw models.list result into the picker list, default model first.
/// Known models the list didn't mention are appended with `live: false`, so
/// e.g. 8K stays reachable even if the listing lags behind.
pub fn models_from_api(models: &[ApiModel]) -> Vec<ModelInfo> {
    let mut out: Vec<ModelInfo> = models
        .iter()
        .filter(|m| is_image_model(m))
        .map(|m| {
            let id = strip_prefix(&m.name);
            let mut info = match lookup(id) {
                Some(k) => info_from_known(k, id, true),
                None => ModelInfo {
                    id: id.to_string(),
                    display_name: m.display_name.clone().unwrap_or_else(|| id.to_string()),
                    description: String::new(),
                    sizes: vec!["1K".into(), "2K".into(), "4K".into()],
                    aspect_ratios: BASE_RATIOS.iter().map(|s| s.to_string()).collect(),
                    max_reference_images: 14,
                    live: true,
                    prices: BTreeMap::new(),
                },
            };
            if lookup(id).map(|k| k.id != id).unwrap_or(false) {
                // e.g. a -preview variant: keep the friendly name but show the suffix
                info.display_name = format!("{} ({})", info.display_name, id);
            }
            info.description = m.description.clone().unwrap_or_default();
            info
        })
        .collect();
    for k in KNOWN {
        if !out
            .iter()
            .any(|m| lookup(&m.id).is_some_and(|x| x.id == k.id))
        {
            out.push(info_from_known(k, k.id, false));
        }
    }
    out.sort_by_key(|m| (!m.live, rank(&m.id), m.id.clone()));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

fn rank(id: &str) -> usize {
    if id == DEFAULT_MODEL {
        return 0;
    }
    match lookup(id) {
        Some(k) => 1 + KNOWN.iter().position(|x| x.id == k.id).unwrap_or(0),
        None => 100,
    }
}

/// Estimated USD cost of one output image, if we know the price.
pub fn estimate_cost(model_id: &str, size: Option<&str>) -> Option<f64> {
    let k = lookup(strip_prefix(model_id))?;
    let size = size.unwrap_or("1K");
    k.prices
        .iter()
        .find(|(s, _)| s.eq_ignore_ascii_case(size))
        .map(|(_, p)| *p)
}

/// Sizes a model accepts (empty = omit imageSize). Unknown models: 1K/2K/4K.
pub fn sizes_for(model_id: &str) -> Vec<String> {
    match lookup(strip_prefix(model_id)) {
        Some(k) => k.sizes.iter().map(|s| s.to_string()).collect(),
        None => vec!["1K".into(), "2K".into(), "4K".into()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api(name: &str, methods: &[&str]) -> ApiModel {
        ApiModel {
            name: name.into(),
            display_name: None,
            description: None,
            supported_generation_methods: methods.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn pro_4k_price() {
        assert_eq!(estimate_cost("gemini-3-pro-image", Some("4K")), Some(0.24));
        assert_eq!(
            estimate_cost("models/gemini-3-pro-image", Some("2K")),
            Some(0.134)
        );
    }

    #[test]
    fn flash_prices_and_lite_not_confused() {
        assert_eq!(
            estimate_cost("gemini-3.1-flash-image", Some("4K")),
            Some(0.151)
        );
        assert_eq!(
            estimate_cost("gemini-3.1-flash-lite-image", Some("1K")),
            Some(0.0336)
        );
        assert_eq!(
            estimate_cost("gemini-3.1-flash-lite-image", Some("4K")),
            None
        );
    }

    #[test]
    fn preview_suffix_matches_known_entry() {
        assert_eq!(
            sizes_for("gemini-3-pro-image-preview"),
            vec!["1K", "2K", "4K"]
        );
        assert_eq!(
            estimate_cost("gemini-3-pro-image-preview", Some("4K")),
            Some(0.24)
        );
    }

    #[test]
    fn unknown_model_defaults() {
        assert_eq!(sizes_for("gemini-9-ultra-image"), vec!["1K", "2K", "4K"]);
        assert_eq!(estimate_cost("gemini-9-ultra-image", Some("4K")), None);
    }

    #[test]
    fn filters_and_sorts_live_models() {
        let list = vec![
            api("models/gemini-2.5-flash", &["generateContent"]),
            api("models/imagen-4.0-generate-001", &["predict"]),
            api("models/gemini-3.1-flash-image", &["generateContent"]),
            api(
                "models/gemini-3-pro-image",
                &["generateContent", "countTokens"],
            ),
            api("models/gemini-embedding-image-001", &["embedContent"]),
        ];
        let out = models_from_api(&list);
        let live: Vec<_> = out
            .iter()
            .filter(|m| m.live)
            .map(|m| m.id.as_str())
            .collect();
        assert_eq!(live, vec!["gemini-3-pro-image", "gemini-3.1-flash-image"]);
        assert_eq!(out[0].display_name, "Nano Banana Pro");
        // known-but-unlisted models are still offered, after the live ones
        let nb3 = out
            .iter()
            .position(|m| m.id == "gemini-nano-banana-3")
            .unwrap();
        assert!(nb3 >= 2 && !out[nb3].live);
        assert_eq!(out.len(), KNOWN.len());
    }

    #[test]
    fn nano_banana_3_offers_8k() {
        assert_eq!(
            sizes_for("gemini-nano-banana-3"),
            vec!["1K", "2K", "4K", "8K"]
        );
        assert_eq!(
            estimate_cost("gemini-nano-banana-3", Some("8K")),
            Some(0.3402)
        );
    }

    #[test]
    fn legacy_model_has_no_size_field() {
        assert!(sizes_for("gemini-2.5-flash-image").is_empty());
    }

    #[test]
    fn fallback_starts_with_default() {
        assert_eq!(fallback_models()[0].id, DEFAULT_MODEL);
    }
}
