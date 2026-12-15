/*
    The phone app's state and navigation: which screen shows, the connection to the PC,
    the user's settings, and reconnecting when Wi-Fi drops for a moment.
*/

import { api, asFailure, type LinkFailure, type LinkStateEvent, type PairedHost, type PcLocks } from "./api";
import { retryDelay } from "./reconnect";
import { applyCorners } from "../../shared/corners";
import { InputSender } from "./sender";
import { defaultSettings, parseSettings, phoneNameFromUserAgent, type Orientation, type Settings } from "./settings";
import { afterCheck, afterInstallStart, errorMessage, pendingUpdate, type UpdateStatus } from "./updates";

const SETTINGS_KEY = "remote-cursor.settings";

export type Screen =
    | { kind: "hosts" }
    | { kind: "address" }
    | { kind: "pair"; name: string; address: string }
    | { kind: "control" }
    | { kind: "settings" };

export interface ScreenView {
    element: HTMLElement;
    // Called when the connection, round-trip time or PC notices change.
    update?: () => void;
    dispose?: () => void;
}

export type ScreenBuilder = (app: App, screen: Screen) => ScreenView;

export type LinkPhase = "idle" | "connecting" | "connected" | "reconnecting" | "closed";

export interface LinkView {
    phase: LinkPhase;
    hostId: string | null;
    hostName: string | null;
    failure: LinkFailure | null;
}

const NO_LOCKS: PcLocks = { capsLock: false, numLock: false, scrollLock: false };

/*
    Android also pushes these values whenever the system bars or keyboard change; reading
    them at start and on resize covers pushes made before the page loaded. Elsewhere the
    values are zero.
*/
function applySafeArea(): void {
    api.safeArea()
        .then((area) => {
            const style = document.documentElement.style;
            style.setProperty("--sys-top", `${area.top}px`);
            style.setProperty("--sys-right", `${area.right}px`);
            style.setProperty("--sys-bottom", `${area.bottom}px`);
            style.setProperty("--sys-left", `${area.left}px`);
        })
        .catch(() => undefined);
}

export class App {
    settings: Settings;
    link: LinkView = { phase: "idle", hostId: null, hostName: null, failure: null };
    roundTripMs: number | null = null;
    elevatedWindow = false;
    pcLocks: PcLocks = NO_LOCKS;
    updateStatus: UpdateStatus = { kind: "unknown" };
    // Set when the saved settings could not be written, so the screen can say so once.
    settingsWarning: string | null = null;
    readonly sender: InputSender;

    private readonly stack: Screen[] = [{ kind: "hosts" }];
    private view: ScreenView | null = null;
    private retryAttempt = 0;
    private retryTimer: number | null = null;
    // True while a connect or pair call runs; its own result decides what happens.
    private inFlight = false;

    constructor(
        private readonly root: HTMLElement,
        private readonly build: ScreenBuilder,
    ) {
        this.settings = parseSettings(
            localStorage.getItem(SETTINGS_KEY),
            defaultSettings(phoneNameFromUserAgent(navigator.userAgent)),
        );
        applyCorners(this.settings.corners, document.documentElement);
        // Failures show up as link events, which update the screen.
        this.sender = new InputSender(
            (events) => api.sendInput(events),
            (run) => window.requestAnimationFrame(run),
            () => undefined,
        );
    }

    async start(): Promise<void> {
        await api.onLinkState((event) => this.onLinkState(event));
        await api.onRoundTrip((millis) => {
            this.roundTripMs = millis;
            this.view?.update?.();
        });
        await api.onPcNotice((notice) => {
            this.elevatedWindow = notice.elevatedWindow;
            this.view?.update?.();
        });
        await api.onPcLocks((locks) => {
            this.pcLocks = locks;
            this.view?.update?.();
        });
        window.addEventListener("popstate", () => this.back());
        document.addEventListener("visibilitychange", () => this.onVisibilityChange());
        this.applyOrientation(this.settings.orientation);
        applySafeArea();
        window.addEventListener("resize", applySafeArea);
        this.render();
        void this.checkForUpdate();
    }

    get screen(): Screen {
        return this.stack[this.stack.length - 1] ?? { kind: "hosts" };
    }

