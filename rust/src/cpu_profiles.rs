//! GCC CPU power-limit tables and the four ready-made profiles.
//! Port of V0.3 `CpuProfileData` / `ProfileCatalog`.

use std::collections::HashMap;

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::settings::Settings;

include!(concat!(env!("OUT_DIR"), "/profiles_generated.rs"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuLimit {
    pub pl1: i32,
    pub pl2: i32,
    pub tau: i32,
    pub amd_sppt: i32,
    pub amd_fppt: i32,
    pub amd_spl: i32,
}

impl CpuLimit {
    pub fn new(pl1: i32, pl2: i32, tau: i32) -> Self {
        Self { pl1, pl2, tau, amd_sppt: 0, amd_fppt: 0, amd_spl: 0 }
    }
    pub fn has_amd_values(&self) -> bool {
        self.amd_fppt > 0 || self.amd_sppt > 0 || self.amd_spl > 0
    }
    pub fn text(&self) -> String {
        format!("PL1 {} W / PL2 {} W", self.pl1, self.pl2)
    }
}

#[derive(Debug, Clone)]
pub struct CpuProfileSet {
    pub code: String,
    pub cpu_class: String,
    pub gen2: bool,
    pub quiet: CpuLimit,
    pub balanced: CpuLimit,
    pub gaming: CpuLimit,
    pub turbo: CpuLimit,
    pub gate_quiet: i32,
    pub gate_balanced: i32,
    pub gate_gaming: i32,
    pub gate_turbo: i32,
}

pub fn profile_count() -> usize {
    PROFILES.len()
}

fn xml_root(code: &str) -> Option<&'static str> {
    PROFILES.iter().find(|(c, _)| c.eq_ignore_ascii_case(code)).map(|(_, x)| *x)
}

pub fn detect_cpu_class(cpu_name: &str) -> &'static str {
    let n = cpu_name.to_ascii_lowercase();
    if n.contains("i9") || n.contains("ultra 9") {
        "i9"
    } else if n.contains("i7") || n.contains("ultra 7") {
        "i7"
    } else if n.contains("i5") || n.contains("ultra 5") {
        "i5"
    } else {
        "i7"
    }
}

pub fn load(code: &str, cpu_name: &str) -> Option<CpuProfileSet> {
    let xml = xml_root(code)?;
    let cpu_class = detect_cpu_class(cpu_name);
    match parse_profile(xml, code, cpu_class) {
        Ok(p) => Some(p),
        Err(e) => {
            crate::log::write(&format!("ERROR: CPU profile {code}: {e}"));
            None
        }
    }
}

#[derive(Debug, Default, Clone)]
struct Node {
    name: String,
    attrs: HashMap<String, String>,
    text: String,
    children: Vec<Node>,
}

impl Node {
    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }
    fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.children.iter().filter(move |c| c.name == name)
    }
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.get(name).map(|s| s.as_str())
    }
    fn attr_i32(&self, name: &str) -> i32 {
        self.attr(name).map(parse_num).unwrap_or(0)
    }
    fn attr_ci(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn parse_num(text: &str) -> i32 {
    let t = text.trim();
    if let Ok(v) = t.parse::<f64>() {
        return v.round() as i32;
    }
    // Allow comma decimal separators like the original parser.
    if let Ok(v) = t.replace(',', ".").parse::<f64>() {
        return v.round() as i32;
    }
    0
}

fn parse_xml(xml: &str) -> Result<Node, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<Node> = Vec::new();
    let mut root: Option<Node> = None;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let mut node = Node::default();
                node.name = e.name().as_ref().to_string();
                for attr in e.attributes().flatten() {
                    let key = attr.key.as_ref().to_string();
                    let val = attr
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map(|v| v.into_owned())
                .unwrap_or_default();
                    node.attrs.insert(key, val);
                }
                stack.push(node);
            }
            Ok(Event::Empty(e)) => {
                let mut node = Node::default();
                node.name = e.name().as_ref().to_string();
                for attr in e.attributes().flatten() {
                    let key = attr.key.as_ref().to_string();
                    let val = attr
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map(|v| v.into_owned())
                .unwrap_or_default();
                    node.attrs.insert(key, val);
                }
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    root = Some(node);
                }
            }
            Ok(Event::Text(e)) => {
                let t = e.as_ref().to_string();
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&t);
                }
            }
            Ok(Event::End(_)) => {
                if let Some(node) = stack.pop() {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(node);
                    } else {
                        root = Some(node);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML parse error: {e}")),
            _ => {}
        }
    }
    root.ok_or_else(|| "empty XML document".to_string())
}

