use care_core::{CareResult, CodecParams};

#[derive(Debug, Clone, Default)]
pub struct SpsPpsCache {
    params: Option<CodecParams>,
}

impl SpsPpsCache {
    pub fn new() -> Self {
        Self { params: None }
    }

    pub fn update(&mut self, sps: &[u8], pps: &[u8]) -> CareResult<bool> {
        let new_params = CodecParams::from_sps_pps(sps, pps)?;

        let changed = match &self.params {
            Some(existing) => existing != &new_params,
            None => true,
        };

        if changed {
            self.params = Some(new_params);
        }

        Ok(changed)
    }

    pub fn get(&self) -> Option<&CodecParams> {
        self.params.as_ref()
    }

    pub fn is_initialized(&self) -> bool {
        self.params.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_sps_pps() -> (&'static [u8], &'static [u8]) {
        let sps = &hex_literal::hex!(
            "67 42 00 1E 8C 8D 40 50 1E 0F 00 5D CA 80"
        );
        let pps = &hex_literal::hex!("68 CE 3C 80");
        (sps.as_slice(), pps.as_slice())
    }

    #[test]
    fn test_sps_pps_cache_first_update() {
        let mut cache = SpsPpsCache::new();
        assert!(!cache.is_initialized());

        let (sps, pps) = sample_sps_pps();
        let changed = cache.update(sps, pps).unwrap();
        assert!(changed);
        assert!(cache.is_initialized());
    }

    #[test]
    fn test_sps_pps_cache_no_change() {
        let mut cache = SpsPpsCache::new();
        let (sps, pps) = sample_sps_pps();
        cache.update(sps, pps).unwrap();
        let changed = cache.update(sps, pps).unwrap();
        assert!(!changed);
    }

    #[test]
    fn test_sps_pps_cache_update_retains_params() {
        let mut cache = SpsPpsCache::new();
        let (sps, pps) = sample_sps_pps();
        cache.update(sps, pps).unwrap();

        let params = cache.get().unwrap();
        assert_eq!(params.profile_idc, 66);
        assert_eq!(params.level_idc, 30);
        assert_eq!(params.display_width, 640);
        assert_eq!(params.display_height, 960);
    }
}
