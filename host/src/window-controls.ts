import { getCurrentWindow } from "@tauri-apps/api/window";
import { h } from "../../shared/dom";
import { icon } from "../../shared/icons";

/*
    Minimize, maximize and close for the frameless window. Close asks the window to close,
    which the app turns into hiding it in the tray, just like the system's close button did.
*/

function reportFailure(action: string): (error: unknown) => void {
    return (error: unknown) => {
        console.error(`The window could not ${action}:`, error);
    };
}

export function windowControls(): HTMLElement {
    const appWindow = getCurrentWindow();
    const maximizeButton = h(
        "button",
        {
            className: "window-button",
            attrs: { type: "button", "aria-label": "Maximize", title: "Maximize" },
            onClick: () => void appWindow.toggleMaximize().catch(reportFailure("maximize")),
        },
        [icon("maximize")],
    );

    // The icon and label follow the window, which can also be maximized by a double-click or Win+Up.
    const showMaximized = (maximized: boolean): void => {
        const label = maximized ? "Restore" : "Maximize";
        maximizeButton.replaceChildren(icon(maximized ? "restore" : "maximize"));
        maximizeButton.setAttribute("aria-label", label);
        maximizeButton.title = label;
    };
    const syncMaximized = (): void => {
        appWindow.isMaximized().then(showMaximized, reportFailure("report its size"));
    };
    syncMaximized();
    appWindow.onResized(syncMaximized).catch(reportFailure("watch its size"));

    return h("div", { className: "window-buttons" }, [
        h(
            "button",
            {
                className: "window-button",
                attrs: { type: "button", "aria-label": "Minimize", title: "Minimize" },
                onClick: () => void appWindow.minimize().catch(reportFailure("minimize")),
            },
            [icon("minimize")],
        ),
        maximizeButton,
        h(
            "button",
            {
                className: "window-button close",
                attrs: { type: "button", "aria-label": "Close to the tray", title: "Close to the tray" },
                onClick: () => void appWindow.close().catch(reportFailure("close")),
            },
            [icon("close")],
        ),
    ]);
}
