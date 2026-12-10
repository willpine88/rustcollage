type Measure = (text: string, size: number) => number

function linesFor(text: string, size: number, maxWidth: number, measure: Measure) {
  const lines: string[] = []
  let line = ''
  for (const word of text.trim().split(/\s+/).filter(Boolean)) {
    const next = line ? `${line} ${word}` : word
    if (measure(next, size) <= maxWidth) { line = next; continue }
    if (line) lines.push(line)
    line = ''
    if (measure(word, size) <= maxWidth) { line = word; continue }
    const letters = typeof Intl.Segmenter === 'function'
      ? Array.from(new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(word), item => item.segment)
      : Array.from(word)
    for (const letter of letters) {
      if (line && measure(line + letter, size) > maxWidth) { lines.push(line); line = '' }
      line += letter
    }
  }
  if (line) lines.push(line)
  return lines
}

export function layoutCaption(text: string, size: number, maxWidth: number, measure: Measure) {
  let lines = linesFor(text, size, maxWidth, measure)
  while (lines.length > 3 && size > 1) {
    size = Math.max(1, size * .9)
    lines = linesFor(text, size, maxWidth, measure)
  }
  return { lines, size, lineHeight: size * 1.12 }
}

const font = (size: number) => `800 ${size}px system-ui, sans-serif`

export function paintCaption(ctx: CanvasRenderingContext2D, text: string, color: string, size: number, w: number, h: number) {
  if (!text.trim()) return h
  const factor = Math.min(w, h) / 1000
  const caption = layoutCaption(text, size * 10, w * .9 / factor, (line, fontSize) => {
    ctx.font = font(fontSize)
    return ctx.measureText(line).width
  })
  const row = caption.lineHeight * factor
  const bottom = h - 5 * factor * 10
  ctx.save()
  ctx.textAlign = 'center'
  ctx.textBaseline = 'bottom'
  ctx.font = font(caption.size * factor)
  ctx.shadowColor = '#000c'
  ctx.shadowBlur = 16 * factor
  ctx.fillStyle = color
  caption.lines.forEach((line, i) => ctx.fillText(line, w / 2, bottom - (caption.lines.length - 1 - i) * row))
  ctx.restore()
  return bottom - row * caption.lines.length
}
