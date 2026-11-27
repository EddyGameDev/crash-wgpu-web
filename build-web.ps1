# Build the WebAssembly module and wasm-bindgen JS glue.
$ErrorActionPreference = 'Stop'
cargo build --release --target wasm32-unknown-unknown -p crash-wasm
if ($LASTEXITCODE -ne 0) { throw 'wasm build failed' }
New-Item -ItemType Directory -Force -Path 'web/pkg' | Out-Null
wasm-bindgen --out-dir web/pkg --target web --no-typescript `
  target/wasm32-unknown-unknown/release/crash_wasm.wasm
if ($LASTEXITCODE -ne 0) { throw 'wasm-bindgen failed' }
Write-Host 'Web build ready in web/ - serve with: python -m http.server 8080'
