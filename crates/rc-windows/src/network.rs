use windows::core::Error as WindowsError;
use windows::Win32::Networking::NetworkListManager::{
    INetwork, INetworkListManager, NetworkListManager, NLM_ENUM_NETWORK_CONNECTED,
    NLM_NETWORK_CATEGORY_PUBLIC,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};

#[derive(Debug, thiserror::Error)]
#[error("could not read the network profile: {0}")]
pub struct NetworkCheckError(#[from] WindowsError);

// Undoes CoInitializeEx on every return path.
struct ComScope;

impl Drop for ComScope {
    fn drop(&mut self) {
        // SAFETY: paired with the successful CoInitializeEx that created this value.
        unsafe { CoUninitialize() };
    }
}

/*
    Tells whether any connected network is in the Public profile. The installer only opens
    the firewall for Private and Domain networks, so on a public one the phone cannot reach
    this PC until the user marks the network as private. Call it from a thread that may
    initialise COM, not from the UI thread.
*/
pub fn connected_to_public_network() -> Result<bool, NetworkCheckError> {
    // SAFETY: initialises COM for this thread; ComScope undoes it.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
    let _scope = ComScope;

    // SAFETY: standard COM activation of the Network List Manager.
    let manager: INetworkListManager =
        unsafe { CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL) }?;
    // SAFETY: COM call on a live interface.
    let networks = unsafe { manager.GetNetworks(NLM_ENUM_NETWORK_CONNECTED) }?;
    loop {
        let mut slot: [Option<INetwork>; 1] = [None];
        let mut fetched = 0u32;
        // SAFETY: `slot` and `fetched` outlive the call.
        unsafe { networks.Next(&mut slot, Some(&mut fetched)) }?;
        let [Some(network)] = slot else {
            return Ok(false);
        };
        if fetched == 0 {
            return Ok(false);
        }
        // SAFETY: COM call on a live interface.
        if unsafe { network.GetCategory() }? == NLM_NETWORK_CATEGORY_PUBLIC {
            return Ok(true);
        }
    }
}
