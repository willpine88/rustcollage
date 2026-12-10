# Collage Studio

A Vietnamese-language, browser-only editor for mixing photos and videos. Use **Ảnh mẫu** or **Video mẫu** to try it without uploading a file. Tap an empty tile to add local media or use **Thêm nhiều** to fill empty tiles together. Select a filled tile to crop, rotate, flip, swap, filter, or replace it.

Choose **Bố cục → In ảnh** for standard photo sizes in centimeters or inches. Print PNG exports use the selected orientation and include 300 DPI metadata; social sizes retain their original export behavior.

## Recommendation and research

| Option | Finding |
| --- | --- |
| [Pic Stitch](https://apps.apple.com/us/app/pic-stitch-collage-editor/id454768104) | The iPhone/iPad app combines photos and video, offers hundreds of layouts, story-friendly ratios, filters, borders, and crop controls. Its layout → fill → adjust → export flow is a good reference. This first release prioritizes that core flow over template volume, in-app purchases, and social integrations. |
| [Native Shell (nsh.dev)](https://nsh.dev/) | A Rust-first framework that uses TSX to target native UI on iOS, Android, desktop, and the web. A candidate for a native follow-up, but unnecessary for the trial: we do not need a native toolchain or store install to try the editor, and browser-native export APIs already cover the initial scope. |
| [Vite static deployment](https://vite.dev/guide/static-deploy) and [Vercel](https://vercel.com/docs/frameworks/frontend/vite) / [Cloudflare Pages](https://www.cloudflare.com/products/pages/) | A static React app is directly shareable by URL and portable across hosts. Recommend a Devin App for the immediate handoff if available; otherwise use a managed static host with organizational access. No media storage or API is required. |

## Architecture

- Vite builds a React and TypeScript frontend to `dist/`. All state is session-local; uploads are never sent to a server. The app includes a web manifest and icons, but no service worker.
- `src/geometry.ts` defines normalized layout rectangles and crop calculations shared by the DOM preview and the export compositor. `src/caption.ts` draws the same wrapped caption in preview and export. Browser object URLs point to local files that are validated before insertion.
- `src/export.ts` composites to Canvas 2D. PNG and video preserve the requested aspect ratio; the long edge is up to 2160 or 1080 pixels, respectively. Video uses `canvas.captureStream()` and `MediaRecorder`, preferring H.264/AAC in MP4 when available and falling back to WebM. The longest clip determines duration (up to 30 seconds); shorter clips loop and supported audio tracks are mixed. Keep the tab in the foreground during video export; it can be canceled. Media decode, canvas filter, and codec support vary by browser.

## Run locally

Requires Node 24 LTS (Node 22.12+ also supported).

```sh
npm ci
npm test
npm run build
npm start
```

Open <http://localhost:4173>. On a static host publish `dist/` after running `npm run build`.

## Windows desktop build

Run `npm ci` and `npm run build:windows` to create the unsigned, portable x64 executable at `release/Collage-Studio-1.0.0-x64.exe`. Cross-building on Linux requires Wine. Double-click the executable to launch Collage Studio; no installer, local server, or internet connection is required.

Electron serves the same Vite build through a local application protocol so bundled media, file pickers, and export work without changing web deployment. `npm run build:desktop:linux` builds a Linux x64 directory for desktop smoke testing.

## Demo media

Bundled images are from [Unsplash](https://unsplash.com/license): [Yosemite](https://images.unsplash.com/photo-1472396961693-142e6e269027), [desert](https://images.unsplash.com/photo-1509316785289-025f5b846b35), [ocean](https://images.unsplash.com/photo-1473116763249-2faaef81ccda), and [mountains](https://images.unsplash.com/photo-1486870591958-9b9d0d1dda99). The sample video animates the ocean photo with an original synthesized tone.
