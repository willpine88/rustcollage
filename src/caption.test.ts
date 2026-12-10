import { describe, expect, it } from 'vitest'
import { layoutCaption } from './caption'

const measure = (text: string, size: number) => [...text].length * size

describe('caption layout', () => {
  it('wraps a Vietnamese caption at spaces without stretching any glyphs', () => {
    const out = layoutCaption('Một ngày đẹp ở Việt Nam', 10, 85, measure)
    expect(out.lines).toEqual(['Một ngày', 'đẹp ở', 'Việt Nam'])
    expect(out.size).toBe(10)
  })

  it('uniformly reduces text size until a long unbroken line fits in three rows', () => {
    const text = 'W'.repeat(60)
    const out = layoutCaption(text, 20, 150, measure)
    expect(out.lines.length).toBeLessThanOrEqual(3)
    expect(out.lines.join('')).toBe(text)
    expect(out.size).toBeLessThan(20)
    expect(out.lines.every(line => measure(line, out.size) <= 150)).toBe(true)
  })
})
