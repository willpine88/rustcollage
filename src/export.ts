import { cellRect, coverFit } from './geometry'
import type { Rect } from './geometry'

export const filters = [
  { name: 'Gốc', value: 'none' },
  { name: 'Đen trắng', value: 'grayscale(1)' },
  { name: 'Hoài cổ', value: 'sepia(.8)' },
  { name: 'Ấm', value: 'sepia(.32) saturate(1.35)' },
  { name: 'Lạnh', value: 'hue-rotate(16deg) saturate(.8)' },
  { name: 'Rực rỡ', value: 'saturate(1.65) contrast(1.1)' },
]

export type Tile = { kind: 'image' | 'video'; url: string; name: string; zoom: number; x: number; y: number; filter: number }
type Media = HTMLImageElement | HTMLVideoElement
type Design = { cells: Rect[]; tiles: (Tile | undefined)[]; w: number; h: number; gap: number; radius: number; color: string; caption: string; captionColor: string; captionSize: number }

export function mediaSize(media: Media) {
  return media instanceof HTMLVideoElement
    ? { w: media.videoWidth, h: media.videoHeight }
    : { w: media.naturalWidth, h: media.naturalHeight }
}

function load(tile: Tile, media: Media) {
  return new Promise<void>((resolve, reject) => {
    const ready = tile.kind === 'video' ? 'loadeddata' : 'load'
    const timer = window.setTimeout(() => finish(false), 12000)
    function finish(ok: boolean) {
      window.clearTimeout(timer)
      media.removeEventListener(ready, onReady)
      media.removeEventListener('error', onError)
      if (ok) resolve()
      else reject(new Error('Không thể đọc tệp: ' + tile.name))
    }
    function onReady() { finish(true) }
    function onError() { finish(false) }
    media.addEventListener(ready, onReady, { once: true })
    media.addEventListener('error', onError, { once: true })
    media.src = tile.url
  })
}

export async function exportCollage(design: Design, progress: (value: number) => void) {
  const media = design.cells.map((_, i) => {
    const tile = design.tiles[i]
    if (!tile) return
    const source = tile.kind === 'image' ? new Image() : document.createElement('video')
    if (source instanceof HTMLVideoElement) {
      source.preload = 'auto'
      source.loop = true
      source.playsInline = true
      source.muted = true
    }
    return source
  })
  const videos = media.filter((source): source is HTMLVideoElement => source instanceof HTMLVideoElement)
  const canvas = document.createElement('canvas')
  const longSide = videos.length ? 1080 : 2160
  const dimension = (value: number) => Math.round(value / Math.max(design.w, design.h) * longSide / 2) * 2
  canvas.width = dimension(design.w)
  canvas.height = dimension(design.h)
  const ctx = canvas.getContext('2d')
  if (!ctx) throw new Error('Trình duyệt không hỗ trợ canvas.')

  function draw() {
    if (!ctx) return
    const scale = Math.min(canvas.width, canvas.height) / 100
    ctx.fillStyle = design.color
    ctx.fillRect(0, 0, canvas.width, canvas.height)
    design.cells.forEach((cell, i) => {
      const tile = design.tiles[i], source = media[i]
      if (!tile || !source) return
      const size = mediaSize(source)
      if (!size.w || !size.h || (source instanceof HTMLVideoElement && source.readyState < 2)) return
      const bounds = cellRect(cell, canvas.width, canvas.height, design.gap * scale)
      const fit = coverFit(size.w, size.h, bounds.w, bounds.h, tile.zoom, tile.x, tile.y)
      ctx.save()
      ctx.beginPath()
      ctx.roundRect(bounds.x, bounds.y, bounds.w, bounds.h, design.radius * scale)
      ctx.clip()
      ctx.filter = filters[tile.filter].value
      ctx.drawImage(source, bounds.x + fit.x, bounds.y + fit.y, fit.w, fit.h)
      ctx.restore()
    })
    if (design.caption) {
      ctx.font = `800 ${design.captionSize * scale}px system-ui, sans-serif`
      ctx.textAlign = 'center'
      ctx.textBaseline = 'bottom'
      ctx.shadowColor = 'rgba(0,0,0,.8)'
      ctx.shadowBlur = 1.6 * scale
      ctx.fillStyle = design.captionColor
      ctx.fillText(design.caption, canvas.width / 2, canvas.height - 5 * scale, canvas.width * .9)
      ctx.shadowBlur = 0
    }
  }

  let stream: MediaStream | undefined
  let audio: AudioContext | undefined
  let recorder: MediaRecorder | undefined
  let frame = 0
  try {
    if (videos.length && window.AudioContext) {
      try {
        audio = new AudioContext()
        void audio.resume().catch(() => {})
      } catch { /* Export remains available without audio. */ }
    }
    await Promise.all(media.map((source, i) => source && load(design.tiles[i]!, source)))
    draw()
    if (!videos.length) {
      const blob = await new Promise<Blob | null>(resolve => canvas.toBlob(resolve, 'image/png'))
      if (!blob) throw new Error('Không tạo được ảnh PNG.')
      return { blob, extension: 'png' }
    }

    if (!canvas.captureStream || !window.MediaRecorder) throw new Error('Hãy dùng trình duyệt mới hơn để xuất video.')
    stream = canvas.captureStream(30)
    if (audio) {
      try {
        const destination = audio.createMediaStreamDestination()
        audio.createMediaElementSource(videos[0]).connect(destination)
        if (audio.state === 'running') {
          videos[0].muted = false
          destination.stream.getAudioTracks().forEach(track => stream!.addTrack(track))
        }
      } catch { videos[0].muted = true }
    }

    const mimeType = ['video/mp4', 'video/webm;codecs=vp9,opus', 'video/webm;codecs=vp8,opus', 'video/webm']
      .find(type => MediaRecorder.isTypeSupported(type))
    const activeRecorder = new MediaRecorder(stream, { mimeType, videoBitsPerSecond: 5_000_000 })
    recorder = activeRecorder
    const duration = Math.min(30, Math.max(...videos.map(video => Number.isFinite(video.duration) ? video.duration : 0)))
    if (duration <= 0) throw new Error('Không xác định được thời lượng video.')
    const chunks: Blob[] = []
    const clip = await new Promise<Blob>((resolve, reject) => {
      activeRecorder.ondataavailable = event => { if (event.data.size) chunks.push(event.data) }
      activeRecorder.onerror = () => reject(new Error('Không thể ghi video trên trình duyệt này.'))
      activeRecorder.onstop = () => resolve(new Blob(chunks, { type: activeRecorder.mimeType }))
      activeRecorder.start(300)
      const started = performance.now()
      Promise.all(videos.map(async video => {
        try { await video.play() } catch {
          video.muted = true
          await video.play()
        }
      })).catch(() => reject(new Error('Không thể phát video để xuất.')))
      function tick(now: number) {
        draw()
        const elapsed = (now - started) / 1000
        progress(Math.min(1, elapsed / duration))
        if (elapsed >= duration) activeRecorder.stop()
        else frame = requestAnimationFrame(tick)
      }
      frame = requestAnimationFrame(tick)
    })
    if (!clip.size) throw new Error('Video xuất ra không có dữ liệu.')
    return { blob: clip, extension: clip.type.startsWith('video/mp4') ? 'mp4' : 'webm' }
  } finally {
    cancelAnimationFrame(frame)
    if (recorder && recorder.state !== 'inactive') recorder.stop()
    stream?.getTracks().forEach(track => track.stop())
    if (audio) void audio.close().catch(() => {})
    videos.forEach(video => { video.pause(); video.removeAttribute('src'); video.load() })
  }
}
