param(
    [ValidateSet('arm64-v8a','x86_64')] [string]$Abi = 'arm64-v8a',
    [switch]$Release,
    [switch]$Install,
    [string]$Serial,
    [switch]$Lab,
    [string]$Runtime,
    [switch]$Probe
)
$ErrorActionPreference = 'Stop'
function Invoke-Tool($Tool, [string[]]$Arguments) {
    & $Tool @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Tool failed with $LASTEXITCODE" }
}
Push-Location $PSScriptRoot
try {
    if (!$env:ANDROID_HOME) { $env:ANDROID_HOME = "$env:LOCALAPPDATA/Android/Sdk" }
    if (!$env:ANDROID_NDK_HOME) { $env:ANDROID_NDK_HOME = "$env:ANDROID_HOME/ndk/29.0.13113456" }
    $tools = "$env:ANDROID_HOME/build-tools/35.0.1"
    $platform = "$env:ANDROID_HOME/platforms/android-35/android.jar"
    $key = "$HOME/.android/debug.keystore"
    $adb = "$env:ANDROID_HOME/platform-tools/adb.exe"
    $variant = if ($Release) { "release" } else { "debug" }
    if ($Lab) { $variant += "-lab" }
    $dest = "target/suite-$Abi-$variant"
    $package = "io.github.avias8.harmonyng.android"
    $version = (Get-Content ../desktop/assets/hub-version.txt -Raw).Trim()
    if ($version -ne '4.0.2') { throw 'Review the new Hub payload and update the pinned archive digest first.' }
    $expected = '1f39a45aed4d9bcb5c606ebfe65cc991a08375041a8f53a0e093b389475de4cc'
    if (!$Runtime) {
        $Runtime = "target/setup-runtime-v$version.zip"
        if (!(Test-Path -LiteralPath $Runtime)) {
            New-Item -ItemType Directory -Path target -Force | Out-Null
            Invoke-WebRequest "https://github.com/avias8/harmony-ng/releases/download/setup-runtime-v$version/setup-runtime-v$version.zip" -OutFile $Runtime
        }
    }
    if ((Get-FileHash -LiteralPath $Runtime -Algorithm SHA256).Hash -ne $expected) {
        throw 'Unexpected Setup runtime SHA-256. Refusing to package it.'
    }
    $assets = "$dest/assets"
    New-Item -ItemType Directory -Path $assets -Force | Out-Null
    $archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Runtime))
    try {
        $pins = Get-Content ../desktop/assets/hub-files.json -Raw | ConvertFrom-Json -AsHashtable
        $stream = $archive.GetEntry("remote.zip").Open()
        try { $remotePin = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash }
        finally { $stream.Dispose() }
        if ($remotePin -ne 'e1464ee5e2be1c620a66bcfadb92c16ffdfec50ceedfa383a1d16b7d4bfd17fb') {
            throw 'Unexpected touchscreen archive. Refusing to package it.'
        }
        $verified = [ordered]@{}
        foreach ($name in $pins.Keys) {
            if ($name.EndsWith('.py')) { continue }
            $entry = $archive.GetEntry($name)
            if (!$entry) { throw "Missing Hub file $name" }
            $inputStream = $entry.Open()
            try { $actual = (Get-FileHash -InputStream $inputStream -Algorithm SHA256).Hash }
            finally { $inputStream.Dispose() }
            if ($actual -ne $pins[$name]) { throw "Unverified Hub file $name" }
            $verified[$name] = $pins[$name]
        }
        $verified | ConvertTo-Json -Compress | Set-Content -Encoding utf8 "$assets/hub-pins.json"
    } finally { $archive.Dispose() }
    Copy-Item -LiteralPath $Runtime -Destination "$assets/hub.zip"
    if (!(Test-Path $key)) { throw 'Create an Android debug keystore first. See README.md.' }
    if ($Install -and !$Serial) { throw 'Specify an authorized device with -Serial.' }
    $flags = @('ndk','-t',$Abi,'--platform','29','-o',"$dest/lib",'build','--locked','--features','suite')
    if ($Lab) { $flags[-1] = 'lab' }
    if ($Release) { $flags += '--release' }
    Invoke-Tool cargo $flags
    $resources = "$dest/res/drawable-nodpi"
    New-Item -ItemType Directory -Force -Path $resources | Out-Null
    Copy-Item -LiteralPath '../shell/icons/128x128@2x.png' -Destination "$resources/launcher.png"
    Invoke-Tool "$tools/aapt2.exe" @('compile','--dir',"$dest/res",'-o',"$dest/resources.zip")

    function New-Package([string]$Source, [string]$Output, [string]$Name, [bool]$App) {
        $classes = Join-Path $Output "classes-$([guid]::NewGuid())"
        New-Item -ItemType Directory -Path $classes -Force | Out-Null
        try {
            $sources = @(Get-ChildItem "$Source/java" -Filter '*.java' -Recurse | ForEach-Object FullName)
            Invoke-Tool javac (@('-encoding','UTF-8','--release','11','-cp',$platform,'-d',$classes) + $sources)
            Invoke-Tool jar @('cf',"$Output/classes.jar",'-C',$classes,'.')
            Invoke-Tool java @('-cp',"$tools/lib/d8.jar",'com.android.tools.r8.D8','--min-api','29','--lib',$platform,'--output',$Output,"$Output/classes.jar")
        } finally {
            $resolved = (Resolve-Path -LiteralPath $classes).Path
            $parent = (Resolve-Path -LiteralPath $Output).Path
            if ((Split-Path -Parent $resolved) -eq $parent -and (Split-Path -Leaf $resolved) -like 'classes-*') {
                Remove-Item -LiteralPath $resolved -Force -Recurse
            }
        }
        $manifest = "$Source/AndroidManifest.xml"
        if ($Lab) {
            $xml = (Get-Content -LiteralPath $manifest -Raw).Replace($package, "$package.lab")
            $xml = $xml.Replace('android:name=".HarmonyActivity"', "android:name=`"$package.HarmonyActivity`"")
            $xml = $xml.Replace('android:label="Harmony-NG"', 'android:label="Harmony-NG Lab"')
            $manifest = "$Output/AndroidManifest.xml"
            Set-Content -LiteralPath $manifest -Value $xml -Encoding utf8
        }
        $link = @('link','-I',$platform,'--manifest',$manifest,'-o',"$Output/raw.apk")
        if ($App) { $link += @('-A',$assets,"$dest/resources.zip") }
        Invoke-Tool "$tools/aapt2.exe" $link
        Invoke-Tool jar @('uf',"$Output/raw.apk",'-C',$Output,'classes.dex')
        if ($App) {
            Invoke-Tool jar @('uf',"$Output/raw.apk",'-C',$Output,"lib/$Abi/libhng_quest.so")
        }
        Invoke-Tool "$tools/zipalign.exe" @('-f','-P','16','4',"$Output/raw.apk","$Output/aligned.apk")
        $apk = "$Output/$Name.apk"
        Invoke-Tool java @('-jar',"$tools/lib/apksigner.jar",'sign','--ks',$key,'--ks-key-alias','androiddebugkey','--ks-pass','pass:android','--out',$apk,"$Output/aligned.apk")
        Invoke-Tool java @('-jar',"$tools/lib/apksigner.jar",'verify','--verbose',$apk)
        $hash = (Get-FileHash -LiteralPath $apk -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $Name.apk" | Set-Content -Encoding ascii "$apk.sha256"
        Write-Host "$apk  $hash"
        if ($Install) { Invoke-Tool $adb @('-s',$Serial,'install','--no-incremental','-r',$apk) }
    }
    New-Package 'suite' $dest "Harmony-NG-0.60.0-$Abi" $true
    if ($Probe) { New-Package 'tests/panel' "$dest/test" 'panel-test' $false }
    if ($Install -and !$Probe) {
        $id = if ($Lab) { "$package.lab" } else { $package }
        Invoke-Tool $adb @('-s',$Serial,'shell','am','start','-W','-n',"$id/$package.HarmonyActivity")
    }
} finally {
    Pop-Location
}
