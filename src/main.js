import { isTauri } from '@tauri-apps/api/core'
import init, { start } from '../pkg/collage_studio.js'
import './style.css'

async function desktopSampleVideo() {
  if (!isTauri()) return undefined
  const response = await fetch('/samples/motion.mp4')
  if (!response.ok) throw new Error('Could not load the bundled video.')
  return response.blob()
}

void Promise.all([init(), desktopSampleVideo().catch(console.error)])
  .then(([, sampleVideo]) => start(sampleVideo))
