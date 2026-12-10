import { describe, expect, it } from 'vitest'
import { exportSize } from './geometry'
import { printLabel, printPixels, printSizes, withPrintDensity } from './print'

describe('print sizing at 300 DPI', () => {
  it('uses English decimal separators for fractional size labels', () => {
    expect(printLabel(printSizes.cm[6])).toBe('21 × 29.7')
    expect(printLabel(printSizes.in[0])).toBe('3.5 × 5')
  })

  it('rounds metric pixels separately and swaps dimensions for landscape', () => {
    const size = printSizes.cm[1]
    expect(printPixels(size, 'cm', 'portrait')).toEqual({ w: 1181, h: 1772 })
    expect(printPixels(size, 'cm', 'landscape')).toEqual({ w: 1772, h: 1181 })
    expect(printPixels(printSizes.cm[6], 'cm', 'portrait')).toEqual({ w: 2480, h: 3508 })
  })

  it('uses exact inch conversions, including fractional and square formats', () => {
    expect(printPixels(printSizes.in[0], 'in', 'portrait')).toEqual({ w: 1050, h: 1500 })
    expect(printPixels(printSizes.in[4], 'in', 'landscape')).toEqual({ w: 3300, h: 2550 })
    expect(printPixels(printSizes.in[6], 'in', 'portrait')).toEqual({ w: 1200, h: 1200 })
  })

  it('keeps large print PNGs full size while capping and aligning video', () => {
    expect(exportSize(2480, 3508, false, true)).toEqual({ w: 2480, h: 3508 })
    expect(exportSize(1772, 1181, true, true)).toEqual({ w: 1080, h: 720 })
  })
})

it('adds a valid pHYs chunk before image data and replaces it without duplication', async () => {
  const seed = atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+kv/8AAAAASUVORK5CYII=')
  const png = new Blob([Uint8Array.from(seed, character => character.charCodeAt(0))], { type: 'image/png' })
  const tagged = await withPrintDensity(png)
  const bytes = new Uint8Array(await tagged.arrayBuffer())
  expect([...bytes.subarray(33, 50)]).toEqual([0, 0, 0, 9, 112, 72, 89, 115, 0, 0, 46, 35, 0, 0, 46, 35, 1])
  expect(new TextDecoder().decode(bytes.subarray(58, 62))).toBe('IDAT')
  expect(await (await withPrintDensity(tagged)).arrayBuffer()).toEqual(bytes.buffer)
})
