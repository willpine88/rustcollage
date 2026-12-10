export type Rect = { x: number; y: number; w: number; h: number }
const box = (x: number, y: number, w: number, h: number): Rect => ({ x, y, w, h })
const grid = (cols: number, rows: number) =>
  Array.from({ length: cols * rows }, (_, i) => box(i % cols / cols, Math.floor(i / cols) / rows, 1 / cols, 1 / rows))

export const layouts = [
  { name: 'Side by side', cells: grid(2, 1) },
  { name: 'Top and bottom', cells: grid(1, 2) },
  { name: 'Featured left', cells: [box(0, 0, .6, 1), box(.6, 0, .4, .5), box(.6, .5, .4, .5)] },
  { name: 'Featured top', cells: [box(0, 0, 1, .6), box(0, .6, .5, .4), box(.5, .6, .5, .4)] },
  { name: 'Three columns', cells: grid(3, 1) },
  { name: '2 × 2 grid', cells: grid(2, 2) },
  { name: 'One above, three below', cells: [box(0, 0, 1, .58), ...grid(3, 1).map(c => box(c.x, .58, c.w, .42))] },
  { name: 'One large, four small', cells: [box(0, 0, .55, 1), ...grid(2, 2).map(c => box(.55 + c.x * .45, c.y, c.w * .45, c.h))] },
  { name: '3 × 2 grid', cells: grid(3, 2) },
  { name: '2 × 3 grid', cells: grid(2, 3) },
  { name: '3 × 3 grid', cells: grid(3, 3) },
  { name: 'Featured center', cells: [box(.24, 0, .52, 1), box(0, 0, .24, .5), box(0, .5, .24, .5), box(.76, 0, .24, .5), box(.76, .5, .24, .5)] },
]

export const ratios = [
  { name: '1:1', w: 1, h: 1 }, { name: '4:5', w: 4, h: 5 },
  { name: '9:16', w: 9, h: 16 }, { name: '16:9', w: 16, h: 9 },
]

export function exportSize(w: number, h: number, video: boolean, print = false) {
  if (print) {
    if (!video) return { w, h }
    const fit = (length: number) => Math.round(length * 540 / Math.max(w, h)) * 2
    return { w: fit(w), h: fit(h) }
  }
  const unit = video ? 2 : 1
  const multiplier = Math.floor((video ? 1080 : 2160) / Math.max(w, h) / unit) * unit
  return { w: w * multiplier, h: h * multiplier }
}

export function cellRect(cell: Rect, width: number, height: number, gap: number): Rect {
  const innerW = width - gap, innerH = height - gap
  return box(cell.x * innerW + gap, cell.y * innerH + gap, cell.w * innerW - gap, cell.h * innerH - gap)
}

export const clampPan = (n: number) => Math.max(-1, Math.min(1, n))
export const quarterTurn = (rotation: number) => rotation % 180 !== 0

export function coverFit(sourceW: number, sourceH: number, w: number, h: number, zoom: number, panX: number, panY: number): Rect {
  const scale = Math.max(w / sourceW, h / sourceH) * zoom
  const sw = sourceW * scale, sh = sourceH * scale
  return box((w - sw) / 2 * (1 - clampPan(panX)), (h - sh) / 2 * (1 - clampPan(panY)), sw, sh)
}
