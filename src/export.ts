import { cellRect, coverFit, exportSize, quarterTurn } from './geometry'
import type { Rect } from './geometry'
import { paintCaption } from './caption'
import { abortable, createMedia, loadMedia, mediaSize, releaseMedia } from './media'
import type { MediaKind } from './media'
import { withPrintDensity } from './print'

export const filters = [
  { name: 'Original', value: 'none' },
  { name: 'Black & white', value: 'grayscale(1)' },
  { name: 'Sepia', value: 'sepia(.8)' },
  { name: 'Warm', value: 'sepia(.32) saturate(1.35)' },
  { name: 'Cool', value: 'hue-rotate(16deg) saturate(.8)' },
  { name: 'Vivid', value: 'saturate(1.65) contrast(1.1)' },
]

export type Tile = { kind: MediaKind; url: string; name: string; zoom: number; x: number; y: number; filter: number; rotation: number; flipped: boolean }
type Design = { cells: Rect[]; tiles: (Tile | undefined)[]; w: number; h: number; print: boolean; gap: number; radius: number; color: string; caption: string; captionColor: string; captionSize: number }

export function selectVideoFormat(isSupported: (mime: string) => boolean, audio: boolean) {
  const audioMp4 = audio ? ',mp4a.40.2' : ''
  const audioWebm = audio ? ',opus' : ''
  return [
    { mimeType: 'video/mp4;codecs=avc1.420034' + audioMp4, extension: 'mp4' },
    { mimeType: 'video/mp4;codecs=avc1' + audioMp4, extension: 'mp4' },
    { mimeType: 'video/webm;codecs=vp8' + audioWebm, extension: 'webm' },
    { mimeType: 'video/webm;codecs=vp9' + audioWebm, extension: 'webm' },
  ].find(format => isSupported(format.mimeType))
}

async function audioTracks(audio: AudioContext, clips: { video: HTMLVideoElement; tile: Tile }[], signal: AbortSignal) {
  const buffers = await Promise.all(clips.map(async ({ video, tile }) => {
    try {
      const response = await fetch(tile.url, { signal })
      if (!response.ok) return
      const buffer = await abortable(audio.decodeAudioData(await response.arrayBuffer()), signal)
      return { buffer, duration: video.duration }
    } catch {
      signal.throwIfAborted()
    }
  }))
  const valid = buffers.filter(buffer => buffer !== undefined)
  if (!valid.length || audio.state !== 'running') return
  const destination = audio.createMediaStreamDestination()
  const mix = audio.createGain()
  mix.gain.value = 1 / valid.length
  mix.connect(destination)
  const silent = audio.createConstantSource()
  silent.offset.value = 0
  silent.connect(destination)
  silent.start()
  const readyAt = audio.currentTime + .12
  const readySignal = AbortSignal.any([signal, AbortSignal.timeout(4000)])
  while (audio.currentTime < readyAt) {
    readySignal.throwIfAborted()
    await new Promise(resolve => setTimeout(resolve, 25))
  }
  return {
    stream: destination.stream,
    start(length: number) {
      const start = audio.currentTime
      for (const { buffer, duration } of valid) {
        for (let offset = 0; offset < length; offset += duration) {
          const source = audio.createBufferSource()
          source.buffer = buffer
          source.connect(mix)
          source.start(start + offset, 0, Math.min(buffer.duration, duration, length - offset))
        }
      }
    },
  }
}

async function startClips(videos: HTMLVideoElement[], signal: AbortSignal) {
  for (const video of videos) video.loop = true
  await abortable(Promise.all(videos.map(video => video.play())), signal)
  while (videos.some(video => video.currentTime < Math.min(.05, video.duration / 3))) {
    signal.throwIfAborted()
    await new Promise(resolve => setTimeout(resolve, 20))
  }
  await Promise.all(videos.map(video => new Promise<void>((resolve, reject) => {
    function clear() {
      video.removeEventListener('seeked', ready)
      video.removeEventListener('error', failed)
      signal.removeEventListener('abort', abort)
    }
    function ready() { clear(); resolve() }
    function failed() { clear(); reject(new Error('Could not seek the video for export.')) }
    function abort() { clear(); reject(signal.reason) }
    if (signal.aborted) { abort(); return }
    video.addEventListener('seeked', ready)
    video.addEventListener('error', failed)
    signal.addEventListener('abort', abort, { once: true })
    video.currentTime = 0
  })))
}