fn read_limit(node: &Node) -> Option<CpuLimit> {
    let mut pl1 = node.attr_i32("PL1");
    let mut pl2 = node.attr_i32("PL2");
    let mut tau = node.attr_i32("TAU");
    let sppt = node.attr_i32("sPPT");
    let fppt = node.attr_i32("fPPT");
    let spl = node.attr_i32("SPL");
    if pl1 <= 0 && sppt > 0 {
        pl1 = sppt;
    }
    if pl2 <= 0 && fppt > 0 {
        pl2 = fppt;
    }
    if tau <= 0 {
        tau = 56;
    }
    if pl1 <= 0 && pl2 <= 0 && sppt <= 0 && fppt <= 0 {
        return None;
    }
    let mut l = CpuLimit::new(pl1, pl2, tau);
    l.amd_sppt = sppt;
    l.amd_fppt = fppt;
    l.amd_spl = spl;
    Some(l)
}

fn read_gen2(gen2: &Node, name: &str) -> Option<CpuLimit> {
    let node = gen2.child(name)?;
    let a = node.child("single").and_then(read_limit);
    let b = node.child("double").and_then(read_limit);
    match (a, b) {
        (None, None) => None,
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (Some(x), Some(y)) => {
            let mut merged = CpuLimit::new(
                x.pl1.max(y.pl1),
                x.pl2.max(y.pl2),
                x.tau.max(y.tau),
            );
            merged.amd_fppt = x.amd_fppt.max(y.amd_fppt);
            merged.amd_sppt = x.amd_sppt.max(y.amd_sppt);
            merged.amd_spl = x.amd_spl.max(y.amd_spl);
            Some(merged)
        }
    }
}

fn read_gate(gen2: &Node, name: &str) -> i32 {
    gen2.child("gate").and_then(|g| g.child(name)).map(|n| n.attr_i32("tj")).unwrap_or(0)
}

fn read_stage(cpu: &Node, stage: &str) -> Option<CpuLimit> {
    let node = cpu.child(stage)?;
    let mut pl1 = 0;
    let mut pl2 = 0;
    let mut tau = 0;
    for id in node.children_named("id") {
        let Some(name) = id.attr_ci("name") else { continue };
        let value = parse_num(&id.text);
        match name.to_ascii_lowercase().as_str() {
            "pl1" => pl1 = value,
            "pl2" => pl2 = value,
            "time" => tau = value,
            _ => {}
        }
    }
    if pl1 <= 0 && pl2 <= 0 {
        return None;
    }
    Some(CpuLimit::new(pl1, pl2, if tau <= 0 { 56 } else { tau }))
}

fn normalize_limit(limit: &mut CpuLimit) {
    limit.pl1 = Settings::clamp(limit.pl1, 5, 250);
    limit.pl2 = Settings::clamp(limit.pl2, limit.pl1, 300);
    limit.tau = Settings::clamp(limit.tau, 1, 300);
}

