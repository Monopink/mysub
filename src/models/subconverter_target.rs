/// The output format for subconverter
#[derive(Debug, Clone, PartialEq, Hash, Eq)]
pub enum SubconverterTarget {
    Clash,
    ClashR,
    Surge(i32), // Surge version as parameter
    Shadowrocket,
    Surfboard,
    Mellow,
    SSSub,
    SS,
    SSR,
    V2Ray,
    Trojan,
    Mixed,
    Quantumult,
    QuantumultX,
    Loon,
    SSD,
    SingBox,
}

impl SubconverterTarget {
    /// Convert string to target enum
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "clash" => Some(SubconverterTarget::Clash),
            "clashr" => Some(SubconverterTarget::ClashR),
            "surge" => Some(SubconverterTarget::Surge(3)),
            "surfboard" => Some(SubconverterTarget::Surfboard),
            "mellow" => Some(SubconverterTarget::Mellow),
            "sssub" => Some(SubconverterTarget::SSSub),
            "ss" => Some(SubconverterTarget::SS),
            "ssr" => Some(SubconverterTarget::SSR),
            "v2ray" => Some(SubconverterTarget::V2Ray),
            "trojan" => Some(SubconverterTarget::Trojan),
            "mixed" => Some(SubconverterTarget::Mixed),
            "quan" => Some(SubconverterTarget::Quantumult),
            "quanx" => Some(SubconverterTarget::QuantumultX),
            "loon" => Some(SubconverterTarget::Loon),
            "ssd" => Some(SubconverterTarget::SSD),
            "singbox" => Some(SubconverterTarget::SingBox),
            "shadowrocket" => Some(SubconverterTarget::Shadowrocket),
            _ => None,
        }
    }

    /// Convert target enum to string
    pub fn to_str(&self) -> String {
        match self {
            SubconverterTarget::Clash => "clash".to_string(),
            SubconverterTarget::ClashR => "clashr".to_string(),
            SubconverterTarget::Surge(_) => "surge".to_string(),
            SubconverterTarget::Shadowrocket => "shadowrocket".to_string(),
            SubconverterTarget::Surfboard => "surfboard".to_string(),
            SubconverterTarget::Mellow => "mellow".to_string(),
            SubconverterTarget::SSSub => "sssub".to_string(),
            SubconverterTarget::SS => "ss".to_string(),
            SubconverterTarget::SSR => "ssr".to_string(),
            SubconverterTarget::V2Ray => "v2ray".to_string(),
            SubconverterTarget::Trojan => "trojan".to_string(),
            SubconverterTarget::Mixed => "mixed".to_string(),
            SubconverterTarget::Quantumult => "quan".to_string(),
            SubconverterTarget::QuantumultX => "quanx".to_string(),
            SubconverterTarget::Loon => "loon".to_string(),
            SubconverterTarget::SSD => "ssd".to_string(),
            SubconverterTarget::SingBox => "singbox".to_string(),
        }
    }

    pub fn is_clash(&self) -> bool {
        matches!(self, SubconverterTarget::Clash | SubconverterTarget::ClashR)
    }

    /// All implemented outputs. `auto` is a selection mode, not an output.
    pub fn all() -> Vec<Self> {
        use SubconverterTarget::*;
        vec![
            Clash,
            ClashR,
            Surge(3),
            Shadowrocket,
            Surfboard,
            Mellow,
            SSSub,
            SS,
            SSR,
            V2Ray,
            Trojan,
            Mixed,
            Quantumult,
            QuantumultX,
            Loon,
            SSD,
            SingBox,
        ]
    }

    pub fn source_user_agent(&self) -> &'static str {
        match self {
            Self::Surge(_) => "Surge",
            Self::Quantumult => "Quantumult",
            Self::QuantumultX => "Quantumult X",
            Self::Loon => "Loon",
            Self::SingBox => "sing-box",
            _ => "clash.meta",
        }
    }

    /// Returns true if the target represents a simple type (e.g. ss, ssr, trojan)
    pub fn is_simple(&self) -> bool {
        matches!(
            self,
            SubconverterTarget::SS
                | SubconverterTarget::SSR
                | SubconverterTarget::SSD
                | SubconverterTarget::SSSub
                | SubconverterTarget::V2Ray
                | SubconverterTarget::Trojan
                | SubconverterTarget::Mixed
        )
    }
}
