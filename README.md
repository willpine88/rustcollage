# Collage Studio

Collage Studio is a photo and video collage editor for the browser and Windows. Your files stay on your device; there is no account, upload service, or backend.

Choose **Sample photos** or **Sample videos** to try it with the bundled media. To use your own files, pick an empty tile or use **Add files** to fill multiple tiles. Select a tile to crop, zoom, rotate, flip, swap, or filter it, and open **Design** to add a caption or change the spacing and colors.

**Export collage** downloads a PNG for photo-only collages or an MP4/WebM video, depending on your browser's codec support. For 300 DPI PNGs, choose **Layout → Print**, select a size in centimeters or inches, and choose the orientation. Keep the tab in the foreground when exporting video; you can cancel at any time.

## Run locally

Install Node 24 LTS (22.12+ also works) and stable Rust with the WebAssembly target:

```sh
rustup target add wasm32-unknown-unknown
npm ci
npm test
npm run build
npm start
```

Open <http://localhost:4173>. Vite bundles the Rust/Yew application and its WebAssembly module into `dist/`; publish that directory on a static web host. For a development server, use `npm run dev` (rerun it after editing Rust).

## Windows desktop

With the same toolchain, run:

```sh
npm ci
npm run build:windows
```

The unsigned portable x64 build is `release/Collage-Studio-1.0.0-x64.exe`. Run it directly on Windows; it does not require an installer, local server, or internet connection. Use `npm run build:desktop:linux` for a Linux x64 build.

The desktop shell is Electron and packages the same static app. Rust owns the editor, layout, and export logic; the browser provides local file access, media decoding, Canvas, Web Audio, and MediaRecorder.

## Demo media

The four bundled images are from [Unsplash](https://unsplash.com/license): [Yosemite](https://images.unsplash.com/photo-1472396961693-142e6e269027), [desert](https://images.unsplash.com/photo-1509316785289-025f5b846b35), [ocean](https://images.unsplash.com/photo-1473116763249-2faaef81ccda), and [mountains](https://images.unsplash.com/photo-1486870591958-9b9d0d1dda99). The sample video animates the ocean image with an original synthesized tone.
