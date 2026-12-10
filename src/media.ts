export type MediaKind = 'image' | 'video'
export type MediaElement = HTMLImageElement | HTMLVideoElement

const imageExtensions = /\.(avif|bmp|gif|heic|heif|jpe?g|png|svg|webp)$/i
const videoExtensions = /\.(m4v|mov|mp4|ogv|webm)$/i

export function mediaKind({ type, name }: Pick<File, 'type' | 'name'>): MediaKind | undefined {
  if (type.startsWith('image/')) return 'image'
  if (type.startsWith('video/')) return 'video'
  if (type && type !== 'application/octet-stream') return
  if (imageExtensions.test(name)) return 'image'
  if (videoExtensions.test(name)) return 'video'
}

export function abortable<T>(promise: Promise<T>, signal: AbortSignal): Promise<T> {
  return new Promise((resolve, reject) => {
    const abort = () => reject(signal.reason)
    if (signal.aborted) abort()
    else signal.addEventListener('abort', abort, { once: true })
    promise.then(resolve, reject).finally(() => signal.removeEventListener('abort', abort))
  })
}

export function mediaSize(media: MediaElement) {
  return media instanceof HTMLVideoElement
    ? { w: media.videoWidth, h: media.videoHeight }
    : { w: media.naturalWidth, h: media.naturalHeight }
}

export function createMedia(kind: MediaKind): MediaElement {
  if (kind === 'image') return new Image()
  const video = document.createElement('video')
  video.preload = 'auto'
  video.muted = true
  video.playsInline = true
  return video
}

export function loadMedia(media: MediaElement, url: string, name: string, signal: AbortSignal) {
  return new Promise<void>((resolve, reject) => {
    const successEvent = media instanceof HTMLVideoElement ? 'loadeddata' : 'load'
    function clear() {
      media.removeEventListener(successEvent, onReady)
      media.removeEventListener('error', onError)
      signal.removeEventListener('abort', onAbort)
    }
    function onError() { clear(); reject(new Error('Could not read file: ' + name)) }
    function onAbort() { clear(); reject(signal.reason) }
    function onReady() {
      if (!mediaSize(media).w || !mediaSize(media).h
        || (media instanceof HTMLVideoElement && (!Number.isFinite(media.duration) || media.duration <= 0))) {
        onError()
        return
      }
      clear()
      resolve()
    }
    if (signal.aborted) { onAbort(); return }
    signal.addEventListener('abort', onAbort, { once: true })
    media.addEventListener(successEvent, onReady)
    media.addEventListener('error', onError)
    media.src = url
  })
}

export function releaseMedia(media: MediaElement) {
  if (media instanceof HTMLVideoElement) media.pause()
  media.removeAttribute('src')
  if (media instanceof HTMLVideoElement) media.load()
}

export async function validateMedia(kind: MediaKind, url: string, name: string) {
  const probe = createMedia(kind)
  try {
    const signal = AbortSignal.timeout(12000)
    await loadMedia(probe, url, name, signal)
    if (probe instanceof HTMLImageElement) await abortable(probe.decode(), signal)
  } catch {
    throw new Error('Could not read file: ' + name)
  } finally {
    releaseMedia(probe)
  }
}
