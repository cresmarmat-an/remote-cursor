// Mirrors StateView in host/src-tauri/src/state.rs. Keep the two in step.

export interface ConnectedView {
    deviceId: string;
    deviceName: string;
    since: number;
}

export interface DeviceView {
    id: string;
    name: string;
    pairedAt: number;
}

export interface ActivityView {
    at: number;
    text: string;
}

export interface StateView {
    fatalError: string | null;
    hostName: string;
    addresses: string[];
    port: number | null;
    discoveryError: string | null;
    pairingCode: string | null;
    pairingLocked: boolean;
    connected: ConnectedView | null;
    devices: DeviceView[];
    publicNetwork: boolean;
    protectedWindow: boolean;
    activity: ActivityView[];
}
