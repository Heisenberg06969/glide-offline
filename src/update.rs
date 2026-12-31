//! Offline local build: remote update checks, downloads, and installer execution are completely removed.

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_build_exposes_version_only() {
        assert!(!VERSION.is_empty());
    }
}