    // Opens a screen on top of the current one; the phone's Back button returns.
    open(screen: Screen): void {
        this.stack.push(screen);
        history.pushState({ depth: this.stack.length }, "");
        this.render();
    }

    // Replaces the current screen, so Back skips it.
    replace(screen: Screen): void {
        this.stack[this.stack.length - 1] = screen;
        this.render();
    }

    // Goes back through the browser history, which ends up in `back` below.
    goBack(): void {
        if (this.stack.length > 1) {
            history.back();
        }
    }

    saveSettings(settings: Settings): void {
        const orientationChanged = settings.orientation !== this.settings.orientation;
        this.settings = settings;
        try {
            localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
            this.settingsWarning = null;
        } catch {
            // The change still applies until the app closes.
            this.settingsWarning = "The phone is out of space, so settings won't be kept after the app closes.";
        }
        if (orientationChanged) {
            this.applyOrientation(settings.orientation);
        }
        applyCorners(settings.corners, document.documentElement);
    }

    // Asks GitHub for a newer release. Quiet on failure at startup; the Settings screen shows it.
    async checkForUpdate(): Promise<void> {
        if (this.updateStatus.kind === "checking" || this.updateStatus.kind === "downloading") {
            return;
        }
        this.setUpdateStatus({ kind: "checking" });
        try {
            this.setUpdateStatus(afterCheck(await api.checkUpdate()));
        } catch (error: unknown) {
            this.setUpdateStatus({ kind: "checkFailed", message: errorMessage(error, "The update check failed.") });
        }
    }

    // Downloads the update, checks it, and opens Android's installer.
    async installUpdate(): Promise<void> {
        const update = pendingUpdate(this.updateStatus);
        if (update === null || this.updateStatus.kind === "downloading") {
            return;
        }
        this.setUpdateStatus({ kind: "downloading", update });
        try {
            this.setUpdateStatus(afterInstallStart(update, await api.installUpdate()));
        } catch (error: unknown) {
            this.setUpdateStatus({
                kind: "installFailed",
                update,
                message: errorMessage(error, "The update could not be downloaded."),
            });
        }
    }

    dismissUpdate(): void {
        const update = pendingUpdate(this.updateStatus);
        if (update !== null && this.updateStatus.kind !== "downloading") {
            this.setUpdateStatus({ kind: "dismissed", update });
        }
    }

    private setUpdateStatus(status: UpdateStatus): void {
        this.updateStatus = status;
        this.view?.update?.();
    }

    private applyOrientation(orientation: Orientation): void {
        // Only the Android build can lock the screen; elsewhere this is a no-op.
        api.setOrientation(orientation).catch(() => undefined);
    }

    async connectTo(host: PairedHost): Promise<void> {
        this.cancelRetry();
        if (this.screen.kind !== "control") {
            this.open({ kind: "control" });
        }
        await this.attempt(host, "connecting");
    }

    // Pairs and connects; on success the control screen takes the place of the pairing screen.
    async pair(address: string, code: string): Promise<LinkFailure | null> {
        this.cancelRetry();
        this.inFlight = true;
        try {
            const host = await api.pair(address, code, this.settings.phoneName);
            this.link = { phase: "connected", hostId: host.hostId, hostName: host.name, failure: null };
            this.replace({ kind: "control" });
            return null;
        } catch (error: unknown) {
            this.link = { phase: "idle", hostId: null, hostName: null, failure: null };
            return asFailure(error);
        } finally {
            this.inFlight = false;
        }
    }

    // Ends the connection at the user's request and returns to the PC list.
    disconnect(): void {
        this.cancelRetry();
        this.sender.clear();
        this.link = { phase: "idle", hostId: null, hostName: null, failure: null };
        void api.disconnect();
        if (this.screen.kind === "control") {
            this.goBack();
        }
    }

    retryNow(): void {
        const hostId = this.link.hostId;
        if (hostId === null) {
            return;
        }
        void this.reconnect(hostId, true);
    }

    private back(): void {
        if (this.stack.length > 1) {
            const leaving = this.stack.pop();
            if (leaving?.kind === "control") {
                this.cancelRetry();
                this.sender.clear();
                this.link = { phase: "idle", hostId: null, hostName: null, failure: null };
                void api.disconnect();
            }
        }
        this.render();
    }

