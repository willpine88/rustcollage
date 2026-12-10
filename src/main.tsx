import { StrictMode, useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { CSSProperties, PointerEvent, ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { cellRect, clampPan, coverFit, exportSize, layouts, quarterTurn, ratios } from './geometry'
import type { Rect } from './geometry'
import { paintCaption } from './caption'
import { exportCollage, filters } from './export'
import type { Tile } from './export'
import { mediaKind, mediaSize, validateMedia } from './media'
import { PRINT_DPI, printLabel, printPixels, printSizes } from './print'
import type { Orientation, PrintUnit } from './print'
import './style.css'

const paths = {
  grid: 'M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z',
  plus: 'M12 5v14M5 12h14',
  download: 'M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4',
  photo: 'M3 4h18v16H3z M3 16l6-6 5 5 3-3 4 4 M15 8h.01',
  video: 'M4 5h16v14H4z M10 9l5 3-5 3z',
  style: 'm4 17 12-12 3 3L7 20H4z M12 9l3 3 M5 5v4 M3 7h4 M19 14v5 M16.5 16.5h5',
  media: 'M4 6h16v13H4z M8 3h8 M8 15l3-3 2 2 2-2 3 3',
  arrow: 'M6 18 18 6M8 6h10v10',
  shield: 'm12 3 7 3v5c0 5-4 8-7 10-3-2-7-5-7-10V6z m-3 8 2 2 4-4',
  cursor: 'm5 3 14 9-7 1-3 7z',
  play: 'M8 5l12 7-12 7z',
  pause: 'M9 5v14m6-14v14',
  sound: 'M3 9h4l5-4v14l-5-4H3z M16 8a6 6 0 0 1 0 8m3-11a10 10 0 0 1 0 14',
  muted: 'M3 9h4l5-4v14l-5-4H3z m13 1 5 5m0-5-5 5',
  print: 'M6 8V3h12v5 M6 17H3V8h18v9h-3 M6 14h12v7H6z M17 11h1',
}

function Icon({ name, size = 18 }: { name: keyof typeof paths; size?: number }) {
  return <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={paths[name]} /></svg>
}

const initialTile = (kind: Tile['kind'], url: string, name: string): Tile => ({ kind, url, name, zoom: 1, x: 0, y: 0, filter: 0, rotation: 0, flipped: false })
const sampleNames = ['Thung lũng Yosemite', 'Nắng sa mạc', 'Hoàng hôn bên biển', 'Vùng núi tuyết']
const colors = ['#ffffff', '#131b31', '#dde6ff', '#eee0ff', '#f6dce8', '#ffe6cf']
const zoomWithin = (value: number) => Math.min(4, Math.max(1, value))
const tabs = [{ id: 'layout', name: 'Bố cục', icon: 'grid' }, { id: 'style', name: 'Thiết kế', icon: 'style' }, { id: 'media', name: 'Chỉnh ô', icon: 'media' }] as const

function Field({ name, setting, children }: { name: string; setting?: ReactNode; children: ReactNode }) {
  return <div className="field"><div className="field-title">{name}{setting && <span>{setting}</span>}</div>{children}</div>
}

function Range({ label, value, min, max, step = 1, onChange }: { label: string; value: number; min: number; max: number; step?: number; onChange: (n: number) => void }) {
  return <input type="range" aria-label={label} value={value} min={min} max={max} step={step} onChange={e => onChange(+e.target.value)} />
}

function LayoutGlyph({ cells }: { cells: Rect[] }) {
  return <svg viewBox="0 0 42 34" aria-hidden="true">{cells.map((cell, i) => {
    const rect = cellRect(cell, 42, 34, 2.5)
    return <rect key={i} x={rect.x} y={rect.y} width={rect.w} height={rect.h} rx="1.7" fill="currentColor" />
  })}</svg>
}

type Point = { x: number; y: number }
type Gesture = { points: Map<number, Point>; base: Tile; center: Point; span: number; moved: boolean }

function centerAndSpan(points: Map<number, Point>) {
  const [a, b] = [...points.values()]
  return b ? { center: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 }, span: Math.max(1, Math.hypot(b.x - a.x, b.y - a.y)) } : { center: a, span: 0 }
}

function Cell({ tile, bounds, radius, selected, index, playing, muted, captionTop, onSelect, onAdd, onEdit }: {
  tile?: Tile; bounds: Rect; radius: number; selected: boolean; index: number; playing: boolean; muted: boolean; captionTop: number
  onSelect: () => void; onAdd: () => void; onEdit: (change: Partial<Tile>) => void
}) {
  const [source, setSource] = useState({ url: '', w: 0, h: 0 })
  const [badUrl, setBadUrl] = useState('')
  const node = useRef<HTMLDivElement>(null)
  const player = useRef<HTMLVideoElement>(null)
  const gesture = useRef<Gesture | null>(null)
  const skipClick = useRef(false)
  const style = { left: bounds.x, top: bounds.y, width: bounds.w, height: bounds.h, borderRadius: radius }
  const turned = quarterTurn(tile?.rotation ?? 0)
  const sourceW = turned ? source.h : source.w, sourceH = turned ? source.w : source.h
  const fit = tile && source.url === tile.url && sourceW && sourceH
    ? coverFit(sourceW, sourceH, bounds.w, bounds.h, tile.zoom, tile.x, tile.y) : undefined
  const crop = fit && tile ? {
    left: fit.x + fit.w / 2, top: fit.y + fit.h / 2, width: turned ? fit.h : fit.w, height: turned ? fit.w : fit.h,
    transform: `translate(-50%, -50%) scaleX(${tile.flipped ? -1 : 1}) rotate(${tile.rotation}deg)`,
    filter: filters[tile.filter].value,
  } : { opacity: 0 }
  const url = tile?.url

  useEffect(() => {
    const video = player.current
    if (!video) return
    if (playing) void video.play().catch(() => {})
    else video.pause()
  }, [playing, url])

  useEffect(() => {
    const target = node.current
    if (!target) return
    function wheel(event: WheelEvent) {
      if (!tile || !selected) return
      event.preventDefault()
      onEdit({ zoom: zoomWithin(tile.zoom - Math.sign(event.deltaY) * .12) })
    }
    target.addEventListener('wheel', wheel, { passive: false })
    return () => target.removeEventListener('wheel', wheel)
  }, [tile, selected, onEdit])

  function begin(event: PointerEvent<HTMLDivElement>) {
    if (!tile || event.button !== 0 || (event.pointerType === 'touch' && !selected)) return
    event.currentTarget.setPointerCapture(event.pointerId)
    const g = gesture.current ?? { points: new Map(), base: tile, center: { x: 0, y: 0 }, span: 0, moved: false }
    if (!gesture.current) skipClick.current = false
    g.points.set(event.pointerId, { x: event.clientX, y: event.clientY })
    Object.assign(g, centerAndSpan(g.points), { base: tile })
    if (g.points.size > 1) g.moved = true
    gesture.current = g
  }

  function move(event: PointerEvent<HTMLDivElement>) {
    const g = gesture.current
    if (!g?.points.has(event.pointerId) || !fit) return
    g.points.set(event.pointerId, { x: event.clientX, y: event.clientY })
    const { center, span } = centerAndSpan(g.points)
    const dx = center.x - g.center.x, dy = center.y - g.center.y
    if (!g.moved && Math.hypot(dx, dy) < 3) return
    if (!g.moved) onSelect()
    g.moved = true
    const zoom = zoomWithin(g.span ? g.base.zoom * span / g.span : g.base.zoom)
    const frame = coverFit(sourceW, sourceH, bounds.w, bounds.h, zoom, 0, 0)
    const mx = (frame.w - bounds.w) / 2, my = (frame.h - bounds.h) / 2
    onEdit({ zoom, x: mx > 0 ? clampPan(g.base.x + dx / mx) : g.base.x, y: my > 0 ? clampPan(g.base.y + dy / my) : g.base.y })
  }

  function end(event: PointerEvent<HTMLDivElement>) {
    const g = gesture.current
    if (!g?.points.delete(event.pointerId)) return
    if (g.points.size) Object.assign(g, centerAndSpan(g.points), { base: tile })
    else {
      skipClick.current = g.moved
      gesture.current = null
    }
  }

  if (!tile) return <button type="button" className="cell empty" style={style} onClick={onAdd} aria-label={`Thêm ảnh hoặc video vào ô ${index + 1}`}>
    <span className="add-icon"><Icon name="plus" size={20} /></span><span>Thêm tệp</span><small>{String(index + 1).padStart(2, '0')}</small>
  </button>

  const label = `Ô ${index + 1}: ${tile.name}`
  return <div ref={node} role="button" tabIndex={0} aria-label={label} aria-pressed={selected} className={`cell filled ${selected ? 'selected' : ''}`} style={style}
    onPointerDown={begin} onPointerMove={move} onPointerUp={end} onPointerCancel={end} onLostPointerCapture={end}
    onClick={() => { if (!skipClick.current) onSelect(); skipClick.current = false }}
    onKeyDown={e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); onSelect() } }}>
    {tile.kind === 'video'
      ? <video ref={player} key={tile.url} src={tile.url} style={crop} muted={muted} loop playsInline onLoadedMetadata={e => setSource({ url: tile.url, ...mediaSize(e.currentTarget) })} onError={() => setBadUrl(tile.url)} />
      : <img key={tile.url} src={tile.url} style={crop} alt="" draggable={false} onLoad={e => setSource({ url: tile.url, ...mediaSize(e.currentTarget) })} onError={() => setBadUrl(tile.url)} />}
    {tile.kind === 'video' && bounds.y + 31 < captionTop && <span className="video-tag"><Icon name="video" size={13} /> VIDEO</span>}
    {badUrl === tile.url && <span className="bad-media">Không đọc được tệp</span>}
  </div>
}

