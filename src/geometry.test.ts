import { describe, expect, it } from 'vitest'
import { cellRect, coverFit, layouts, ratios } from './geometry'

describe('layout geometry', () => {
  it('partitions the frame for every template without overlap', () => {
    for (const { cells } of layouts) {
      expect(cells.reduce((area, { w, h }) => area + w * h, 0)).toBeCloseTo(1)
      for (const [i, a] of cells.entries()) {
        expect(Math.min(a.x, a.y)).toBeGreaterThanOrEqual(0)
        expect(Math.max(a.x + a.w, a.y + a.h)).toBeLessThanOrEqual(1)
        for (const b of cells.slice(i + 1)) {
          const x = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)
          const y = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y)
          expect(Math.min(x, y)).toBeLessThanOrEqual(0.000001)
        }
      }
    }
  })

  it('keeps the same inset and gutter in every aspect ratio', () => {
    for (const { w, h } of ratios) {
      const g = 10
      const [left, right] = layouts[0].cells.map(cell => cellRect(cell, w * 100, h * 100, g))
      expect(left.x).toBe(g)
      expect(left.y).toBe(g)
      expect(right.x - (left.x + left.w)).toBeCloseTo(g)
      expect(w * 100 - (right.x + right.w)).toBeCloseTo(g)
      expect(h * 100 - (left.y + left.h)).toBeCloseTo(g)
    }
  })
})

describe('coverFit', () => {
  it('centers a wide image without distorting or letterboxing', () => {
    expect(coverFit(800, 400, 300, 300, 1, 0, 0)).toEqual({ x: -150, y: 0, w: 600, h: 300 })
  })

  it('clamps panning to cover the slot when zoomed', () => {
    const topRight = coverFit(400, 800, 300, 300, 2, 1.5, -4)
    expect(topRight).toEqual({ x: -0, y: -900, w: 600, h: 1200 })
  })
})
