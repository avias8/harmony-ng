param(
    [ValidateSet('arm64-v8a','x86_64')] [string]$Abi = 'arm64-v8a',
    [switch]$Release,
    [switch]$Install,
    [string]$Serial,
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
    $dest = "target/suite-$Abi-$variant"
    $package = "io.github.avias8.harmonyng.android"
    if (!(Test-Path $key)) { throw 'Create an Android debug keystore first. See README.md.' }
    if ($Install -and !$Serial) { throw 'Specify an authorized device with -Serial.' }
    $flags = @('ndk','-t',$Abi,'--platform','29','-o',"$dest/lib",'build','--locked','--features','suite')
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
        $link = @('link','-I',$platform,'--manifest',"$Source/AndroidManifest.xml",'-o',"$Output/raw.apk")
        if ($App) { $link += "$dest/resources.zip" }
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
        Invoke-Tool $adb @('-s',$Serial,'shell','am','start','-W','-n',"$package/.HarmonyActivity")
    }
} finally {
    Pop-Location
}
