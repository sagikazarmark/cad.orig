//! A small LRU per execution context. No OCCT handle escapes from storage.
use crate::{Part, Quality};
use anyhow::Result;
use cadrum::Mesh;
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::VecDeque, rc::Rc, sync::Arc};

const MAX_PARTS: usize = 16;
const MAX_KEY_BYTES: usize = 4096;
const MAX_MESH_BYTES: usize = 16 * 1024 * 1024;

#[derive(Default, Serialize)]
struct Counters {
    solid_hits: usize,
    solid_misses: usize,
    solid_builds: usize,
    mesh_hits: usize,
    mesh_misses: usize,
    evictions: usize,
    mesh_evictions: usize,
}

#[derive(Clone)]
struct Tessellation {
    key: Arc<str>,
    quality: Quality,
    mesh: Rc<Mesh>,
}

impl Tessellation {
    fn bytes(&self) -> usize {
        let m = &self.mesh;
        (m.vertices.capacity() + m.normals.capacity() + m.edges.capacity())
            * size_of::<cadrum::DVec3>()
            + m.indices.capacity() * size_of::<usize>()
            + m.face_ids.capacity() * size_of::<u64>()
    }
}

/// Bounded, disposable storage for exact definitions and local-space meshes.
/// Keep one per worker or native session. Dropping it releases both LRUs.
#[derive(Default)]
pub struct BuildCache {
    parts: VecDeque<Rc<Part>>,
    meshes: VecDeque<Tessellation>,
    counters: Counters,
}

impl BuildCache {
    /// Reuse a complete part definition. Include the recipe, version and all
    /// geometry inputs in `key`. Set occurrence-specific metadata (ID, name,
    /// reference flag, colour and print pose) on the returned copy. Keep its
    /// solid unchanged; use a new key for any change to local geometry.
    pub fn part(&mut self, key: String, build: impl FnOnce() -> Result<Part>) -> Result<Part> {
        if let Some(i) = self
            .parts
            .iter()
            .position(|p| p.geometry.key.as_deref() == Some(&key))
        {
            self.counters.solid_hits += 1;
            let entry = self.parts.remove(i).unwrap();
            let part = (*entry).clone();
            self.parts.push_back(entry);
            return Ok(part);
        }

        let mut part = build()?;
        // A definition key may omit labels and other authored state. Only
        // a fresh standalone build can attest to an exact source document.
        part.geometry.verified_source = None;
        if key.len() > MAX_KEY_BYTES {
            // Count as an uncached definition, like a direct Part::new.
            part.geometry.key = None;
            return Ok(part);
        }
        self.counters.solid_misses += 1;
        self.counters.solid_builds += 1;
        if self.parts.len() == MAX_PARTS {
            let oldest = self.parts.pop_front().unwrap();
            self.counters.evictions += 1;
            let before = self.meshes.len();
            self.meshes
                .retain(|m| Some(&m.key) != oldest.geometry.key.as_ref());
            self.counters.mesh_evictions += before - self.meshes.len();
        }
        part.geometry.key = Some(key.into());
        // cadrum 0.9.3 Solid::clone uses BRepBuilderAPI_Copy(true, false).
        // Never use shallow() here: BRepMesh writes into the caller's faces.
        self.parts.push_back(Rc::new(part.clone()));
        Ok(part)
    }

    // Stage changes with cheap references to immutable entries. Commit after
    // validation, tessellation and scene construction all succeed.
    pub(super) fn begin_job(&self) -> Self {
        Self {
            parts: self.parts.clone(),
            meshes: self.meshes.clone(),
            counters: Counters::default(),
        }
    }

    pub(super) fn mesh(&mut self, part: &Part, quality: Quality) -> Result<Rc<Mesh>> {
        if let Some(key) = &part.geometry.key {
            if let Some(i) = self
                .meshes
                .iter()
                .position(|m| m.quality == quality && Arc::ptr_eq(&m.key, key))
            {
                self.counters.mesh_hits += 1;
                let entry = self.meshes.remove(i).unwrap();
                let mesh = entry.mesh.clone();
                self.meshes.push_back(entry);
                return Ok(mesh);
            }
        } else {
            // A legacy builder can mix direct and cached parts. Count once
            // per constructed definition, independent of placement count.
            self.counters.solid_misses += 1;
            self.counters.solid_builds += 1;
        }

        self.counters.mesh_misses += 1;
        let mut mesh = part.mesh(quality)?;
        // Preview uses Part::color. No need to retain OCCT's face colours.
        mesh.colormap = Default::default();
        if let Some(key) = &part.geometry.key
            && self
                .parts
                .iter()
                .any(|p| p.geometry.key.as_ref().is_some_and(|k| Arc::ptr_eq(k, key)))
        {
            // The part may already have been evicted by a larger assembly.
            // TShape addresses have no meaning on a later copy. Preserve
            // only the equality groups in first triangle order.
            let mut local = std::collections::HashMap::new();
            for id in &mut mesh.face_ids {
                let next = local.len() as u64;
                *id = *local.entry(*id).or_insert(next);
            }
            let mesh = Rc::new(mesh);
            self.insert_mesh(
                Tessellation {
                    key: key.clone(),
                    quality,
                    mesh: mesh.clone(),
                },
                MAX_MESH_BYTES,
            );
            return Ok(mesh);
        }
        Ok(Rc::new(mesh))
    }

