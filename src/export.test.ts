import { describe, expect, it } from 'vitest'
import { selectVideoFormat } from './export'
import { exportSize } from './geometry'

describe('video format', () => {
  it('prefers explicit H.264 with AAC when there is an audio track', () => {
    expect(selectVideoFormat(() => true, true)).toEqual({ mimeType: 'video/mp4;codecs=avc1.420034,mp4a.40.2', extension: 'mp4' })
  })

  it('uses WebM instead of an unspecified MP4 when AAC is unavailable', () => {
    const supported = (mime: string) => mime === 'video/mp4' || mime === 'video/webm;codecs=vp8,opus'
    expect(selectVideoFormat(supported, true)?.extension).toBe('webm')
    expect(selectVideoFormat(mime => mime === 'video/mp4', true)).toBeUndefined()
  })

  it('requires only a video codec for silent collages', () => {
    expect(selectVideoFormat(mime => mime === 'video/mp4;codecs=avc1', false)?.extension).toBe('mp4')
  })
})

describe('export dimensions', () => {
  it('exports exact portrait and landscape PNG dimensions', () => {
    expect(exportSize(9, 16, false)).toEqual({ w: 1215, h: 2160 })
    expect(exportSize(16, 9, false)).toEqual({ w: 2160, h: 1215 })
  })

  it('keeps video dimensions even while preserving the exact ratio', () => {
    expect(exportSize(9, 16, true)).toEqual({ w: 594, h: 1056 })
    expect(exportSize(16, 9, true)).toEqual({ w: 1056, h: 594 })
  })
})