pub fn parse_profile(xml: &str, code: &str, cpu_class: &str) -> Result<CpuProfileSet, String> {
    let root = parse_xml(xml)?;
    if root.name != "ocsetting" {
        // Be tolerant of a differently named root that still holds the expected children.
        if root.child("Gen2").is_none() && root.child(cpu_class).is_none() && root.child("i7").is_none() {
            return Err("unexpected XML root".to_string());
        }
    }

    let mut cpu_sel = root.child(cpu_class).or_else(|| root.child("i7"));
    if cpu_sel.is_none() {
        cpu_sel = root.children.iter().find(|n| n.child("one").is_some());
    }

    let mut quiet: Option<CpuLimit> = None;
    let mut balanced: Option<CpuLimit> = None;
    let mut gaming: Option<CpuLimit> = None;
    let mut turbo: Option<CpuLimit> = None;
    let mut gate_quiet = 0;
    let mut gate_balanced = 0;
    let mut gate_gaming = 0;
    let mut gate_turbo = 0;
    let mut gen2_flag = false;

    if let Some(gen2) = root.child("Gen2") {
        gen2_flag = true;
        quiet = read_gen2(gen2, "eco1").or_else(|| read_gen2(gen2, "eco0"));
        balanced = read_gen2(gen2, "normal0").or_else(|| read_gen2(gen2, "normal1"));
        gaming = read_gen2(gen2, "power");
        turbo = read_gen2(gen2, "turbo");
        gate_quiet = read_gate(gen2, "eco");
        gate_balanced = read_gate(gen2, "normal");
        gate_gaming = read_gate(gen2, "power");
        gate_turbo = read_gate(gen2, "turbo");
    }

    if quiet.is_none() || balanced.is_none() || gaming.is_none() || turbo.is_none() {
        if let Some(cpu) = cpu_sel {
            if quiet.is_none() {
                quiet = read_stage(cpu, "one");
            }
            if balanced.is_none() {
                balanced = read_stage(cpu, "three");
            }
            if gaming.is_none() {
                gaming = read_stage(cpu, "five");
            }
            if turbo.is_none() {
                turbo = read_stage(cpu, "six");
            }
        }
    }

    if balanced.is_none() {
        balanced = quiet.clone();
    }
    if gaming.is_none() {
        gaming = balanced.clone();
    }
    if turbo.is_none() {
        turbo = gaming.clone();
    }

    let mut quiet = quiet.unwrap_or_else(|| CpuLimit::new(35, 65, 56));
    let mut balanced = balanced.unwrap_or_else(|| CpuLimit::new(55, 100, 56));
    let mut gaming = gaming.unwrap_or_else(|| CpuLimit::new(70, 125, 56));
    let mut turbo = turbo.unwrap_or_else(|| CpuLimit::new(75, 135, 56));

    if gaming.pl1 > turbo.pl1 {
        gaming.pl1 = turbo.pl1;
    }
    let gaming_cap = (turbo.pl2 as f64 * 0.9).round() as i32;
    if gaming.pl2 >= turbo.pl2 && gaming_cap < turbo.pl2 {
        gaming.pl2 = gaming_cap;
    }
    if gaming.pl2 < gaming.pl1 {
        gaming.pl2 = gaming.pl1;
    }

    normalize_limit(&mut quiet);
    normalize_limit(&mut balanced);
    normalize_limit(&mut gaming);
    normalize_limit(&mut turbo);

    if gate_quiet <= 0 {
        gate_quiet = 85;
    }
    if gate_balanced <= 0 {
        gate_balanced = 90;
    }
    if gate_gaming <= 0 {
        gate_gaming = 92;
    }
    if gate_turbo <= 0 {
        gate_turbo = 95;
    }

    Ok(CpuProfileSet {
        code: code.to_string(),
        cpu_class: cpu_class.to_string(),
        gen2: gen2_flag,
        quiet,
        balanced,
        gaming,
        turbo,
        gate_quiet,
        gate_balanced,
        gate_gaming,
        gate_turbo,
    })
}

pub fn fallback_profile_set() -> CpuProfileSet {
    CpuProfileSet {
        code: String::new(),
        cpu_class: "i7".to_string(),
        gen2: false,
        quiet: CpuLimit::new(35, 65, 56),
        balanced: CpuLimit::new(55, 100, 56),
        gaming: CpuLimit::new(70, 125, 56),
        turbo: CpuLimit::new(75, 135, 56),
        gate_quiet: 85,
        gate_balanced: 90,
        gate_gaming: 92,
        gate_turbo: 95,
    }
}