    fn insert_mesh(&mut self, entry: Tessellation, budget: usize) {
        let bytes = entry.bytes();
        if bytes > budget {
            return;
        }
        while self.mesh_bytes() + bytes > budget {
            self.meshes.pop_front();
            self.counters.mesh_evictions += 1;
        }
        self.meshes.push_back(entry);
    }

    fn mesh_bytes(&self) -> usize {
        self.meshes.iter().map(Tessellation::bytes).sum()
    }

    pub(super) fn stats(&self) -> Value {
        let mut stats = json!(self.counters);
        stats["entries"] = json!(self.parts.len());
        stats["mesh_entries"] = json!(self.meshes.len());
        stats["mesh_bytes"] = json!(self.mesh_bytes());
        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadrum::DVec3 as V;

    fn block() -> Result<Part> {
        Ok(Part::new(
            "block",
            "Block",
            cadrum::Solid::cube(V::ZERO, V::ONE),
            [1.; 3],
        ))
    }

    #[test]
    fn cached_geometry_drops_document_attestation() -> Result<()> {
        let mut cache = BuildCache::default();
        let part = cache.part("a".into(), || {
            Ok(block()?.with_verified_source("old".into()))
        })?;
        let hit = cache.part("a".into(), || panic!("unexpected rebuild"))?;
        assert!(hit.verified_source.is_none());
        assert!(part.verified_source.is_none());
        Ok(())
    }

    #[test]
    fn cached_mesh_has_only_local_face_groups() -> Result<()> {
        let mut cache = BuildCache::default();
        let part = cache.part("a".into(), block)?;
        let raw = part.mesh(Quality::Preview)?;
        let mesh = cache.mesh(&part, Quality::Preview)?;
        assert!(Rc::ptr_eq(&mesh, &cache.mesh(&part, Quality::Preview)?));
        let mut groups = mesh.face_ids.clone();
        groups.sort_unstable();
        groups.dedup();
        assert_eq!(groups, [0, 1, 2, 3, 4, 5]);
        assert_eq!(
            crate::packet(&raw, 1)?.faces,
            crate::packet(&mesh, 1)?.faces
        );
        Ok(())
    }

    #[test]
    fn least_recent_part_and_all_its_meshes_are_evicted_together() -> Result<()> {
        let mut cache = BuildCache::default();
        for i in 0..MAX_PARTS {
            let part = cache.part(i.to_string(), block)?;
            cache.mesh(&part, Quality::Interactive)?;
            cache.mesh(&part, Quality::Preview)?;
        }
        let hit = cache.part("0".into(), || panic!("unexpected rebuild"))?;
        cache.part("new".into(), block)?;
        assert_eq!(cache.parts.len(), MAX_PARTS);
        assert_eq!(cache.counters.evictions, 1);
        assert_eq!(cache.counters.mesh_evictions, 2);
        cache.mesh(&hit, Quality::Preview)?;
        assert_eq!(cache.counters.mesh_hits, 1);
        let rebuilt = cache.part("1".into(), block)?;
        cache.mesh(&rebuilt, Quality::Interactive)?;
        assert_eq!(cache.counters.mesh_misses, MAX_PARTS * 2 + 1);
        assert_eq!(cache.counters.solid_builds, MAX_PARTS + 2);
        Ok(())
    }

    #[test]
    fn mesh_budget_can_evict_independently_and_bypass_oversized_entries() -> Result<()> {
        let mut cache = BuildCache::default();
        let a = cache.part("a".into(), block)?;
        let b = cache.part("b".into(), block)?;
        cache.mesh(&a, Quality::Preview)?;
        cache.mesh(&b, Quality::Preview)?;
        cache.mesh(&a, Quality::Preview)?; // b is now least recently used
        let budget = cache.mesh_bytes();
        let mut entry = cache.meshes.back().unwrap().clone();
        entry.quality = Quality::Manufacturing;
        cache.insert_mesh(entry.clone(), entry.bytes() - 1);
        assert_eq!(cache.counters.mesh_evictions, 0);
        cache.insert_mesh(entry, budget);
        assert_eq!(cache.counters.mesh_evictions, 1);
        assert_eq!(cache.mesh_bytes(), budget);
        assert_eq!(cache.parts.len(), 2);
        cache.mesh(&a, Quality::Preview)?;
        assert_eq!(cache.counters.mesh_hits, 2);
        cache.mesh(&b, Quality::Preview)?;
        assert_eq!(cache.counters.mesh_misses, 3);
        Ok(())
    }
}
