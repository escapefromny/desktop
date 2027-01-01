/** What is behind the bar, as one colour. Pure. */

/** Red, green and blue, each from 0 to 255. */
export interface Color {
    red: number;
    green: number;
    blue: number;
}

/** A picture's pixels: `channels` bytes each, its rows `rowstride` apart. */
export interface Pixels {
    bytes: Uint8Array;
    width: number;
    height: number;
    channels: number;
    rowstride: number;
}

/** The colour all of `p` is together, or null if there is nothing of it. */
export function average(p: Pixels): Color | null {
    const sum = [0, 0, 0];
    for (let y = 0; y < p.height; y++) {
        for (let x = 0; x < p.width; x++) {
            const at = y * p.rowstride + x * p.channels;
            for (let c = 0; c < 3; c++) sum[c] += p.bytes[at + c];
        }
    }
    const [red, green, blue] = sum.map(s => Math.round(s / (p.width * p.height)));
    // Nothing to divide by, or fewer bytes than it says.
    return [red, green, blue].every(Number.isFinite) ? {red, green, blue} : null;
}

export const same = (a: Color | null, b: Color | null): boolean =>
    a === b || (a !== null && b !== null && a.red === b.red && a.green === b.green && a.blue === b.blue);