function App() {
  const [layout, setLayout] = useState(2)
  const [ratio, setRatio] = useState(0)
  const [print, setPrint] = useState(false)
  const [printUnit, setPrintUnit] = useState<PrintUnit>('cm')
  const [presetIndex, setPresetIndex] = useState({ cm: 1, in: 1 })
  const [orientation, setOrientation] = useState<Orientation>('portrait')
  const [tab, setTab] = useState<typeof tabs[number]['id']>('layout')
  const [tiles, setTiles] = useState<(Tile | undefined)[]>([])
  const [selected, setSelected] = useState<number | null>(null)
  const [gap, setGap] = useState(2)
  const [radius, setRadius] = useState(1.8)
  const [color, setColor] = useState(colors[0])
  const [caption, setCaption] = useState('')
  const [captionColor, setCaptionColor] = useState('#ffffff')
  const [captionSize, setCaptionSize] = useState(8)
  const [working, setWorking] = useState(false)
  const [progress, setProgress] = useState(0)
  const [status, setStatus] = useState('')
  const [failed, setFailed] = useState(false)
  const [importing, setImporting] = useState(false)
  const [edited, setEdited] = useState(false)
  const [playing, setPlaying] = useState(true)
  const [muted, setMuted] = useState(true)
  const [captionTop, setCaptionTop] = useState(Infinity)
  const [size, setSize] = useState({ w: 0, h: 0 })
  const board = useRef<HTMLDivElement>(null)
  const captionLayer = useRef<HTMLCanvasElement>(null)
  const singleInput = useRef<HTMLInputElement>(null)
  const batchInput = useRef<HTMLInputElement>(null)
  const demoDialog = useRef<HTMLDialogElement>(null)
  const pendingDemo = useRef(false)
  const exportController = useRef<AbortController | null>(null)
  const target = useRef(0)
  const objectUrls = useRef(new Set<string>())
  const cells = layouts[layout].cells
  const preset = printSizes[printUnit][presetIndex[printUnit]]
  const aspect = print ? { ...printPixels(preset, printUnit, orientation), name: preset.name ?? `${printLabel(preset)} ${printUnit}` } : ratios[ratio]
  const visible = tiles.slice(0, cells.length)
  const populated = visible.filter(Boolean).length
  const hasVideo = visible.some(tile => tile?.kind === 'video')
  const output = exportSize(aspect.w, aspect.h, hasVideo, print)
  const dimensions = `${output.w} × ${output.h} px`
  const full = populated === cells.length
  const busy = working || importing
  const active = selected === null ? undefined : visible[selected]
  const scale = Math.min(size.w, size.h) / 100

  useEffect(() => {
    if (!board.current) return
    const observer = new ResizeObserver(([entry]) => setSize({ w: entry.contentRect.width, h: entry.contentRect.height }))
    observer.observe(board.current)
    return () => observer.disconnect()
  }, [])

  useLayoutEffect(() => {
    const canvas = captionLayer.current
    if (!canvas || !size.w || !size.h) return
    const dpr = window.devicePixelRatio || 1
    canvas.width = Math.round(size.w * dpr)
    canvas.height = Math.round(size.h * dpr)
    const ctx = canvas.getContext('2d')
    if (!ctx) return
    ctx.scale(dpr, dpr)
    setCaptionTop(caption.trim() ? paintCaption(ctx, caption, captionColor, captionSize, size.w, size.h) - scale : Infinity)
  }, [caption, captionColor, captionSize, size, scale])

  function setTile(index: number, next?: Tile) {
    const prevUrl = tiles[index]?.url
    if (prevUrl && prevUrl !== next?.url && objectUrls.current.delete(prevUrl)) URL.revokeObjectURL(prevUrl)
    setTiles(current => Object.assign([...current], { [index]: next }))
    setEdited(true)
    setStatus('')
  }

  function editTile(index: number, change: Partial<Tile>) {
    setEdited(true)
    setTiles(current => {
      const tile = current[index]
      return tile ? Object.assign([...current], { [index]: { ...tile, ...change } }) : current
    })
  }

  function swapTiles(from: number, to: number) {
    setTiles(current => {
      const next = [...current]
      ;[next[from], next[to]] = [next[to], next[from]]
      return next
    })
    setEdited(true)
    setSelected(to)
  }

  function controlPreview(nextPlaying: boolean, nextMuted: boolean) {
    setPlaying(nextPlaying)
    setMuted(nextMuted)
    board.current?.querySelectorAll('video').forEach(video => {
      video.muted = nextMuted
      if (nextPlaying) void video.play().catch(() => {})
      else video.pause()
    })
  }

  function filePicker(index: number) {
    target.current = index
    singleInput.current?.click()
  }

  async function importFiles(files: File[], batch: boolean) {
    if (!files.length || busy) return
    const slots = batch ? cells.flatMap((_, i) => tiles[i] ? [] : [i]) : [target.current]
    if (!slots.length) return
    setImporting(true)
    setFailed(false)
    setStatus('Đang kiểm tra tệp…')
    const next = [...tiles]
    const errors: string[] = []
    let used = 0
    let remaining = 0
    try {
      for (const [i, file] of files.entries()) {
        if (used === slots.length) {
          remaining = files.length - i
          break
        }
        const kind = mediaKind(file)
        if (!kind) {
          errors.push(`Không phải ảnh hoặc video: ${file.name}`)
          continue
        }
        const url = URL.createObjectURL(file)
        try {
          await validateMedia(kind, url, file.name)
        } catch {
          URL.revokeObjectURL(url)
          errors.push(`Không thể đọc tệp: ${file.name}`)
          continue
        }
        const index = slots[used++]
        const previous = next[index]?.url
        if (previous && objectUrls.current.delete(previous)) URL.revokeObjectURL(previous)
        next[index] = initialTile(kind, url, file.name)
        objectUrls.current.add(url)
      }
      if (used) {
        setTiles(next)
        setEdited(true)
        if (!batch) selectTile(slots[0])
      }
      setFailed(Boolean(errors.length))
      const overflow = remaining ? `Không đủ ô trống cho ${remaining} tệp.` : ''
      setStatus([errors.join(' · '), overflow].filter(Boolean).join(' · '))
    } finally {
      setImporting(false)
    }
  }

  function selectTile(index: number) {
    setSelected(index)
    setTab('media')
  }

  function demo(video: boolean) {
    objectUrls.current.forEach(url => URL.revokeObjectURL(url))
    objectUrls.current.clear()
    setTiles(cells.map((_, i) => video && i === cells.length - 1
      ? initialTile('video', '/samples/motion.mp4', 'Bờ biển chuyển động')
      : initialTile('image', `/samples/scene-${i % sampleNames.length + 1}.jpg`, sampleNames[i % sampleNames.length])))
    setSelected(null)
    setTab('layout')
    setPlaying(true)
    setMuted(true)
    setEdited(false)
    setStatus('')
  }

  function requestDemo(video: boolean) {
    if (!edited) { demo(video); return }
    pendingDemo.current = video
    demoDialog.current?.showModal()
  }

  async function download() {
    const controller = new AbortController()
    exportController.current = controller
    setWorking(true)
    setProgress(0)
    setFailed(false)
    setStatus('')
    try {
      const { blob, extension } = await exportCollage({ cells, tiles: visible, w: aspect.w, h: aspect.h, print, gap, radius, color, caption, captionColor, captionSize }, setProgress, controller.signal)
      const url = URL.createObjectURL(blob)
      const link = document.createElement('a')
      link.href = url
      link.download = `collage-studio-${Date.now()}.${extension}`
      document.body.append(link)
      link.click()
      link.remove()
      window.setTimeout(() => URL.revokeObjectURL(url), 60000)
      setStatus(print && !hasVideo
        ? `Đã xuất PNG · ${dimensions} · ${PRINT_DPI} DPI.`
        : `Đã xuất ${extension.toUpperCase()}. Kiểm tra mục tải xuống.`)
    } catch (error) {
      setFailed(!controller.signal.aborted)
      setStatus(controller.signal.aborted ? 'Đã hủy xuất.' : error instanceof Error ? error.message : 'Không xuất được collage.')
    } finally {
      exportController.current = null
      setWorking(false)
    }
  }

  return <>
    <header className="top"><div className="top-inner">
      <div className="brand"><span className="brand-mark"><Icon name="grid" size={19} /></span>Collage<span className="brand-light">Studio</span></div>
      <span className="privacy"><Icon name="shield" size={16} /> Tệp chỉ nằm trên thiết bị</span>
      <button type="button" className="export" disabled={!populated || busy} onClick={() => void download()}><Icon name="download" size={17} /> {working ? `Đang xuất ${Math.round(progress * 100)}%` : 'Xuất collage'}</button>
    </div></header>
    <main className="workspace">
      <section className="intro">
        <div><p className="kicker"><span /> XƯỞNG SÁNG TẠO</p><h1>Ghép ảnh &amp; video<span>.</span></h1><p className="intro-copy">Đặt những khoảnh khắc yêu thích vào cùng một khung hình.</p></div>
        <div className="demos"><span>THỬ NGAY</span><button type="button" disabled={busy} onClick={() => requestDemo(false)}><Icon name="photo" size={16} /> Ảnh mẫu</button><button type="button" disabled={busy} onClick={() => requestDemo(true)}><Icon name="video" size={16} /> Video mẫu</button></div>
      </section>
      {(status || working) && <div className={`status ${failed ? 'error' : ''}`}><div role="status">{working ? <><progress max={1} value={progress} /> Hãy giữ thẻ này mở trong khi xuất.</> : status}</div>
        {working && <button type="button" onClick={() => exportController.current?.abort()}>Hủy xuất</button>}
      </div>}
      <div className="studio" inert={busy}>
        <section className="preview panel" aria-label="Bản xem trước">
          <div className="panel-bar"><div><span className="live-dot" /> Bản xem trước</div><div>
            <button type="button" className="batch-add" disabled={full} onClick={() => batchInput.current?.click()} aria-label="Thêm nhiều tệp"><Icon name="plus" size={15} /> Thêm nhiều</button>
            <span className="ratio-tag">{aspect.name}</span>
          </div></div>
          <div className="stage">
            <div ref={board} className="board" aria-label="Khung collage" style={{ aspectRatio: `${aspect.w} / ${aspect.h}`, '--ratio': aspect.w / aspect.h, backgroundColor: color } as CSSProperties}>
              {size.w > 0 && cells.map((cell, i) => <Cell key={i} tile={tiles[i]} bounds={cellRect(cell, size.w, size.h, gap * scale)} radius={radius * scale} selected={selected === i} index={i}
                playing={playing && !working} muted={muted} captionTop={captionTop}
                onAdd={() => filePicker(i)} onSelect={() => selectTile(i)} onEdit={change => editTile(i, change)} />)}
              <canvas ref={captionLayer} className="caption" role="img" aria-label={caption} aria-hidden={!caption.trim()} />
            </div>
          </div>
          {hasVideo && <div className="playback" aria-label="Điều khiển bản xem trước">
            <button type="button" onClick={() => controlPreview(!playing, muted)}><Icon name={playing ? 'pause' : 'play'} size={16} />{playing ? 'Tạm dừng' : 'Phát video'}</button>
            <button type="button" onClick={() => controlPreview(playing, !muted)}><Icon name={muted ? 'muted' : 'sound'} size={16} />{muted ? 'Bật tiếng' : 'Tắt tiếng'}</button>
          </div>}
          <div className="panel-foot"><span><Icon name="cursor" size={15} /> Chạm để thêm tệp · Kéo để căn khung</span><span>{populated}/{cells.length} ô đã dùng</span></div>
        </section>
        <section className="editor panel" aria-label="Công cụ chỉnh sửa">
          <div className="tabs" aria-label="Công cụ">{tabs.map(item => <button key={item.id} type="button" aria-pressed={tab === item.id} onClick={() => setTab(item.id)}><Icon name={item.icon} size={17} />{item.name}</button>)}</div>
          <div className="editor-content">
            {tab === 'layout' && <>
              <Field name="Kích thước khung">
                <div className="frame-mode choices" role="group" aria-label="Mục đích sử dụng">
                  <button type="button" aria-pressed={!print} onClick={() => { setPrint(false); setStatus('') }}><Icon name="photo" size={16} /> Mạng xã hội</button>
                  <button type="button" aria-pressed={print} onClick={() => { setPrint(true); setStatus('') }}><Icon name="print" size={16} /> In ảnh</button>
                </div>
                {print ? <div className="print-picker">
                  <div className="print-heading">
                    <span>Khổ in tiêu chuẩn</span>
                    <div className="unit-switch choices" role="group" aria-label="Đơn vị khổ in">
                      {(['cm', 'in'] as const).map(unit => <button key={unit} type="button" aria-pressed={printUnit === unit} onClick={() => { setPrintUnit(unit); setStatus('') }}>{unit.toUpperCase()}</button>)}
                    </div>
                  </div>
                  <div className="print-sizes choices" role="group" aria-label="Khổ in">
                    {printSizes[printUnit].map((item, i) => <button key={printLabel(item)} type="button" aria-pressed={presetIndex[printUnit] === i} onClick={() => { setPresetIndex(current => ({ ...current, [printUnit]: i })); setStatus('') }}>
                      {item.name && <b>{item.name} · </b>}{printLabel(item)}
                    </button>)}
                  </div>
                  <div className="orientation choices" role="group" aria-label="Hướng khung">
                    <button type="button" disabled={preset.w === preset.h} aria-pressed={orientation === 'portrait' && preset.w !== preset.h} onClick={() => { setOrientation('portrait'); setStatus('') }}><span className="orientation-icon" /> Khung dọc</button>
                    <button type="button" disabled={preset.w === preset.h} aria-pressed={orientation === 'landscape' && preset.w !== preset.h} onClick={() => { setOrientation('landscape'); setStatus('') }}><span className="orientation-icon landscape" /> Khung ngang</button>
                  </div>
                  {hasVideo && <p className="muted print-note">300 DPI chỉ áp dụng cho ảnh PNG. Video dùng tỷ lệ của khổ in.</p>}
                </div> : <div className="ratios choices" role="group" aria-label="Tỷ lệ mạng xã hội">{ratios.map((item, i) => <button key={item.name} type="button" aria-pressed={ratio === i} onClick={() => { setRatio(i); setStatus('') }}>{item.name}</button>)}</div>}
              </Field>
              <Field name="Mẫu bố cục" setting={`${cells.length} ô`}>
                <div className="layouts">{layouts.map((item, i) => <button key={item.name} type="button" title={item.name} aria-label={item.name} aria-pressed={layout === i} onClick={() => {
                  setLayout(i)
                  if (selected !== null && selected >= item.cells.length) setSelected(null)
                }}><LayoutGlyph cells={item.cells} /></button>)}</div>
                <p className="muted selection-label">{layouts[layout].name}</p>
              </Field>
            </>}
            {tab === 'style' && <>
              <Field name="Khoảng viền" setting={`${gap}%`}><Range label="Khoảng viền" value={gap} min={0} max={7} step={.2} onChange={setGap} /></Field>
              <Field name="Bo góc" setting={`${radius}%`}><Range label="Bo góc" value={radius} min={0} max={10} step={.2} onChange={setRadius} /></Field>
              <Field name="Màu nền"><div className="swatches">{colors.map((hex, i) => <button key={hex} type="button" style={{ backgroundColor: hex }} aria-label={`Màu nền ${i + 1}`} aria-pressed={color === hex} onClick={() => setColor(hex)} />)}<input type="color" aria-label="Màu nền tùy chỉnh" value={color} onChange={e => setColor(e.target.value)} /></div></Field>
              <Field name="Chú thích"><input className="caption-input" aria-label="Chú thích" placeholder="Viết một dòng chú thích…" maxLength={60} value={caption} onChange={e => setCaption(e.target.value)} /></Field>
              {caption && <div className="caption-controls"><Range label="Cỡ chữ" value={captionSize} min={4} max={14} onChange={setCaptionSize} /><input type="color" aria-label="Màu chữ" value={captionColor} onChange={e => setCaptionColor(e.target.value)} /></div>}
            </>}
            {tab === 'media' && (active && selected !== null ? <>
              <Field name={`Ô ${selected + 1}`} setting={active.kind === 'video' ? 'Video' : 'Ảnh'}><p className="filename">{active.name}</p></Field>
              <Field name="Thu phóng" setting={`${Math.round(active.zoom * 100)}%`}><Range label="Thu phóng" value={active.zoom} min={1} max={4} step={.01} onChange={zoom => editTile(selected, { zoom })} /><p className="muted">Chọn ô rồi kéo để dịch chuyển, cuộn hoặc chụm hai ngón để thu phóng.</p></Field>
              <Field name="Xoay, lật và đổi chỗ"><div className="media-transform">
                <button type="button" onClick={() => editTile(selected, { rotation: (active.rotation + 90) % 360 })}>Xoay 90°</button>
                <button type="button" aria-pressed={active.flipped} onClick={() => editTile(selected, { flipped: !active.flipped })}>Lật ngang</button>
                <select aria-label="Đổi chỗ với ô" value="" onChange={e => swapTiles(selected, Number(e.target.value))}>
                  <option value="" disabled>Đổi chỗ…</option>
                  {cells.map((_, i) => i !== selected && <option key={i} value={i}>Ô {i + 1}{tiles[i] ? '' : ' · trống'}</option>)}
                </select>
              </div></Field>
              <Field name="Bộ lọc"><div className="filters">{filters.map((filter, i) => <button type="button" key={filter.name} aria-pressed={active.filter === i} onClick={() => editTile(selected, { filter: i })}>{filter.name}</button>)}</div></Field>
              <div className="media-actions"><button type="button" onClick={() => filePicker(selected)}>Thay tệp</button><button type="button" onClick={() => { setTile(selected); setSelected(null) }}>Xóa tệp</button></div>
            </> : <div className="media-empty"><Icon name="media" size={26} /><p>Chọn một ô có ảnh hoặc video để chỉnh sửa.</p></div>)}
          </div>
          <div className="editor-foot"><span>ĐẦU RA</span><strong>{hasVideo ? 'Video · MP4 / WebM' : 'Ảnh · PNG'}{print && ` · ${dimensions}${hasVideo ? '' : ` · ${PRINT_DPI} DPI`}`}</strong></div>
        </section>
      </div>
      <footer><span>COLLAGE STUDIO <span className="footer-dot">·</span> XƯỞNG GHÉP ẢNH &amp; VIDEO</span><a href="https://app.devin.ai/sessions/b69756d9fbb44613ad7db76967c9297a" target="_blank" rel="noreferrer">Yêu cầu thay đổi <Icon name="arrow" size={13} /></a></footer>
      <input hidden type="file" ref={singleInput} accept="image/*,video/*" onChange={e => { void importFiles(Array.from(e.target.files ?? []), false); e.target.value = '' }} />
      <input hidden type="file" ref={batchInput} accept="image/*,video/*" multiple onChange={e => { void importFiles(Array.from(e.target.files ?? []), true); e.target.value = '' }} />
      <dialog ref={demoDialog} aria-labelledby="demo-dialog-title">
        <h2 id="demo-dialog-title">Thay collage hiện tại?</h2>
        <p>Mở mẫu sẽ thay các tệp và chỉnh sửa trong ô của bạn.</p>
        <div className="dialog-actions">
          <button type="button" onClick={() => demoDialog.current?.close()} autoFocus>Giữ collage</button>
          <button type="button" onClick={() => { demoDialog.current?.close(); demo(pendingDemo.current) }}>Mở mẫu</button>
        </div>
      </dialog>
    </main>
  </>
}

createRoot(document.getElementById('root')!).render(<StrictMode><App /></StrictMode>)
