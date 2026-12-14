// When to try again after a connection drops on its own: quickly at first, then less often.
export const RETRY_DELAYS_MS: readonly number[] = [300, 1000, 2500, 5000];

// The wait before the given retry (counting from 0), or null when it is time to stop.
export function retryDelay(attempt: number): number | null {
    return RETRY_DELAYS_MS[attempt] ?? null;
}
