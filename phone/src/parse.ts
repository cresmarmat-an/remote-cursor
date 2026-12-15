// Readers for values loaded from storage, each with a fallback for anything unexpected.

export function numberIn(value: unknown, range: { min: number; max: number }, fallback: number): number {
    return typeof value === "number" && Number.isFinite(value) && value >= range.min && value <= range.max
        ? value
        : fallback;
}

export function oneOf<T>(options: readonly T[], value: unknown, fallback: T): T {
    return options.find((option) => option === value) ?? fallback;
}

export function booleanOr(value: unknown, fallback: boolean): boolean {
    return typeof value === "boolean" ? value : fallback;
}

// The fields of a saved object, or null when the value is not an object.
export function fieldsOf(value: unknown): Record<string, unknown> | null {
    return typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>) : null;
}
