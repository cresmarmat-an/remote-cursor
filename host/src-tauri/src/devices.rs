use std::path::{Path, PathBuf};

use rc_protocol::{
    decode_hex, encode_hex, is_valid_name, DeviceId, DEVICE_ID_LEN, DEVICE_SECRET_LEN,
};
use rc_store::{move_aside, read_if_present, write_atomically};
use serde::{Deserialize, Serialize};

pub use rc_store::unix_now;

// Phones remembered at most; pairing another one forgets the one paired longest ago.
pub const MAX_DEVICES: usize = 16;
const FILE_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("could not read or write {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("could not encode the paired phones: {0}")]
    Encode(#[from] serde_json::Error),
    #[error("no random source: {0}")]
    Random(String),
}

#[derive(Clone)]
pub struct Device {
    pub id: DeviceId,
    pub name: String,
    pub secret: [u8; DEVICE_SECRET_LEN],
    pub paired_at: u64,
}

#[derive(Serialize, Deserialize)]
struct StoredFile {
    version: u32,
    host_id: String,
    devices: Vec<StoredDevice>,
}

#[derive(Serialize, Deserialize)]
struct StoredDevice {
    id: String,
    name: String,
    secret: String,
    paired_at: u64,
}

/*
    The PC's identity and its paired phones, kept as JSON in the app's data folder, which
    only the signed-in Windows user can read. Each phone holds the matching secret.
*/
pub struct DeviceStore {
    path: PathBuf,
    host_id: [u8; 16],
    devices: Vec<Device>,
}

// What loading found, so the app can tell the user when it had to start over.
pub enum LoadOutcome {
    Loaded(DeviceStore),
    Created(DeviceStore),
    // The file could not be read as a device list; it was kept beside the new one.
    Replaced {
        store: DeviceStore,
        kept_at: PathBuf,
    },
}

impl DeviceStore {
    pub fn load(path: &Path) -> Result<LoadOutcome, StoreError> {
        let io_error = |source| StoreError::Io {
            path: path.to_owned(),
            source,
        };
        let Some(text) = read_if_present(path).map_err(io_error)? else {
            return Ok(LoadOutcome::Created(DeviceStore::create(path)?));
        };
        if let Some(store) = parse(path, &text) {
            return Ok(LoadOutcome::Loaded(store));
        }
        let kept_at = move_aside(path).map_err(io_error)?;
        Ok(LoadOutcome::Replaced {
            store: DeviceStore::create(path)?,
            kept_at,
        })
    }

    fn create(path: &Path) -> Result<DeviceStore, StoreError> {
        let store = DeviceStore {
            path: path.to_owned(),
            host_id: random_bytes()?,
            devices: Vec::new(),
        };
        store.save()?;
        Ok(store)
    }

    pub fn host_id(&self) -> [u8; 16] {
        self.host_id
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    pub fn secret(&self, id: DeviceId) -> Option<[u8; DEVICE_SECRET_LEN]> {
        self.devices
            .iter()
            .find(|device| device.id == id)
            .map(|device| device.secret)
    }

    pub fn name(&self, id: DeviceId) -> Option<&str> {
        self.devices
            .iter()
            .find(|device| device.id == id)
            .map(|device| device.name.as_str())
    }

    // Remembers a newly paired phone and returns its record, secret included.
    pub fn add(&mut self, name: &str) -> Result<Device, StoreError> {
        let device = Device {
            id: DeviceId(random_bytes()?),
            name: name.to_owned(),
            secret: random_bytes()?,
            paired_at: unix_now(),
        };
        let mut devices = self.devices.clone();
        devices.push(device.clone());
        if devices.len() > MAX_DEVICES {
            devices.sort_by_key(|device| device.paired_at);
            let excess = devices.len() - MAX_DEVICES;
            devices.drain(..excess);
        }
        self.replace_devices(devices)?;
        Ok(device)
    }

    // Returns false when no phone has that id.
    pub fn remove(&mut self, id: DeviceId) -> Result<bool, StoreError> {
        let devices: Vec<Device> = self
            .devices
            .iter()
            .filter(|device| device.id != id)
            .cloned()
            .collect();
        if devices.len() == self.devices.len() {
            return Ok(false);
        }
        self.replace_devices(devices)?;
        Ok(true)
    }

    // Saves first, so memory never shows a change the file does not have.
    fn replace_devices(&mut self, devices: Vec<Device>) -> Result<(), StoreError> {
        let previous = std::mem::replace(&mut self.devices, devices);
        if let Err(error) = self.save() {
            self.devices = previous;
            return Err(error);
        }
        Ok(())
    }

    fn save(&self) -> Result<(), StoreError> {
        let file = StoredFile {
            version: FILE_VERSION,
            host_id: encode_hex(&self.host_id),
            devices: self
                .devices
                .iter()
                .map(|device| StoredDevice {
                    id: device.id.to_hex(),
                    name: device.name.clone(),
                    secret: encode_hex(&device.secret),
                    paired_at: device.paired_at,
                })
                .collect(),
        };
        let text = serde_json::to_string_pretty(&file)?;
        write_atomically(&self.path, &text).map_err(|source| StoreError::Io {
            path: self.path.clone(),
            source,
        })
    }
}

// Returns `None` when the file is not a valid device list of a version we know.
fn parse(path: &Path, text: &str) -> Option<DeviceStore> {
    let file: StoredFile = serde_json::from_str(text).ok()?;
    if file.version != FILE_VERSION {
        return None;
    }
    let host_id = decode_hex::<16>(&file.host_id)?;
    let mut devices = Vec::with_capacity(file.devices.len());
    for stored in file.devices.into_iter().take(MAX_DEVICES) {
        // One damaged entry only loses that phone, not the whole list.
        let (Some(id), Some(secret)) = (
            decode_hex::<DEVICE_ID_LEN>(&stored.id),
            decode_hex::<DEVICE_SECRET_LEN>(&stored.secret),
        ) else {
            continue;
        };
        if !is_valid_name(&stored.name) {
            continue;
        }
        devices.push(Device {
            id: DeviceId(id),
            name: stored.name,
            secret,
            paired_at: stored.paired_at,
        });
    }
    Some(DeviceStore {
        path: path.to_owned(),
        host_id,
        devices,
    })
}

fn random_bytes<const N: usize>() -> Result<[u8; N], StoreError> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|error| StoreError::Random(error.to_string()))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new(label: &str) -> TempFolder {
            let mut suffix = [0u8; 8];
            getrandom::fill(&mut suffix).expect("random");
            let path =
                std::env::temp_dir().join(format!("rc-host-{label}-{}", encode_hex(&suffix)));
            fs::create_dir_all(&path).expect("create temp folder");
            TempFolder(path)
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _removed = fs::remove_dir_all(&self.0);
        }
    }

    fn loaded(outcome: LoadOutcome) -> DeviceStore {
        match outcome {
            LoadOutcome::Loaded(store) | LoadOutcome::Created(store) => store,
            LoadOutcome::Replaced { store, .. } => store,
        }
    }

    #[test]
    fn creates_adds_reloads_and_removes() {
        let folder = TempFolder::new("store");
        let path = folder.0.join("devices.json");
        let mut store = match DeviceStore::load(&path).expect("load") {
            LoadOutcome::Created(store) => store,
            _ => panic!("expected a new store"),
        };
        let device = store.add("Pixel 7").expect("add");

        let reloaded = match DeviceStore::load(&path).expect("reload") {
            LoadOutcome::Loaded(store) => store,
            _ => panic!("expected the saved store"),
        };
        assert_eq!(reloaded.host_id(), store.host_id());
        assert_eq!(reloaded.secret(device.id), Some(device.secret));
        assert_eq!(reloaded.name(device.id), Some("Pixel 7"));

        assert!(store.remove(device.id).expect("remove"));
        assert!(!store.remove(device.id).expect("remove again"));
        let reloaded = loaded(DeviceStore::load(&path).expect("reload"));
        assert!(reloaded.devices().is_empty());
    }

    #[test]
    fn keeps_at_most_max_devices() {
        let folder = TempFolder::new("limit");
        let mut store = loaded(DeviceStore::load(&folder.0.join("devices.json")).expect("load"));
        for index in 0..MAX_DEVICES + 3 {
            store.add(&format!("Phone {index}")).expect("add");
        }
        assert_eq!(store.devices().len(), MAX_DEVICES);
    }

    #[test]
    fn unreadable_file_is_kept_aside_and_replaced() {
        let folder = TempFolder::new("corrupt");
        let path = folder.0.join("devices.json");
        fs::write(&path, "{ not json").expect("write");
        match DeviceStore::load(&path).expect("load") {
            LoadOutcome::Replaced { store, kept_at } => {
                assert!(store.devices().is_empty());
                assert_eq!(fs::read_to_string(kept_at).expect("kept"), "{ not json");
            }
            _ => panic!("expected the file to be replaced"),
        }
    }

    #[test]
    fn damaged_entries_are_skipped() {
        let folder = TempFolder::new("entries");
        let path = folder.0.join("devices.json");
        let text = format!(
            r#"{{"version":1,"host_id":"{}","devices":[
                {{"id":"zz","name":"Bad id","secret":"{}","paired_at":1}},
                {{"id":"{}","name":"Good","secret":"{}","paired_at":2}}
            ]}}"#,
            "ab".repeat(16),
            "cd".repeat(32),
            "01".repeat(16),
            "cd".repeat(32)
        );
        fs::write(&path, text).expect("write");
        let store = match DeviceStore::load(&path).expect("load") {
            LoadOutcome::Loaded(store) => store,
            _ => panic!("expected the file to load"),
        };
        assert_eq!(store.devices().len(), 1);
        assert_eq!(store.devices()[0].name, "Good");
    }
}
