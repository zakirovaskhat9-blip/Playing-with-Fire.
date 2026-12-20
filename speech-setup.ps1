$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
$stage='storage'
function Get-VoiceFile([string]$Uri,[string]$Path) {
 if(!$Uri.StartsWith('https://')){throw 'Expected HTTPS'}
 try {
  & curl.exe -q -fsSL --proto '=https' --retry 2 --connect-timeout 15 --max-time 480 --output $Path $Uri
  if($LASTEXITCODE -eq 0){return}
 } catch {}
 Invoke-WebRequest -UseBasicParsing -Uri $Uri -OutFile $Path -TimeoutSec 480
}
try {
 $base=Join-Path (Get-Location) 'speech'
 $stageDir=Join-Path $base ('stage-'+[guid]::NewGuid().ToString('N'))
 New-Item -Path $stageDir -ItemType Directory -Force | Out-Null
 $offline=Join-Path $env:PWF_OFFLINE 'vosk-0.3.45-py3-none-win_amd64.whl'
 $zip=Join-Path $env:PWF_OFFLINE 'vosk-model-small-ru-0.22.zip'
 $archive=Join-Path $stageDir 'engine.zip'
 $stage='pypi'
 if(Test-Path -LiteralPath $offline){Copy-Item -LiteralPath $offline -Destination $archive}
 else {
  $info=Join-Path $stageDir 'index.json'
  Get-VoiceFile 'https://pypi.org/pypi/vosk/0.3.45/json' $info
  $pkg=((Get-Content -Raw -LiteralPath $info -Encoding UTF8|ConvertFrom-Json).urls | Where-Object {$_.filename -eq 'vosk-0.3.45-py3-none-win_amd64.whl'} | Select-Object -First 1)
  if(!$pkg.url.StartsWith('https://files.pythonhosted.org/')){throw 'Unexpected file host'}
  $stage='engine'
  Get-VoiceFile $pkg.url $archive
 }
 $stage='checksum'
 if((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne '6994ddc68556c7e5730c3b6f6bad13320e3519b13ce3ed2aa25a86724e7c10ac'){throw 'Invalid Vosk wheel checksum'}
 $stage='model'
 if(!(Test-Path -LiteralPath $zip)){
 $zip=Join-Path $stageDir 'ru.zip'
 Get-VoiceFile 'https://alphacephei.com/vosk/models/vosk-model-small-ru-0.22.zip' $zip
 }
 $stage='english'
 $en=Join-Path $env:PWF_OFFLINE 'vosk-model-small-en-us-0.15.zip'
 if(!(Test-Path -LiteralPath $en)){
  $en=Join-Path $stageDir 'en.zip'
  Get-VoiceFile 'https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip' $en
 }
 $stage='extract'
 Add-Type -AssemblyName System.IO.Compression.FileSystem
 [IO.Compression.ZipFile]::ExtractToDirectory($archive,$stageDir)
 [IO.Compression.ZipFile]::ExtractToDirectory($zip,$stageDir)
 [IO.Compression.ZipFile]::ExtractToDirectory($en,$stageDir)
 $stage='validate'
 foreach($file in @('vosk-model-small-en-us-0.15/am/final.mdl','vosk-model-small-en-us-0.15/graph/Gr.fst','vosk-model-small-en-us-0.15/graph/HCLr.fst','vosk/libvosk.dll','vosk-model-small-ru-0.22/am/final.mdl','vosk-model-small-ru-0.22/conf/model.conf','vosk-model-small-ru-0.22/graph/HCLr.fst','vosk-model-small-ru-0.22/graph/Gr.fst')){
 if(!(Test-Path -LiteralPath (Join-Path $stageDir $file) -PathType Leaf)){throw "Missing $file"}
 }
 $stage='activate'
 foreach($folder in @('vosk','vosk-model-small-ru-0.22','vosk-model-small-en-us-0.15')){
 $dest=Join-Path $base $folder
 if(Test-Path -LiteralPath $dest){Rename-Item -LiteralPath $dest -NewName ($folder+'-previous-'+[guid]::NewGuid().ToString('N'))}
 Move-Item -LiteralPath (Join-Path $stageDir $folder) -Destination $dest
 }
 foreach($item in @('engine.zip','en.zip','ru.zip','index.json')){ $tmp=Join-Path $stageDir $item; if(Test-Path -LiteralPath $tmp){Remove-Item -LiteralPath $tmp} }
 'OK'
} catch {
 [Console]::Error.WriteLine($stage+'|'+$_.Exception.Message)
 exit 1
}
