import { describe, expect, it } from 'vitest'
import { mediaKind, validateMedia } from './media'

describe('media validation', () => {
  it('recognizes typed media and falls back to extensions when MIME is absent', () => {
    expect(mediaKind({ type: 'image/jpeg', name: 'photo' })).toBe('image')
    expect(mediaKind({ type: '', name: 'clip.MOV' })).toBe('video')
    expect(mediaKind({ type: 'application/octet-stream', name: 'photo.JPG' })).toBe('image')
    expect(mediaKind({ type: 'text/plain', name: 'photo.jpg' })).toBeUndefined()
  })

  it('does not accept an image whose load event fires but decode fails', async () => {
    class Probe extends EventTarget {
      naturalWidth = 100
      naturalHeight = 100
      set src(_url: string) { queueMicrotask(() => this.dispatchEvent(new Event('load'))) }
      decode() { return Promise.reject(new Error('corrupt image')) }
      removeAttribute() {}
    }
    const originals = { Image: globalThis.Image, HTMLImageElement: globalThis.HTMLImageElement, HTMLVideoElement: globalThis.HTMLVideoElement }
    Object.assign(globalThis, { Image: Probe, HTMLImageElement: Probe, HTMLVideoElement: class {} })
    try {
      await expect(validateMedia('image', 'blob:probe', 'broken.jpg')).rejects.toThrow('Could not read file: broken.jpg')
    } finally {
      Object.assign(globalThis, originals)
    }
  })
})
