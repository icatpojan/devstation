use serde::{Deserialize, Serialize};

use crate::paths::Paths;

const EMBEDDED: &str = include_str!("../catalog.json");

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CatalogVersion {
    pub version: String,
    pub url: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CatalogService {
    pub id: String,
    pub name: String,
    pub category: String,
    /// Main executable, searched recursively inside the install dir.
    pub binary: String,
    /// Client tools exposed through `hf exec` shims.
    #[serde(default)]
    pub clients: Vec<String>,
    pub default_port: u16,
    pub versions: Vec<CatalogVersion>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Catalog {
    pub services: Vec<CatalogService>,
}

impl Catalog {
    /// User override (`~/.herdforme/catalog.json`) or the embedded catalog.
    pub fn load(paths: &Paths) -> Self {
        std::fs::read_to_string(paths.catalog_file())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| serde_json::from_str(EMBEDDED).expect("embedded catalog is valid"))
    }

    pub fn service(&self, id: &str) -> Option<&CatalogService> {
        self.services.iter().find(|s| s.id == id)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn embedded_parses() {
        let c: super::Catalog = serde_json::from_str(super::EMBEDDED).unwrap();
        assert!(c.services.iter().any(|s| s.id == "nginx"));
    }
}
