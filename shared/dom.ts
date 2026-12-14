/*
    A tiny element builder used by both apps. Text always goes in through textContent,
    so names that come from other devices can never inject markup.
*/
export type Child = Node | string | null | undefined | false;

export interface ElementOptions {
    className?: string;
    text?: string;
    attrs?: Readonly<Record<string, string>>;
    onClick?: () => void;
}

export function h<K extends keyof HTMLElementTagNameMap>(
    tag: K,
    options: ElementOptions = {},
    children: readonly Child[] = [],
): HTMLElementTagNameMap[K] {
    const element = document.createElement(tag);
    if (options.className !== undefined) {
        element.className = options.className;
    }
    if (options.text !== undefined) {
        element.textContent = options.text;
    }
    for (const [name, value] of Object.entries(options.attrs ?? {})) {
        element.setAttribute(name, value);
    }
    if (options.onClick !== undefined) {
        element.addEventListener("click", options.onClick);
    }
    for (const child of children) {
        if (child === null || child === undefined || child === false) {
            continue;
        }
        element.append(child);
    }
    return element;
}

// Looks up an element that the page's HTML is required to have.
export function required<T extends HTMLElement>(id: string, kind: new () => T): T {
    const element = document.getElementById(id);
    if (!(element instanceof kind)) {
        throw new Error(`The page is missing #${id}.`);
    }
    return element;
}
