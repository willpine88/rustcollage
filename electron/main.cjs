const { app, BrowserWindow, net, protocol, shell } = require('electron')
const path = require('node:path')
const { pathToFileURL } = require('node:url')

const scheme = 'collage'
const origin = `${scheme}://studio`
const feedback = 'https://app.devin.ai/sessions/b69756d9fbb44613ad7db76967c9297a'

protocol.registerSchemesAsPrivileged([{
  scheme,
  privileges: { standard: true, secure: true, supportFetchAPI: true, stream: true },
}])

function createWindow() {
  const window = new BrowserWindow({
    title: 'Collage Studio',
    icon: path.join(app.getAppPath(), 'dist', 'icon-512.png'),
    width: 1280,
    height: 900,
    autoHideMenuBar: true,
    webPreferences: { contextIsolation: true, nodeIntegration: false, sandbox: true },
  })
  window.webContents.on('will-navigate', event => event.preventDefault())
  window.webContents.setWindowOpenHandler(({ url }) => {
    if (url === feedback) void shell.openExternal(url)
    return { action: 'deny' }
  })
  void window.loadURL(origin + '/')
}

app.whenReady().then(() => {
  const root = path.join(app.getAppPath(), 'dist')
  protocol.handle(scheme, request => {
    const url = new URL(request.url)
    if (url.host !== 'studio' || request.method !== 'GET') return new Response(null, { status: 404 })
    let pathname
    try {
      pathname = decodeURIComponent(url.pathname)
    } catch {
      return new Response(null, { status: 400 })
    }
    const file = path.resolve(root, '.' + (pathname === '/' ? '/index.html' : pathname))
    if (!file.startsWith(root + path.sep) || pathname.includes('\\') || pathname.includes('\0')) {
      return new Response(null, { status: 404 })
    }
    const range = request.headers.get('range')
    return net.fetch(pathToFileURL(file).href, { headers: range ? { range } : undefined })
  })
  createWindow()
})

app.on('window-all-closed', () => app.quit())
