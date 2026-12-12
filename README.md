<img src="public/logo.svg" alt="CollageForge logo" width="222" height="48">

# CollageForge

[CollageForge](https://collageforge.com) is a photo and video collage editor for the web and Windows. Start with **Sample photos** or **Sample videos**, or use your own files. Editing and export run on your device: the app does not upload media or require an account.

## Features

- **Layouts and aspect ratios:** Choose from 12 templates with 2 to 9 tiles, and four social ratios: 1:1, 4:5, 9:16, and 16:9.
- **Print sizes:** Choose **Layout → Print** for standard sizes in centimeters or inches, such as 10 × 15 cm, A4, or 4 × 6 in. Select portrait or landscape for non-square sizes. Print PNGs include 300 DPI metadata.
- **Photo and video tiles:** Pick an empty tile or use **Add files** to fill multiple tiles. Select a filled tile to crop, zoom, rotate, flip, swap, or apply a filter. Preview video with playback and mute controls.
- **Design and export:** Adjust spacing, corner radius, background color, or the caption under **Design**. **Export collage** downloads a PNG for photos or an MP4/WebM for video, depending on codec support.

## Getting started

Install Node.js 24 LTS (22.12 or later in the Node.js 22 line also works) and stable Rust:

```sh
rustup target add wasm32-unknown-unknown
npm ci
npm run dev
```

Open the URL printed by Vite. Restart the dev server after changing Rust source. To run the Rust tests and preview a production build:

```sh
npm test
npm run build
npm start
```

The production preview runs at <http://localhost:4173>. For web deployment, publish `dist/` at the root of a static host. No backend is required.

## Windows desktop build

Install the Microsoft C++ Build Tools with the Windows SDK, and add Rust's Windows x64 target:

```sh
rustup target add x86_64-pc-windows-msvc
npm run build:windows
```

Run the portable `release/CollageForge-1.0.0-x64.exe` directly on Windows x64 with the Microsoft Edge WebView2 Runtime installed. The Tauri executable embeds the editor and bundled media; it does not need an installer, local server, or internet connection to edit or export. It is unsigned, so Microsoft Defender SmartScreen may warn on first launch. Desktop exports are saved in Downloads.

To cross-build from Linux, install Clang/LLVM (including `lld-link` and `llvm-rc`) and `cargo install cargo-xwin --locked` in place of the Microsoft build tools. Add the same Rust target and run the same npm command. The first cross-build downloads the Windows SDK and CRT.

## Linux desktop build

Install the [Tauri Linux prerequisites](https://v2.tauri.app/start/prerequisites/#linux) and the GStreamer H.264/AAC codecs for WebKitGTK (on Ubuntu, `gstreamer1.0-libav`). Then run:

```sh
npm run build:desktop:linux
./target/desktop/release/collageforge
```

## Project structure

| Path | Purpose |
| --- | --- |
| `src/app.rs`, `src/style.css` | Yew editor state and views, and existing styles |
| `src/geometry.rs`, `src/policy.rs`, `src/print.rs` | Layout, crops, media and caption rules, print sizing and metadata, and Rust unit tests |
| `src/browser.rs`, `src/browser.js` | Rust/WASM compositing and export, with JavaScript glue for browser APIs |
| `public/` | Bundled samples, icons, and web manifest |
| `src-tauri/` | Rust desktop window, embedded assets, and Downloads integration |
| `Cargo.toml`, `package.json` | Rust and npm dependencies and build scripts |

## Architecture and compatibility

- The editor keeps project state in memory and uses object URLs for imported files. Reloading or closing clears the project. The web build includes a manifest but no service worker.
- Preview and Canvas 2D export share layout and caption logic. Social PNGs have a long edge of up to 2160 pixels; videos, up to 1080 pixels. Video can use a print aspect ratio, but 300 DPI applies only to print PNGs.
- Video export records the canvas for the length of the longest clip, up to 30 seconds. Shorter clips loop, and supported audio tracks are mixed. Keep the app in the foreground while recording. An export in progress can be canceled.
- Use a recent version of Chrome or Edge. Codec support varies by browser and operating system. Video export prefers H.264 and, when exporting audio, AAC in MP4, falling back to WebM if supported.
- Tauri loads the same Vite build from embedded assets through the system webview, with no local web server. Desktop video support depends on the webview and installed codecs.

## Demo media

The bundled photos are from [Unsplash](https://unsplash.com/license): [Yosemite](https://images.unsplash.com/photo-1472396961693-142e6e269027), [desert](https://images.unsplash.com/photo-1509316785289-025f5b846b35), [ocean](https://images.unsplash.com/photo-1473116763249-2faaef81ccda), and [mountains](https://images.unsplash.com/photo-1486870591958-9b9d0d1dda99). The sample video animates the ocean photo with an original synthesized tone.
