$ErrorActionPreference = 'Stop'
$revision = 'a8d002cfd879315632a579e73f0148d06959de36'
git clone -q --depth=1 --branch v1.7.6 https://github.com/ggml-org/whisper.cpp.git whisper-src
if ($LASTEXITCODE -or (git -C whisper-src rev-parse HEAD) -ne $revision) { throw 'Unexpected whisper.cpp revision' }
cmake -S whisper-src -B whisper-build -A x64 -DBUILD_SHARED_LIBS=OFF -DGGML_NATIVE=OFF -DGGML_OPENMP=OFF -DWHISPER_BUILD_TESTS=OFF -DWHISPER_CURL=OFF
if ($LASTEXITCODE) { throw 'CMake failed' }
cmake --build whisper-build --config Release --target whisper-cli --parallel 4
if ($LASTEXITCODE) { throw 'Whisper compilation failed' }
New-Item -ItemType Directory -Force whisper | Out-Null
Copy-Item whisper-build/bin/Release/whisper-cli.exe whisper/
Copy-Item whisper-src/LICENSE whisper/LICENSE-whisper.cpp.txt
curl.exe -fsSL --retry 3 https://raw.githubusercontent.com/openai/whisper/main/LICENSE -o whisper/LICENSE-OpenAI.txt
if ($LASTEXITCODE) { throw 'Missing license' }
$model='ggml-small-q5_1.bin'
$hash = 'ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb'
Write-Host "Model SHA256 $hash"
foreach ($hostName in 'huggingface.co','hf-mirror.com') {
  curl.exe -q -fsSL --proto '=https' --connect-timeout 15 --max-time 300 --retry 2 "https://$hostName/ggerganov/whisper.cpp/resolve/main/$model" -o whisper/model.bin
  if (!$LASTEXITCODE -and (Get-FileHash whisper/model.bin).Hash -eq $hash) { return }
}
throw 'Whisper model missing or corrupt'
