/*
    The text inside the pairing QR code that the PC shows and the phone scans.
    It carries what a person would otherwise type by hand: the PC's name, the
    addresses it listens on and the current 6-digit pairing code. The code still
    goes through the same password-authenticated pairing as a typed one, so a
    photo of an old QR code is useless once the PC rotates its code.
*/

const LINK_PREFIX = "remotecursor://pair?";
const LINK_VERSION = "1";
const CODE_PATTERN = /^\d{6}$/;
const ADDRESS_PATTERN = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3}):(\d{1,5})$/;
const MAX_LINK_LENGTH = 512;
const MAX_ADDRESSES = 8;
const MAX_NAME_LENGTH = 64;
const MAX_OCTET = 255;
const MAX_PORT = 65_535;

export interface PairingLink {
    hostName: string;
    addresses: string[];
    code: string;
}

// Builds the QR text. Returns null when there is nothing a phone could pair with.
export function buildPairingLink(link: PairingLink): string | null {
    const addresses = link.addresses.filter(isAddress).slice(0, MAX_ADDRESSES);
    if (addresses.length === 0 || !CODE_PATTERN.test(link.code)) {
        return null;
    }
    const params = new URLSearchParams({
        v: LINK_VERSION,
        a: addresses.join(","),
        c: link.code,
        n: cleanName(link.hostName),
    });
    return LINK_PREFIX + params.toString();
}

// Reads scanned text. Returns null for anything that is not a valid Remote Cursor pairing code.
export function parsePairingLink(text: string): PairingLink | null {
    if (text.length > MAX_LINK_LENGTH || !text.startsWith(LINK_PREFIX)) {
        return null;
    }
    const params = new URLSearchParams(text.slice(LINK_PREFIX.length));
    const code = params.get("c") ?? "";
    if (params.get("v") !== LINK_VERSION || !CODE_PATTERN.test(code)) {
        return null;
    }
    const addresses = (params.get("a") ?? "").split(",");
    if (addresses.length > MAX_ADDRESSES || !addresses.every(isAddress)) {
        return null;
    }
    const firstAddress = addresses[0];
    if (firstAddress === undefined) {
        return null;
    }
    const hostName = cleanName(params.get("n") ?? "");
    return { hostName: hostName === "" ? firstAddress : hostName, addresses, code };
}

// An IPv4 address with a port, such as 192.168.1.20:47824.
function isAddress(address: string): boolean {
    const match = ADDRESS_PATTERN.exec(address);
    if (match === null) {
        return false;
    }
    const octets = match.slice(1, 5).map(Number);
    const port = Number(match[5]);
    return octets.every((octet) => octet <= MAX_OCTET) && port >= 1 && port <= MAX_PORT;
}

// Drops control characters and keeps the name short enough for one line.
function cleanName(name: string): string {
    return Array.from(name.replace(/\p{Cc}/gu, "").trim()).slice(0, MAX_NAME_LENGTH).join("");
}
