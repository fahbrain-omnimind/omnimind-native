use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceId {
    Path(String),
    Paper(&'static str),
    SyntheticFixture,
    Runtime { build: String },
}

#[derive(Debug, Clone)]
pub struct Provenance {
    pub source: SourceId,
    pub sha256: Option<[u8; 32]>,
    pub rows: Option<std::ops::Range<usize>>,
    pub code_commit: Option<String>,
    pub synthetic: bool,
}

impl Provenance {
    pub fn observed(source: SourceId) -> Self {
        Self {
            source,
            sha256: None,
            rows: None,
            code_commit: None,
            synthetic: false,
        }
    }

    pub fn synthetic_fixture() -> Self {
        Self {
            source: SourceId::SyntheticFixture,
            sha256: None,
            rows: None,
            code_commit: None,
            synthetic: true,
        }
    }

    pub fn sha256_of(data: &[u8]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(data);
        let result = hasher.finalize();
        let mut arr = [0u8; 32];
        arr.copy_from_slice(&result[..32]);
        Self {
            source: SourceId::Path("default".to_string()),
            sha256: Some(arr),
            rows: None,
            code_commit: None,
            synthetic: false,
        }
    }
}
