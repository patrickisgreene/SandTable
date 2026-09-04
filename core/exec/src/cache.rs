use std::{
    collections::{HashMap, hash_map::DefaultHasher},
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use snd_file::{RawValue, graph::GraphId};

const CACHE_FORMAT_VERSION: u32 = 1;
const DEFAULT_CACHE_LIMIT: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CompileCacheKey {
    pub graph_id:               GraphId,
    pub revision:               u64,
    pub graph_type:             SmolStr,
    pub compiler_version:       u32,
    /// Compiler-owned fingerprint for reachable external inputs. Zero for graph types whose
    /// artifacts depend only on the `.snd` graph revision.
    #[serde(default)]
    pub dependency_fingerprint: u64,
}

#[derive(Serialize, Deserialize)]
struct CacheEntry {
    format_version: u32,
    key:            CompileCacheKey,
    last_accessed:  u64,
    value:          RawValue,
}

struct MemoryEntry {
    last_accessed: u64,
    value:         RawValue,
}

#[derive(Resource)]
pub struct CompileArtifactCache {
    memory:     HashMap<CompileCacheKey, MemoryEntry>,
    directory:  PathBuf,
    size_limit: u64,
}

impl Default for CompileArtifactCache {
    fn default() -> Self {
        Self {
            memory:     HashMap::new(),
            directory:  default_cache_directory(),
            size_limit: DEFAULT_CACHE_LIMIT,
        }
    }
}

impl CompileArtifactCache {
    pub fn with_directory(directory: PathBuf) -> Self {
        Self {
            directory,
            ..Default::default()
        }
    }

    /// Overrides the persistent cache budget. Primarily useful for tests and constrained hosts.
    pub fn with_size_limit(mut self, size_limit: u64) -> Self {
        self.size_limit = size_limit;
        self
    }

    pub fn get(&mut self, key: &CompileCacheKey) -> Option<RawValue> {
        if let Some(entry) = self.memory.get_mut(key) {
            entry.last_accessed = now();
            return Some(entry.value.clone());
        }
        let path = self.path_for(key);
        let bytes = fs::read(&path).ok()?;
        let mut entry: CacheEntry = ron::de::from_bytes(&bytes).ok()?;
        if entry.format_version != CACHE_FORMAT_VERSION || &entry.key != key {
            return None;
        }
        entry.last_accessed = now();
        let value = entry.value.clone();
        self.insert_memory(key.clone(), value.clone());
        let _ = self.write_entry(&path, &entry);
        Some(value)
    }

    pub fn insert(&mut self, key: CompileCacheKey, value: RawValue) {
        self.insert_memory(key.clone(), value.clone());
        let entry = CacheEntry {
            format_version: CACHE_FORMAT_VERSION,
            key: key.clone(),
            last_accessed: now(),
            value,
        };
        let _ = fs::create_dir_all(&self.directory);
        let _ = self.write_entry(&self.path_for(&key), &entry);
        self.prune();
    }

    pub fn clear(&mut self) {
        self.memory.clear();
        let _ = fs::remove_dir_all(&self.directory);
    }

    pub fn prune(&self) {
        let Ok(read_dir) = fs::read_dir(&self.directory) else {
            return;
        };
        let mut entries = read_dir
            .filter_map(Result::ok)
            .filter_map(|item| {
                let path = item.path();
                let size = item.metadata().ok()?.len();
                let last_accessed = fs::read(&path)
                    .ok()
                    .and_then(|data| ron::de::from_bytes::<CacheEntry>(&data).ok())
                    .map_or(0, |entry| entry.last_accessed);
                Some((last_accessed, size, path))
            })
            .collect::<Vec<_>>();
        let mut total = entries.iter().map(|(_, size, _)| size).sum::<u64>();
        entries.sort_by_key(|(accessed, ..)| *accessed);
        for (_, size, path) in entries {
            if total <= self.size_limit {
                break;
            }
            if fs::remove_file(path).is_ok() {
                total = total.saturating_sub(size);
            }
        }
    }

    fn path_for(&self, key: &CompileCacheKey) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        self.directory.join(format!("{:016x}.ron", hasher.finish()))
    }

    fn insert_memory(&mut self, key: CompileCacheKey, value: RawValue) {
        self.memory.insert(
            key,
            MemoryEntry {
                last_accessed: now(),
                value,
            },
        );
        while self.memory_size() > self.size_limit {
            let Some(oldest) = self
                .memory
                .iter()
                .min_by_key(|(_, entry)| entry.last_accessed)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            self.memory.remove(&oldest);
        }
    }

    fn memory_size(&self) -> u64 {
        self.memory
            .iter()
            .map(|(key, entry)| {
                (key.graph_type.len() + entry.value.type_path.len() + entry.value.bytes.len())
                    as u64
            })
            .sum()
    }

    fn write_entry(&self, path: &Path, entry: &CacheEntry) -> std::io::Result<()> {
        let bytes = ron::ser::to_string(entry).map_err(std::io::Error::other)?;
        fs::create_dir_all(&self.directory)?;
        let temporary = path.with_extension(format!("tmp-{}-{}", std::process::id(), now_nanos()));
        fs::write(&temporary, bytes)?;
        match fs::rename(&temporary, path) {
            Ok(()) => Ok(()),
            // Windows does not replace an existing destination. The fallback is still scoped to
            // this cache entry and leaves the freshly-written temporary intact until replacement.
            Err(_error) if path.exists() => {
                fs::remove_file(path)?;
                fs::rename(temporary, path)
            },
            Err(error) => Err(error),
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn now_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}

fn default_cache_directory() -> PathBuf {
    #[cfg(target_os = "windows")]
    let root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let root = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")));
    root.unwrap_or_else(std::env::temp_dir)
        .join("SandTable")
        .join("compiled")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_cache_directory() -> PathBuf {
        std::env::temp_dir().join(format!(
            "sandtable-compile-cache-test-{}-{}",
            std::process::id(),
            now_nanos()
        ))
    }

    #[test]
    fn artifacts_survive_a_new_cache_instance() {
        let directory = temporary_cache_directory();
        let key = CompileCacheKey {
            graph_id:               GraphId::new_v4(),
            revision:               7,
            graph_type:             "shader".into(),
            compiler_version:       3,
            dependency_fingerprint: 0,
        };
        let value = RawValue::from_string("compiled artifact");

        CompileArtifactCache::with_directory(directory.clone()).insert(key.clone(), value.clone());
        let restored = CompileArtifactCache::with_directory(directory.clone()).get(&key);

        assert_eq!(restored, Some(value));
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn compiler_version_is_part_of_the_cache_identity() {
        let directory = temporary_cache_directory();
        let key = CompileCacheKey {
            graph_id:               GraphId::new_v4(),
            revision:               1,
            graph_type:             "geometry".into(),
            compiler_version:       1,
            dependency_fingerprint: 0,
        };
        CompileArtifactCache::with_directory(directory.clone())
            .insert(key.clone(), RawValue::from_string("old"));

        let mut newer_key = key;
        newer_key.compiler_version += 1;
        let restored = CompileArtifactCache::with_directory(directory.clone()).get(&newer_key);

        assert_eq!(restored, None);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn dependency_fingerprint_is_part_of_the_cache_identity() {
        let directory = temporary_cache_directory();
        let key = CompileCacheKey {
            graph_id:               GraphId::new_v4(),
            revision:               1,
            graph_type:             "geography".into(),
            compiler_version:       1,
            dependency_fingerprint: 41,
        };
        CompileArtifactCache::with_directory(directory.clone())
            .insert(key.clone(), RawValue::from_string("old source"));

        let mut changed_source = key;
        changed_source.dependency_fingerprint = 42;
        assert_eq!(
            CompileArtifactCache::with_directory(directory.clone()).get(&changed_source),
            None
        );
        let _ = fs::remove_dir_all(directory);
    }
}
