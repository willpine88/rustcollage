export type PrintUnit = 'cm' | 'in'
export type Orientation = 'portrait' | 'landscape'
export type PrintSize = { w: number; h: number; name?: string }

export const PRINT_DPI = 300
export const printSizes: Record<PrintUnit, PrintSize[]> = {
  cm: [{ w: 9, h: 13 }, { w: 10, h: 15 }, { w: 13, h: 18 }, { w: 15, h: 21 }, { w: 20, h: 25 }, { w: 20, h: 30 }, { w: 21, h: 29.7, name: 'A4' }, { w: 10, h: 10 }],
  in: [{ w: 3.5, h: 5 }, { w: 4, h: 6 }, { w: 5, h: 7 }, { w: 8, h: 10 }, { w: 8.5, h: 11 }, { w: 11, h: 14 }, { w: 4, h: 4 }],
}

const number = new Intl.NumberFormat('vi-VN', { useGrouping: false })

export function printLabel({ w, h }: PrintSize) {
  return `${number.format(w)} × ${number.format(h)}`
}

export function printPixels(preset: PrintSize, unit: PrintUnit, orientation: Orientation) {
  const toPixels = (length: number) => Math.round(length * PRINT_DPI / (unit === 'cm' ? 2.54 : 1))
  return orientation === 'portrait'
    ? { w: toPixels(preset.w), h: toPixels(preset.h) }
    : { w: toPixels(preset.h), h: toPixels(preset.w) }
}

function crc32(bytes: Uint8Array) {
  let crc = 0xffffffff
  for (const byte of bytes) {
    crc ^= byte
    for (let i = 0; i < 8; i++) crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0)
  }
  return (crc ^ 0xffffffff) >>> 0
}

export async function withPrintDensity(blob: Blob) {
  const bytes = await blob.arrayBuffer()
  const input = new DataView(bytes)
  const density = new Uint8Array(21)
  const chunk = new DataView(density.buffer)
  const pixelsPerMeter = Math.round(PRINT_DPI / .0254)
  chunk.setUint32(0, 9)
  chunk.setUint32(4, 0x70485973)
  chunk.setUint32(8, pixelsPerMeter)
  chunk.setUint32(12, pixelsPerMeter)
  chunk.setUint8(16, 1)
  chunk.setUint32(17, crc32(density.subarray(4, 17)))

  for (let start = 8; start + 12 <= bytes.byteLength;) {
    const end = start + 12 + input.getUint32(start)
    if (end > bytes.byteLength) break
    const type = input.getUint32(start + 4)
    if (type === 0x70485973 || type === 0x49444154) {
      return new Blob([blob.slice(0, start), density, blob.slice(type === 0x70485973 ? end : start)], { type: 'image/png' })
    }
    start = end
  }
  throw new Error('Không thể đặt độ phân giải in cho ảnh PNG.')
}
