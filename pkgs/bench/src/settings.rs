//! The settings you can tune. Add a line to `TUNABLE` to try something else.

use std::collections::BTreeMap;

/// A model's settings, by their names in llama.nix.
pub type Settings = BTreeMap<String, String>;

struct Tunable {
    /// Name in llama.nix
    name: &'static str,
    /// What llama.cpp uses if llama.nix doesn't say
    default: &'static str,
    /// Values to offer
    values: &'static [&'static str],
    /// Which of those to try unless you change it
    suggested: &'static [&'static str],
    pub help: &'static str,
}

#[rustfmt::skip]
const TUNABLE: &[Tunable] = &[
    Tunable {
        name: "split-mode", default: "layer",
        values: &["layer", "tensor", "row"], suggested: &[],
        help: "How the model is shared between GPUs. tensor was 8x slower to read on our x1 risers.",
    },
    Tunable {
        name: "ubatch-size", default: "512",
        values: &["256", "512", "1024", "2048"], suggested: &["1024", "2048"],
        help: "How many tokens to read at once. Bigger can read faster, but uses more VRAM.",
    },
    Tunable {
        name: "flash-attn", default: "auto",
        values: &["on", "off"], suggested: &[],
        help: "A faster way to do attention. llama.cpp normally picks this for you.",
    },
    Tunable {
        name: "cache-type-k", default: "f16",
        values: &["f16", "q8_0"], suggested: &[],
        help: "q8_0 fits longer chats in the same VRAM, for a tiny bit less accuracy.",
    },
    Tunable {
        name: "cache-type-v", default: "f16",
        values: &["f16", "q8_0"], suggested: &[],
        help: "The other half of the cache. Usually set the same as cache-type-k.",
    },
    Tunable {
        name: "threads", default: "auto",
        values: &["1", "2"], suggested: &[],
        help: "CPU threads. Mostly matters when part of the model isn't on the GPUs.",
    },
];

/// Every setting llama-bench understands: (name in llama.nix, llama-bench's name,
/// llama-bench's name in its results).
pub const LLAMA_BENCH: &[(&str, &str, &str)] = &[
    ("split-mode", "-sm", "split_mode"),
    ("ubatch-size", "-ub", "n_ubatch"),
    ("batch-size", "-b", "n_batch"),
    ("flash-attn", "-fa", "flash_attn"),
    ("cache-type-k", "-ctk", "type_k"),
    ("cache-type-v", "-ctv", "type_v"),
    ("threads", "-t", "n_threads"),
    ("n-gpu-layers", "-ngl", "n_gpu_layers"),
    ("n-cpu-moe", "-ncmoe", "n_cpu_moe"),
    ("override-tensor", "-ot", "tensor_buft_overrides"),
    ("load-mode", "-lm", "load_mode"),
    ("lazy-mode", "-lzm", "lazy_mode"),
];

/// One setting on the tune screen.
#[derive(Clone)]
pub struct Choice {
    pub name: String,
    pub help: &'static str,
    pub values: Vec<Value>,
}

#[derive(Clone)]
pub struct Value {
    pub text: String,
    /// Try this one?
    pub on: bool,
    /// What the model uses now
    pub current: bool,
}

/// What to offer for a model, given the settings it has now.
pub fn choices(settings: &Settings) -> Vec<Choice> {
    let choice = |setting: &Tunable| {
        let current = settings.get(setting.name).map_or(setting.default, String::as_str);
        let mut values = setting.values.to_vec();
        if !values.contains(&current) {
            values.insert(0, current);
        }
        let value = |text: &str| Value {
            text: text.to_string(),
            on: text == current || setting.suggested.contains(&text),
            current: text == current,
        };
        Choice {
            name: setting.name.to_string(),
            help: setting.help,
            values: values.into_iter().map(value).collect(),
        }
    };
    TUNABLE.iter().map(choice).collect()
}

/// How many tests that adds up to.
pub fn combinations(choices: &[Choice]) -> usize {
    choices.iter().map(|choice| choice.values.iter().filter(|value| value.on).count()).product()
}
