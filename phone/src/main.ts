import { h, required } from "../../shared/dom";
import { App, type Screen, type ScreenView } from "./app";
import { addressScreen } from "./screens/address";
import { controlScreen } from "./screens/control";
import { hostsScreen } from "./screens/hosts";
import { pairScreen } from "./screens/pair";
import { settingsScreen } from "./screens/settings";

function build(app: App, screen: Screen): ScreenView {
    switch (screen.kind) {
        case "hosts":
            return hostsScreen(app);
        case "address":
            return addressScreen(app);
        case "pair":
            return pairScreen(app, screen.name, screen.address);
        case "control":
            return controlScreen(app);
        case "settings":
            return settingsScreen(app);
    }
}

const root = required("app", HTMLElement);
new App(root, build).start().catch((error: unknown) => {
    root.replaceChildren(
        h("div", { className: "screen" }, [
            h("p", { className: "notice bad", text: `Remote Cursor could not start: ${String(error)}` }),
        ]),
    );
});
