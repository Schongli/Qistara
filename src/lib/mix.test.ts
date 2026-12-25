import { describe, expect, it } from 'vitest'
import mpv from '../../src-tauri/src/mpv.rs?raw'
import stems from '../../src-tauri/src/stems.rs?raw'
import { FULL, KARAOKE, MIX, mixFilter, same, weights, type Levels } from './mix'

describe('the mix', () => {
  it('gives every part back as loud as it was, and none of what is all the way down', () => {
    expect(weights(FULL)).toBe('1.4142 1.4142 1.4142 1.4142')
    expect(weights(KARAOKE)).toBe('0 1.4142 1.4142 1.4142')
    // half way down is a quarter
    expect(weights([0.5, 1, 1, 0])).toBe('0.3536 1.4142 1.4142 0')
  })
  it('never sends mpv what is not a level', () => {
    expect(weights([NaN, 7, -3, 1] as Levels)).toBe('0 1.4142 0 1.4142')
    expect(weights([1e-9, 1, 1, 1])).toBe('0 1.4142 1.4142 1.4142')
  })
  it('is the filter Rust lets through', () => {
    const rust = mpv.match(/pub const MIX: &str = "([^"]+)"/)![1]
    expect(MIX).toBe(rust)
    expect(mixFilter(FULL)).toBe(`@stems:lavfi=[${rust}1.4142 1.4142 1.4142 1.4142]`)
    // a comma would split mpv's list of filters
    expect(MIX).not.toContain(',')
    const room = stems.match(/const ROOM: f32 = std::f32::consts::(\w+)/)![1]
    expect(room).toBe('FRAC_1_SQRT_2')
  })
  it('knows a preset by its levels', () => {
    expect(same([0.001, 1, 1, 1], KARAOKE)).toBe(true)
    expect(same([0.2, 1, 1, 1], KARAOKE)).toBe(false)
  })
})
