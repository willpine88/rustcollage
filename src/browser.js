import { invoke, isTauri } from '@tauri-apps/api/core'

export async function saveDesktopExport(blob, extension) {
  if (!isTauri()) return false
  try {
    await invoke('save_export', await blob.arrayBuffer(), {
      headers: { 'x-collage-extension': extension },
    })
    return true
  } catch (error) {
    throw new Error(String(error))
  }
}

export function abortable(promise, signal) {
  return new Promise((resolve, reject) => {
    const abort = () => reject(signal.reason)
    if (signal.aborted) abort()
    else signal.addEventListener('abort', abort, { once: true })
    promise.then(resolve, reject).finally(() => signal.removeEventListener('abort', abort))
  })
}

export function mediaReady(media, url, name, signal) {
  const video = media instanceof HTMLVideoElement
  return new Promise((resolve, reject) => {
    const event = video ? 'loadeddata' : 'load'
    function clear() {
      media.removeEventListener(event, ready)
      media.removeEventListener('error', failed)
      signal.removeEventListener('abort', abort)
    }
    function ready() {
      if (!(video ? media.videoWidth && media.videoHeight && Number.isFinite(media.duration) && media.duration > 0
        : media.naturalWidth && media.naturalHeight)) return failed()
      clear()
      resolve()
    }
    function failed() { clear(); reject(new Error('Could not read file: ' + name)) }
    function abort() { clear(); reject(signal.reason) }
    if (signal.aborted) return abort()
    media.addEventListener(event, ready)
    media.addEventListener('error', failed)
    signal.addEventListener('abort', abort, { once: true })
    media.src = url
  })
}

export function graphemes(word) {
  return typeof Intl.Segmenter === 'function'
    ? Array.from(new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(word), item => item.segment)
    : Array.from(word)
}

export function englishNumber(value) {
  return new Intl.NumberFormat('en', { useGrouping: false }).format(value)
}

export function png(canvas) {
  return new Promise(resolve => canvas.toBlob(resolve, 'image/png'))
}

export function timeout(milliseconds) {
  return AbortSignal.timeout(milliseconds)
}

export function anySignal(a, b) {
  return AbortSignal.any([a, b])
}

const delay = milliseconds => new Promise(resolve => setTimeout(resolve, milliseconds))

export function browserAudio() {
  try {
    const context = new AudioContext({ sampleRate: 48000 })
    const resumed = context.resume().catch(() => {})
    return { context, resumed }
  } catch {
    return null
  }
}

export async function prepareAudio(audio, clips, signal) {
  const { context, resumed } = audio
  await abortable(resumed, anySignal(signal, timeout(1500))).catch(() => signal.throwIfAborted())
  if (context.state !== 'running') return null
  const buffers = await Promise.all(clips.map(async video => {
    try {
      const response = await fetch(video.src, { signal })
      if (response.ok) return { buffer: await abortable(context.decodeAudioData(await response.arrayBuffer()), signal), duration: video.duration }
    } catch {
      signal.throwIfAborted()
    }
  }))
  const valid = buffers.filter(Boolean)
  if (!valid.length || context.state !== 'running') return null
  const destination = context.createMediaStreamDestination()
  const gain = context.createGain()
  gain.gain.value = 1 / valid.length
  gain.connect(destination)
  const silent = context.createConstantSource()
  silent.offset.value = 0
  silent.connect(destination)
  silent.start()
  const readyAt = context.currentTime + .12
  const readySignal = anySignal(signal, timeout(4000))
  while (context.currentTime < readyAt) {
    readySignal.throwIfAborted()
    await delay(25)
  }
  return {
    stream: destination.stream,
    start(length) {
      const start = context.currentTime
      for (const { buffer, duration } of valid) {
        for (let offset = 0; offset < length; offset += duration) {
          const source = context.createBufferSource()
          source.buffer = buffer
          source.connect(gain)
          source.start(start + offset, 0, Math.min(buffer.duration, duration, length - offset))
        }
      }
    },
  }
}

export function closeAudio(audio) {
  void audio?.context.close().catch(() => {})
}

export function closeMix(mix) {
  mix?.stream.getTracks().forEach(track => track.stop())
}

export async function startClips(videos, signal) {
  for (const video of videos) video.loop = true
  await abortable(Promise.all(videos.map(video => video.play())), signal)
  while (videos.some(video => video.currentTime < Math.min(.05, video.duration / 3))) {
    signal.throwIfAborted()
    await delay(20)
  }
  await Promise.all(videos.map(video => new Promise((resolve, reject) => {
    function clear() {
      video.removeEventListener('seeked', ready)
      video.removeEventListener('error', failed)
      signal.removeEventListener('abort', abort)
    }
    function ready() { clear(); resolve() }
    function failed() { clear(); reject(new Error('Could not seek the video for export.')) }
    function abort() { clear(); reject(signal.reason) }
    if (signal.aborted) return abort()
    video.addEventListener('seeked', ready)
    video.addEventListener('error', failed)
    signal.addEventListener('abort', abort, { once: true })
    video.currentTime = 0
  })))
}

export function canRecord(canvas) {
  return Boolean(canvas.captureStream && window.MediaRecorder)
}

export async function recordCanvas(canvas, mix, mimeType, duration, drawAt, signal) {
  const stream = canvas.captureStream(30)
  let recorder
  let frame
  try {
    mix?.stream.getAudioTracks().forEach(track => stream.addTrack(track))
    recorder = new MediaRecorder(stream, { mimeType, videoBitsPerSecond: 5_000_000 })
    const chunks = []
    const finished = new Promise((resolve, reject) => {
      recorder.ondataavailable = event => { if (event.data.size) chunks.push(event.data) }
      recorder.onerror = () => reject(new Error('Could not record video in this browser.'))
      recorder.onstop = () => resolve(new Blob(chunks, { type: mimeType }))
    })
    void finished.catch(() => {})
    signal.throwIfAborted()
    recorder.start(300)
    mix?.start(duration)
    const started = performance.now()
    const rendering = new Promise((resolve, reject) => {
      function tick(now) {
        try {
          if (drawAt((now - started) / 1000)) resolve()
          else frame = requestAnimationFrame(tick)
        } catch (error) { reject(error) }
      }
      frame = requestAnimationFrame(tick)
    })
    await abortable(Promise.race([rendering, finished.then(() => { throw new Error('Video recording stopped unexpectedly.') })]), signal)
    recorder.stop()
    return await abortable(finished, anySignal(signal, timeout(8000)))
  } finally {
    cancelAnimationFrame(frame)
    if (recorder && recorder.state !== 'inactive') recorder.stop()
    stream.getTracks().forEach(track => track.stop())
  }
}
