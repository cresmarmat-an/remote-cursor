use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use rc_protocol::{
    decode_hex, encode_hex, is_valid_name, DeviceId, PairGrant, DEVICE_ID_LEN, DEVICE_SECRET_LEN,
};
use rc_store::{move_aside, read_if_present, unix_now, write_atomically};
use serde::{Deserialize, Serialize};

// PCs remembered at most; pairing another one forgets the one used longest ago.
pub const MAX_HOSTS: usize = 16;
const FILE_VERSION: u32 = 1;
const HOST_ID_LEN: usize = 16;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("could not read or write {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("could not encode the paired PCs: {0}")]
    Encode(#[from] serde_json::Error),
}

// A PC this phone has paired with. The secret never leaves the Rust side.
#[derive(Clone, PartialEq, Eq)]
pub struct PairedHost {
    pub host_id: [u8; HOST_ID_LEN],
    pub name: String,
    pub device_id: DeviceId,
    pub secret: [u8; DEVICE_SECRET_LEN],
    pub last_address: SocketAddr,
    pub last_used: u64,
}

#[derive(Serialize, Deserialize)]
struct StoredFile {
    version: u32,
    hosts: Vec<StoredHost>,
}

#[derive(Serialize, Deserialize)]
struct StoredHost {
    host_id: String,
    name: String,
    device_id: String,
    secret: String,
    last_address: String,
    last_used: u64,
}

// The paired PCs, kept as JSON in the app's private data folder.
pub struct HostStore {
    path: PathBuf,
    hosts: Vec<PairedHost>,
}

pub enum LoadOutcome {
    Loaded(HostStore),
    // The file could not be read as a host list; it was renamed and kept beside the new one.
    Replaced(HostStore),
}

impl HostStore {
    pub fn load(path: &Path) -> Result<LoadOutcome, StoreError> {
        let io_error = |source| StoreError::Io {
            path: path.to_owned(),
            source,
        };
        let Some(text) = read_if_present(path).map_err(io_error)? else {
            return Ok(LoadOutcome::Loaded(HostStore::empty(path)));
        };
        if let Some(hosts) = parse(&text) {
            return Ok(LoadOutcome::Loaded(HostStore {
                path: path.to_owned(),
                hosts,
            }));
        }
        move_aside(path).map_err(io_error)?;
        Ok(LoadOutcome::Replaced(HostStore::empty(path)))
    }

    // An empty list that saves to `path`; used when the saved list could not be loaded.
    pub fn empty(path: &Path) -> HostStore {
        HostStore {
            path: path.to_owned(),
            hosts: Vec::new(),
        }
    }

    // Most recently used first.
    pub fn hosts(&self) -> &[PairedHost] {
        &self.hosts
    }

    pub fn get(&self, host_id: [u8; HOST_ID_LEN]) -> Option<&PairedHost> {
        self.hosts.iter().find(|host| host.host_id == host_id)
    }

    // Saves a new pairing, replacing any older pairing with the same PC.
    pub fn add(
        &mut self,
        grant: &PairGrant,
        address: SocketAddr,
    ) -> Result<PairedHost, StoreError> {
        let host = PairedHost {
            host_id: grant.host_id,
            name: grant.host_name.clone(),
            device_id: grant.device_id,
            secret: grant.device_secret,
            last_address: address,
            last_used: unix_now(),
        };
        let mut hosts: Vec<PairedHost> = self
            .hosts
            .iter()
            .filter(|known| known.host_id != host.host_id)
            .cloned()
            .collect();
        hosts.insert(0, host.clone());
        hosts.truncate(MAX_HOSTS);
        self.replace(hosts)?;
        Ok(host)
    }

    // Records a successful connection, moving the PC to the top of the list.
    pub fn mark_used(
        &mut self,
        host_id: [u8; HOST_ID_LEN],
        address: SocketAddr,
        name: &str,
    ) -> Result<(), StoreError> {
        let Some(index) = self.hosts.iter().position(|host| host.host_id == host_id) else {
            return Ok(());
        };
        let mut hosts = self.hosts.clone();
        let mut host = hosts.remove(index);
        host.last_address = address;
        host.last_used = unix_now();
        // The PC's name can change; keep the one it gave in this handshake.
        if is_valid_name(name) {
            name.clone_into(&mut host.name);
        }
        hosts.insert(0, host);
        self.replace(hosts)
    }

    // Returns false when no PC has that id.
    pub fn remove(&mut self, host_id: [u8; HOST_ID_LEN]) -> Result<bool, StoreError> {
        let hosts: Vec<PairedHost> = self
            .hosts
            .iter()
            .filter(|host| host.host_id != host_id)
            .cloned()
            .collect();
        if hosts.len() == self.hosts.len() {
            return Ok(false);
        }
        self.replace(hosts)?;
        Ok(true)
    }

    // Saves first, so memory never shows a change the file does not have.
    fn replace(&mut self, hosts: Vec<PairedHost>) -> Result<(), StoreError> {
        let file = StoredFile {
            version: FILE_VERSION,
            hosts: hosts
                .iter()
                .map(|host| StoredHost {
                    host_id: encode_hex(&host.host_id),
                    name: host.name.clone(),
                    device_id: host.device_id.to_hex(),
                    secret: encode_hex(&host.secret),
                    last_address: host.last_address.to_string(),
                    last_used: host.last_used,
                })
                .collect(),
        };
        let text = serde_json::to_string_pretty(&file)?;
        write_atomically(&self.path, &text).map_err(|source| StoreError::Io {
            path: self.path.clone(),
            source,
        })?;
        self.hosts = hosts;
        Ok(())
    }
}

// Returns `None` when the file is not a host list of a version we know.
fn parse(text: &str) -> Option<Vec<PairedHost>> {
    let file: StoredFile = serde_json::from_str(text).ok()?;
    if file.version != FILE_VERSION {
        return None;
    }
    let hosts = file
        .hosts
        .into_iter()
        .take(MAX_HOSTS)
        // One damaged entry only loses that PC, not the whole list.
        .filter_map(|stored| {
            if !is_valid_name(&stored.name) {
                return None;
            }
            Some(PairedHost {
                host_id: decode_hex::<HOST_ID_LEN>(&stored.host_id)?,
                name: stored.name,
                device_id: DeviceId(decode_hex::<DEVICE_ID_LEN>(&stored.device_id)?),
                secret: decode_hex::<DEVICE_SECRET_LEN>(&stored.secret)?,
                last_address: stored.last_address.parse().ok()?,
                last_used: stored.last_used,
            })
        })
        .collect();
    Some(hosts)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new() -> TempFolder {
            let mut suffix = [0u8; 8];
            getrandom::fill(&mut suffix).expect("random");
            TempFolder(std::env::temp_dir().join(format!("rc-phone-{}", encode_hex(&suffix))))
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _removed = fs::remove_dir_all(&self.0);
        }
    }

    fn grant(host_byte: u8, name: &str) -> PairGrant {
        PairGrant {
            device_id: DeviceId([host_byte; DEVICE_ID_LEN]),
            device_secret: [host_byte; DEVICE_SECRET_LEN],
            host_id: [host_byte; HOST_ID_LEN],
            host_name: name.to_owned(),
        }
    }

    fn loaded(outcome: LoadOutcome) -> HostStore {
        match outcome {
            LoadOutcome::Loaded(store) => store,
            LoadOutcome::Replaced(store) => store,
        }
    }

    fn address(last: u8) -> SocketAddr {
        SocketAddr::from(([192, 168, 1, last], 47824))
    }

    #[test]
    fn saves_reloads_orders_and_removes() {
        let folder = TempFolder::new();
        let path = folder.0.join("hosts.json");
        let mut store = loaded(HostStore::load(&path).expect("load"));
        store.add(&grant(1, "Desk"), address(10)).expect("add");
        store.add(&grant(2, "Laptop"), address(11)).expect("add");
        store
            .mark_used([1; HOST_ID_LEN], address(12), "Desk")
            .expect("used");

        let reloaded = loaded(HostStore::load(&path).expect("reload"));
        let names: Vec<&str> = reloaded
            .hosts()
            .iter()
            .map(|host| host.name.as_str())
            .collect();
        assert_eq!(names, ["Desk", "Laptop"]);
        let desk = reloaded.get([1; HOST_ID_LEN]).expect("desk");
        assert_eq!(desk.last_address, address(12));
        assert_eq!(desk.secret, [1; DEVICE_SECRET_LEN]);

        assert!(store.remove([2; HOST_ID_LEN]).expect("remove"));
        assert!(!store.remove([2; HOST_ID_LEN]).expect("remove again"));
        assert_eq!(
            loaded(HostStore::load(&path).expect("reload"))
                .hosts()
                .len(),
            1
        );
    }

    #[test]
    fn pairing_again_replaces_the_old_pairing() {
        let folder = TempFolder::new();
        let mut store = loaded(HostStore::load(&folder.0.join("hosts.json")).expect("load"));
        store.add(&grant(1, "Desk"), address(10)).expect("add");
        let mut again = grant(1, "Desk renamed");
        again.device_secret = [9; DEVICE_SECRET_LEN];
        store.add(&again, address(10)).expect("add again");
        assert_eq!(store.hosts().len(), 1);
        assert_eq!(store.hosts()[0].secret, [9; DEVICE_SECRET_LEN]);
    }

    #[test]
    fn keeps_at_most_max_hosts() {
        let folder = TempFolder::new();
        let mut store = loaded(HostStore::load(&folder.0.join("hosts.json")).expect("load"));
        for index in 0..MAX_HOSTS + 2 {
            let byte = u8::try_from(index).expect("small");
            store.add(&grant(byte, "PC"), address(byte)).expect("add");
        }
        assert_eq!(store.hosts().len(), MAX_HOSTS);
        assert_eq!(
            store.hosts()[0].host_id,
            [u8::try_from(MAX_HOSTS + 1).expect("small"); HOST_ID_LEN]
        );
    }

    #[test]
    fn unreadable_file_is_kept_aside() {
        let folder = TempFolder::new();
        let path = folder.0.join("hosts.json");
        fs::create_dir_all(&folder.0).expect("folder");
        fs::write(&path, "[]").expect("write");
        match HostStore::load(&path).expect("load") {
            LoadOutcome::Replaced(store) => {
                assert!(store.hosts().is_empty());
                let kept = fs::read_dir(&folder.0)
                    .expect("list")
                    .filter_map(Result::ok)
                    .find(|entry| entry.file_name().to_string_lossy().contains("unreadable"))
                    .expect("kept file");
                assert_eq!(fs::read_to_string(kept.path()).expect("kept"), "[]");
            }
            LoadOutcome::Loaded(_) => panic!("expected the file to be replaced"),
        }
    }
}
