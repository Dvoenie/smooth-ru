use windows::Networking::Connectivity::NetworkInformation;
use windows::Networking::NetworkOperators::{NetworkOperatorTetheringManager, TetheringCapability, TetheringOperationStatus, TetheringOperationalState};

pub const PAGE: &str = "ms-settings:network-mobilehotspot";

fn manager() -> Option<NetworkOperatorTetheringManager> {
    let shared = NetworkInformation::GetInternetConnectionProfile().ok()?;
    let can = NetworkOperatorTetheringManager::GetTetheringCapabilityFromConnectionProfile(&shared).ok()?;
    (can == TetheringCapability::Enabled).then(|| NetworkOperatorTetheringManager::CreateFromConnectionProfile(&shared).ok())?
}
pub fn on() -> Option<bool> {
    match manager()?.TetheringOperationalState().ok()? {
        TetheringOperationalState::On => Some(true),
        TetheringOperationalState::Off => Some(false),
        _ => None,
    }
}
pub fn switch(on: bool) -> bool {
    let done = |m: NetworkOperatorTetheringManager| if on { m.StartTetheringAsync() } else { m.StopTetheringAsync() }?.join()?.Status();
    manager().is_some_and(|m| done(m) == Ok(TetheringOperationStatus::Success))
}