export async function exportCollage(design: Design, progress: (value: number) => void, cancel: AbortSignal) {
  const deadline = AbortSignal.timeout(55000)
  const signal = AbortSignal.any([cancel, deadline])
  const media = design.cells.map((_, i) => {
    const tile = design.tiles[i]
    return tile && createMedia(tile.kind)
  })
  const clips = media.flatMap((source, i) => source instanceof HTMLVideoElement ? [{ video: source, tile: design.tiles[i]! }] : [])
  const { w, h } = exportSize(design.w, design.h, clips.length > 0, design.print)
  const scale = Math.min(w, h) / 100
  const createCanvas = () => {
    const canvas = document.createElement('canvas')
    canvas.width = w
    canvas.height = h
    const ctx = canvas.getContext('2d')
    if (!ctx) throw new Error('This browser does not support canvas.')
    return { canvas, ctx }
  }
  const output = createCanvas()
  const layer = clips.length ? createCanvas() : output
  const overlay = design.caption.trim() && clips.length ? createCanvas() : undefined
  if (overlay) paintCaption(overlay.ctx, design.caption, design.captionColor, design.captionSize, w, h)
  layer.ctx.fillStyle = design.color
  layer.ctx.fillRect(0, 0, w, h)

  function draw() {
    const { ctx } = layer
    design.cells.forEach((cell, i) => {
      const tile = design.tiles[i], source = media[i]
      if (!tile || !source) return
      const size = mediaSize(source)
      if (!size.w || !size.h || (source instanceof HTMLVideoElement && (source.seeking || source.readyState < 2))) return
      const bounds = cellRect(cell, w, h, design.gap * scale)
      const turned = quarterTurn(tile.rotation)
      const fit = coverFit(turned ? size.h : size.w, turned ? size.w : size.h, bounds.w, bounds.h, tile.zoom, tile.x, tile.y)
      ctx.save()
      ctx.beginPath()
      ctx.roundRect(bounds.x, bounds.y, bounds.w, bounds.h, design.radius * scale)
      ctx.clip()
      ctx.fillRect(bounds.x, bounds.y, bounds.w, bounds.h)
      ctx.filter = filters[tile.filter].value
      ctx.translate(bounds.x + fit.x + fit.w / 2, bounds.y + fit.y + fit.h / 2)
      ctx.scale(tile.flipped ? -1 : 1, 1)
      ctx.rotate(tile.rotation * Math.PI / 180)
      const dw = turned ? fit.h : fit.w, dh = turned ? fit.w : fit.h
      ctx.drawImage(source, -dw / 2, -dh / 2, dw, dh)
      ctx.restore()
    })
    if (layer !== output) output.ctx.drawImage(layer.canvas, 0, 0)
    if (overlay) output.ctx.drawImage(overlay.canvas, 0, 0)
    else if (design.caption) paintCaption(output.ctx, design.caption, design.captionColor, design.captionSize, w, h)
  }

  let stream: MediaStream | undefined
  let audio: AudioContext | undefined
  let audioStream: MediaStream | undefined
  let recorder: MediaRecorder | undefined
  let frame = 0
  try {
    let resume: Promise<void> | undefined
    if (clips.length && window.AudioContext) {
      try {
        audio = new AudioContext({ sampleRate: 48000 })
        resume = audio.resume().catch(() => {})
      } catch { /* Export remains available without audio. */ }
    }
    await Promise.all(media.map((source, i) => source && loadMedia(source, design.tiles[i]!.url, design.tiles[i]!.name, signal)))
    draw()
    if (!clips.length) {
      const blob = await abortable(new Promise<Blob | null>(resolve => output.canvas.toBlob(resolve, 'image/png')), signal)
      if (!blob) throw new Error('Could not create a PNG image.')
      return { blob: design.print ? await abortable(withPrintDensity(blob), signal) : blob, extension: 'png' }
    }
    if (!output.canvas.captureStream || !window.MediaRecorder) throw new Error('Use a newer browser to export video.')

    const duration = Math.min(30, Math.max(...clips.map(({ video }) => video.duration)))
    if (resume) await abortable(resume, AbortSignal.any([signal, AbortSignal.timeout(1500)])).catch(() => signal.throwIfAborted())
    const mix = audio?.state === 'running' ? await audioTracks(audio, clips, signal) : undefined
    audioStream = mix?.stream
    const format = selectVideoFormat(type => MediaRecorder.isTypeSupported(type), Boolean(mix))
    if (!format) throw new Error('This browser does not support a compatible video export format.')
    stream = output.canvas.captureStream(30)
    audioStream?.getAudioTracks().forEach(track => stream!.addTrack(track))
    const activeRecorder = new MediaRecorder(stream, { mimeType: format.mimeType, videoBitsPerSecond: 5_000_000 })
    recorder = activeRecorder
    const chunks: Blob[] = []
    const finished = new Promise<Blob>((resolve, reject) => {
      activeRecorder.ondataavailable = event => { if (event.data.size) chunks.push(event.data) }
      activeRecorder.onerror = () => reject(new Error('Could not record video in this browser.'))
      activeRecorder.onstop = () => resolve(new Blob(chunks, { type: format.mimeType }))
    })
    void finished.catch(() => {})
    const playbackReady = AbortSignal.any([signal, AbortSignal.timeout(8000)])
    await startClips(clips.map(({ video }) => video), playbackReady)
    signal.throwIfAborted()
    draw()
    activeRecorder.start(300)
    mix?.start(duration)
    const started = performance.now()
    const rendering = new Promise<void>((resolve, reject) => {
      function tick(now: number) {
        try {
          draw()
          const elapsed = (now - started) / 1000
          progress(Math.min(.99, elapsed / duration))
          if (elapsed >= duration) resolve()
          else frame = requestAnimationFrame(tick)
        } catch (error) { reject(error) }
      }
      frame = requestAnimationFrame(tick)
    })
    await abortable(Promise.race([rendering, finished.then(() => { throw new Error('Video recording stopped unexpectedly.') })]), signal)
    activeRecorder.stop()
    const blob = await abortable(finished, AbortSignal.any([signal, AbortSignal.timeout(8000)]))
    if (!blob.size) throw new Error('The exported video is empty.')
    return { blob, extension: format.extension }
  } catch (error) {
    if (cancel.aborted) throw cancel.reason
    if (deadline.aborted || (error instanceof DOMException && error.name === 'TimeoutError')) {
      throw new Error('Export timed out. Try again or use a shorter video.')
    }
    throw error
  } finally {
    cancelAnimationFrame(frame)
    if (recorder && recorder.state !== 'inactive') recorder.stop()
    stream?.getTracks().forEach(track => track.stop())
    audioStream?.getTracks().forEach(track => track.stop())
    if (audio) void audio.close().catch(() => {})
    media.forEach(source => { if (source) releaseMedia(source) })
  }
}