#[derive(Debug, Clone)]
pub struct ProfileDefinition {
    pub index: i32,
    pub name_key: &'static str,
    pub desc_key: &'static str,
    /// Classic fan preset index: 0 Normal, 1 Quiet, 2 Gaming, 3 Turbo.
    pub fan_preset: i32,
    pub power_mode: i32,
    pub limit: CpuLimit,
}

pub fn build_profiles(data: Option<&CpuProfileSet>) -> Vec<ProfileDefinition> {
    let fallback = fallback_profile_set();
    let set = data.unwrap_or(&fallback);
    vec![
        ProfileDefinition {
            index: 1,
            name_key: "quiet",
            desc_key: "quiet_desc",
            fan_preset: 1,
            power_mode: 2,
            limit: set.quiet.clone(),
        },
        ProfileDefinition {
            index: 2,
            name_key: "balanced",
            desc_key: "balanced_desc",
            fan_preset: 0,
            power_mode: 0,
            limit: set.balanced.clone(),
        },
        ProfileDefinition {
            index: 3,
            name_key: "gaming",
            desc_key: "gaming_desc",
            fan_preset: 2,
            power_mode: 1,
            limit: set.gaming.clone(),
        },
        ProfileDefinition {
            index: 4,
            name_key: "turbo",
            desc_key: "turbo_desc",
            fan_preset: 3,
            power_mode: 1,
            limit: set.turbo.clone(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_tables_parse() {
        assert_eq!(PROFILES.len(), 43);
        for (code, xml) in PROFILES {
            for class in ["i9", "i7", "i5"] {
                let p = parse_profile(xml, code, class).unwrap_or_else(|e| panic!("{code}/{class}: {e}"));
                assert!(p.quiet.pl1 >= 5 && p.quiet.pl2 >= p.quiet.pl1, "{code} quiet");
                assert!(p.turbo.pl2 >= 5, "{code} turbo");
                assert!(p.gaming.pl2 < p.turbo.pl2 || p.gaming.pl2 == p.turbo.pl2, "{code} gaming cap");
                assert!(p.gate_quiet > 0 && p.gate_turbo > 0);
            }
        }
    }

    #[test]
    fn x5lbvf_gen2_values() {
        let p = load("X5LBVF", "Intel Core i9-13980HX").unwrap();
        assert!(p.gen2);
        assert_eq!(p.cpu_class, "i9");
        assert_eq!(p.quiet.pl1, 15);
        assert_eq!(p.quiet.pl2, 30);
        assert_eq!(p.balanced.pl1, 70);
        assert_eq!(p.balanced.pl2, 120);
        assert_eq!(p.turbo.pl1, 75);
        assert_eq!(p.turbo.pl2, 135);
        // Gaming and Turbo share PL2=135 in the table, so Gaming is capped to 90%.
        assert_eq!(p.gaming.pl2, 122);
        assert_eq!(p.gaming.pl1, 75);
        // Gates come from the table (58/65/65/64), unlike the default 85..95.
        assert_eq!(p.gate_quiet, 58);
        assert_eq!(p.gate_turbo, 64);
    }

    #[test]
    fn cpu_class_detection() {
        assert_eq!(detect_cpu_class("Intel(R) Core(TM) i9-14900HX"), "i9");
        assert_eq!(detect_cpu_class("Intel Core Ultra 7 155H"), "i7");
        assert_eq!(detect_cpu_class("Intel Core Ultra 5 125H"), "i5");
        assert_eq!(detect_cpu_class("AMD Ryzen 9"), "i7");
    }

    #[test]
    fn fallback_on_missing_class() {
        // X6LA9VG has only Gen2; legacy stages do not exist, so when Gen2 lacks a
        // stage the algorithm falls back to defaults or neighbouring stages.
        let p = parse_profile(xml_root("X6LA9VG").unwrap(), "X6LA9VG", "i5").unwrap();
        assert!(p.gen2);
        assert!(p.quiet.pl1 > 0 && p.turbo.pl2 >= p.gaming.pl2);
    }
}
