# Collage Studio

Collage Studio is a photo and video collage editor for the web and Windows. Start with **Sample photos** or **Sample videos**, or create a collage from your own files. Editing and export run on your device: the app does not upload your media or require an account.

Despite the repository name, **Collage Studio is not written in Rust**. The web app uses TypeScript, React, and Vite. The Windows app runs the same editor in Electron and is packaged with electron-builder.

## Features

- **Layouts and aspect ratios:** Choose from 12 grid and asymmetric templates with 2 to 9 tiles. Social ratios include 1:1, 4:5, 9:16, and 16:9.
- **Print sizes:** Choose standard photo sizes in centimeters or inches, including 10 x 15 cm, A4, and 4 x 6 in. Set portrait or landscape for non-square sizes. The editor shows the output dimensions, and print PNGs include 300 DPI metadata.
- **Photo and video tiles:** Add one file at a time or use **Add files** to fill multiple tiles. Drag and zoom to crop, rotate, flip horizontally, swap tiles, or apply filters. Preview video with playback and mute controls.
- **Design controls:** Adjust spacing, corner radius, and background color, and add a caption with its own size and color.
- **Export:** Download a PNG for a photo-only collage or MP4/WebM when the collage contains video, depending on codec support.

## Getting started

Use Node.js 24 LTS with npm. Node.js 22.12 or later in the Node.js 22 line also works. Although Vite accepts Node.js 20.19, the current Electron and Vitest dependencies require a newer Node.js version for the full project.

```sh
npm ci
npm run dev
```

Open the local URL printed by Vite. To run the tests and preview a production build:

```sh
npm test
npm run build
npm start
```

The production preview runs at <http://localhost:4173>. For web deployment, publish the generated `dist/` directory at the root of a static host. No backend is required.

## Windows desktop build

After installing dependencies, run:

```sh
npm run build:windows
```

The build creates `release/Collage-Studio-1.0.0-x64.exe`. Double-click the portable executable on Windows x64 to launch it. No installation, local server, or internet connection is required to edit or export. The executable is unsigned, so Microsoft Defender SmartScreen may warn on first launch. Cross-building on Linux requires Wine.

For a Linux desktop smoke test, run `npm run build:desktop:linux` and launch `./release/linux-unpacked/collage-studio`.

## Project structure

| Path | Purpose |
| --- | --- |
| `src/main.tsx`, `src/style.css` | Responsive editor, preview, and editing controls |
| `src/geometry.ts`, `src/caption.ts` | Shared layout, crop calculations, and caption rendering |
| `src/media.ts`, `src/export.ts`, `src/print.ts` | Media validation, canvas export, and print sizing and metadata |
| `src/*.test.ts` | Vitest suites for geometry, captions, media validation, export, and print sizing |
| `public/` | Bundled samples, icons, and web manifest |
| `electron/main.cjs` | Electron window and local app protocol |
| `package.json` | Scripts and electron-builder configuration |

## Architecture and compatibility

- The editor holds project state in memory and uses object URLs for imported files. Reloading or closing the editor clears the current project. The web build includes a manifest but no service worker.
- The preview and Canvas 2D export share layout and caption logic. Social PNGs have a long edge of up to 2160 pixels; videos have a long edge of up to 1080 pixels. Video can use a print aspect ratio, but 300 DPI applies only to print PNGs.
- Video export uses `canvas.captureStream()` and `MediaRecorder`. It runs for the length of the longest clip, up to 30 seconds. Shorter clips loop, and supported audio tracks are mixed. Keep the window or tab in the foreground while recording. You can cancel an export in progress.
- Use a recent version of Chrome or Edge for the web editor. Import and export support depend on the browser and operating system, and can differ in Safari and Firefox. MP4 export prefers H.264 and, when exporting audio, AAC. If the recorder cannot create the required MP4 format, the app tries WebM instead. If neither format is supported, video export is unavailable.
- Electron loads the same Vite build through a local application protocol. It does not start a web server or expose Node.js to the editor.

## Demo media

The bundled photos are from [Unsplash](https://unsplash.com/license): [Yosemite](https://images.unsplash.com/photo-1472396961693-142e6e269027), [desert](https://images.unsplash.com/photo-1509316785289-025f5b846b35), [ocean](https://images.unsplash.com/photo-1473116763249-2faaef81ccda), and [mountains](https://images.unsplash.com/photo-1486870591958-9b9d0d1dda99). The sample video animates the ocean photo with an original synthesized tone.
