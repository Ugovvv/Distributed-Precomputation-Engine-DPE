use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceVersion {
    pub id: u64,
    pub version: u64,
    pub bytes: u64,
    pub content_hash: [u8; 32],
}

#[derive(Default)]
pub struct ShadowContext {
    resources: BTreeMap<u64, ResourceVersion>,
}

impl ShadowContext {
    pub fn update(&mut self, id: u64, bytes: u64, content_hash: [u8; 32]) -> ResourceVersion {
        let version = self.resources.get(&id).map_or(1, |r| r.version + 1);
        let resource = ResourceVersion {
            id,
            version,
            bytes,
            content_hash,
        };
        self.resources.insert(id, resource.clone());
        resource
    }

    pub fn is_current(&self, candidate: &ResourceVersion) -> bool {
        self.resources.get(&candidate.id) == Some(candidate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_invalidates_the_prior_snapshot() {
        let mut context = ShadowContext::default();
        let original = context.update(7, 64, [1; 32]);
        let replacement = context.update(7, 64, [2; 32]);
        assert!(!context.is_current(&original));
        assert!(context.is_current(&replacement));
        assert_eq!(replacement.version, 2);
    }
}