    private render(): void {
        this.view?.dispose?.();
        this.view = this.build(this, this.screen);
        this.root.replaceChildren(this.view.element);
    }

    private onLinkState(event: LinkStateEvent): void {
        if (event.state === "connected") {
            this.retryAttempt = 0;
            this.link = { phase: "connected", hostId: event.hostId, hostName: event.hostName, failure: null };
        } else if (event.state === "closed" && !this.inFlight && this.link.phase === "connected") {
            // A connect or pair in progress reports its own failure; this is a session that ended.
            this.sender.clear();
            this.elevatedWindow = false;
            this.pcLocks = NO_LOCKS;
            this.roundTripMs = null;
            const failure = event.failure;
            if (failure !== null && this.link.hostId !== null && isTransient(failure)) {
                this.scheduleRetry(this.link.hostId, failure);
            } else {
                this.link = { ...this.link, phase: "closed", failure };
            }
        }
        this.view?.update?.();
    }

    // Connects to a paired PC and handles the outcome.
    private async attempt(host: PairedHost, phase: "connecting" | "reconnecting"): Promise<void> {
        this.link = { phase, hostId: host.hostId, hostName: host.name, failure: this.link.failure };
        this.view?.update?.();
        this.inFlight = true;
        let failure: LinkFailure | null = null;
        try {
            const hostName = await api.connect(host.hostId, this.settings.phoneName);
            this.retryAttempt = 0;
            this.link = { phase: "connected", hostId: host.hostId, hostName, failure: null };
        } catch (error: unknown) {
            failure = asFailure(error);
        } finally {
            this.inFlight = false;
        }
        if (failure === null) {
            this.view?.update?.();
            return;
        }
        if (failure.kind === "forgotten") {
            // The PC dropped this phone; the only way back is pairing again.
            this.link = { phase: "idle", hostId: null, hostName: null, failure: null };
            this.replace({ kind: "pair", name: host.name, address: host.lastAddress });
            return;
        }
        if (phase === "reconnecting" && isTransient(failure)) {
            this.scheduleRetry(host.hostId, failure);
        } else {
            this.link = { ...this.link, phase: "closed", failure };
        }
        this.view?.update?.();
    }

    private scheduleRetry(hostId: string, failure: LinkFailure): void {
        const delay = retryDelay(this.retryAttempt);
        if (delay === null || this.screen.kind !== "control") {
            this.link = { ...this.link, phase: "closed", failure };
            return;
        }
        this.retryAttempt += 1;
        this.link = { ...this.link, phase: "reconnecting", failure };
        this.retryTimer = window.setTimeout(() => void this.reconnect(hostId, false), delay);
    }

    private async reconnect(hostId: string, byUser: boolean): Promise<void> {
        this.retryTimer = null;
        if (byUser) {
            this.retryAttempt = 0;
        }
        let hosts: PairedHost[];
        try {
            hosts = await api.pairedHosts();
        } catch (error: unknown) {
            this.link = { ...this.link, phase: "closed", failure: asFailure(error) };
            this.view?.update?.();
            return;
        }
        const host = hosts.find((known) => known.hostId === hostId);
        if (host === undefined || this.screen.kind !== "control") {
            this.link = { ...this.link, phase: "closed" };
            this.view?.update?.();
            return;
        }
        await this.attempt(host, byUser ? "connecting" : "reconnecting");
    }

    private cancelRetry(): void {
        if (this.retryTimer !== null) {
            window.clearTimeout(this.retryTimer);
            this.retryTimer = null;
        }
        this.retryAttempt = 0;
    }

    // Coming back to the app after the connection dropped in the background reconnects.
    private onVisibilityChange(): void {
        if (document.visibilityState === "visible" && this.updateStatus.kind === "needsPermission") {
            // Back from Android's "install unknown apps" page: try the installer again.
            void this.installUpdate();
        }
        if (document.visibilityState !== "visible" || this.screen.kind !== "control") {
            return;
        }
        if (this.link.phase === "closed" && this.link.failure !== null && isTransient(this.link.failure)) {
            this.retryNow();
        }
    }
}

// Failures that a retry can fix: Wi-Fi dropped, or the PC was briefly out of reach.
function isTransient(failure: LinkFailure): boolean {
    return failure.kind === "lost" || failure.kind === "unreachable";
}
