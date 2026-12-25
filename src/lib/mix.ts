// The Mixer's sums: a separated song is one file of four parts (stems.rs), which mpv adds up at the levels chosen here.

/** In the order the file has them. */
export const PARTS = ['vocals', 'drums', 'bass', 'other'] as const
/** How far up each part's fader is, 0 to 1. */
export type Levels = [number, number, number, number]

export const FULL: Levels = [1, 1, 1, 1]
export const KARAOKE: Levels = [0, 1, 1, 1]
export const VOCALS: Levels = [1, 0, 0, 0]
export const same = (a: Levels, b: Levels) => a.every((v, i) => Math.abs(v - b[i]) < 0.005)

/** Parts are kept this much quieter than they are (stems.rs ROOM). */
const ROOM = Math.SQRT1_2
/** mpv's filter for them (mpv.rs MIX is the same text, and the only one it lets through). */
export const MIX = 'asplit=4[a][b][c][d];[a]pan=stereo|c0=c0|c1=c1[v];[b]pan=stereo|c0=c2|c1=c3[r];[c]pan=stereo|c0=c4|c1=c5[s];[d]pan=stereo|c0=c6|c1=c7[o];[v][r][s][o]amix=inputs=4:normalize=0:weights='

/** How loud each part is with its fader there. The ear hears a tenth of the power as half as loud: half way down is a
 *  quarter (−12 dB). */
export const gains = (l: Levels) => l.map((v) => Math.min(1, Math.max(0, v || 0)) ** 2) as Levels
export const weights = (l: Levels) => gains(l).map((g) => String(+(g / ROOM).toFixed(4))).join(' ')
export const mixFilter = (l: Levels) => `@stems:lavfi=[${MIX}${weights(l)}]`
