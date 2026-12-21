<#
.SYNOPSIS
    Automated RNDIS Driver Installer and Network Setup for Logitech Harmony touchscreen remotes (Elite / Ultimate) on Windows.

.DESCRIPTION
    Installs the Microsoft WHQL-signed RNDIS template driver for Linux USB Ethernet gadgets (VID_0525&PID_A4A2),
    forces Windows to unbind any stuck USB Serial Device (COM port) driver, binds the RNDIS Network Adapter,
    and assigns a static IP 192.168.2.x/24 (without a default gateway; x = 2 unless another adapter has it) so the
    remote at 192.168.2.1 is immediately reachable.

.PARAMETER NonInteractive
    Skip waiting for keypress at exit.

.PARAMETER AdapterGuid
    Only give the network adapter with this InterfaceGuid a static IP: the driver and every other adapter are left
    alone, and nothing is changed when the adapter has an address of its own (other than 169.254.x.x) by now.
#>
[CmdletBinding()]
param(
    [switch]$NonInteractive,
    [string]$ResultFile,
    [string]$LogFile,
    [ValidatePattern('^[0-9A-Fa-f-]{36}$')][string]$AdapterGuid
)

$ErrorActionPreference = "Stop"

$script:ResultData = [ordered]@{
    status       = "failed"
    driver_added = "false"
    reboot_req   = "false"
    device       = ""
    adapter      = ""
    ip           = ""
    reachable    = "false"
    error        = ""
}

function Write-ResultFile {
    if (-not $ResultFile) { return }
    try {
        $lines = foreach ($k in $script:ResultData.Keys) {
            $v = ([string]$script:ResultData[$k]) -replace "[\r\n]+", " "
            "$k=$v"
        }
        [System.IO.File]::WriteAllLines($ResultFile, $lines, [System.Text.Encoding]::UTF8)
    } catch { }
}

if ($LogFile) {
    try { Start-Transcript -Path $LogFile -Force | Out-Null } catch { }
}

trap {
    $script:ResultData.status = "failed"
    $script:ResultData.error = "$_"
    Write-ResultFile
    Write-Host "`n[-] ERROR OCCURRED: $_" -ForegroundColor Red
    if ($LogFile) { try { Stop-Transcript | Out-Null } catch { } }
    if (-not $NonInteractive) {
        Write-Host "`nPress any key to close this window..."
        $null = $Host.UI.RawUI.ReadKey("NoEcho,IncludeKeyDown")
    }
    exit 1
}

Write-Host "======================================================================" -ForegroundColor Cyan
Write-Host " Harmony Remote (Elite / Ultimate) - Windows RNDIS Driver & Network Setup" -ForegroundColor Cyan
Write-Host "======================================================================" -ForegroundColor Cyan

# 1. Ensure Administrator Privileges (Auto-Elevate)
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Write-Host "[*] Administrator elevation required. Prompting for UAC..." -ForegroundColor Yellow
    $scriptFile = $PSCommandPath
    if (-not $scriptFile -and $MyInvocation.MyCommand.Path) {
        $scriptFile = $MyInvocation.MyCommand.Path
    }
    if (-not $scriptFile) {
        $scriptFile = (Resolve-Path "tools\setup_remote_driver.ps1").Path
    }
    $argList = @(
        "-NoProfile",
        "-ExecutionPolicy", "Bypass",
        "-File", "`"$scriptFile`""
    )
    if ($NonInteractive) {
        $argList += "-NonInteractive"
    }
    if ($ResultFile) {
        $argList += "-ResultFile", "`"$ResultFile`""
    }
    if ($LogFile) {
        $argList += "-LogFile", "`"$LogFile`""
    }
    if ($AdapterGuid) {
        $argList += @("-AdapterGuid", $AdapterGuid)
    }
    try {
        $proc = Start-Process powershell.exe -WorkingDirectory (Get-Location).Path -Verb RunAs -ArgumentList $argList -PassThru -Wait
        exit $proc.ExitCode
    } catch {
        $script:ResultData.status = "failed"
        $script:ResultData.error = "Administrator elevation was declined or failed: $_"
        Write-ResultFile
        if ($LogFile) { try { Stop-Transcript | Out-Null } catch { } }
        Write-Error "[-] Administrator elevation was declined or failed: $_"
        exit 1223
    }
}

$hardwareIds = @(
    "USB\VID_0525&PID_A4A2",
    "USB\VID_050D&PID_010D",
    "USB\VID_0502&PID_3210"
)
$gadgetFound = $false

if (-not $AdapterGuid) {
    # 2. Locate WHQL-signed RNDIS Driver INF
    $scriptDir = $PSScriptRoot
    if (-not $scriptDir -and $MyInvocation.MyCommand.Path) {
        $scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
    }
    if (-not $scriptDir) {
        $scriptDir = (Get-Location).Path
    }

    $candidatePaths = @(
        (Join-Path $scriptDir "..\drivers\windows\rndis\rndis.inf"),
        (Join-Path $scriptDir "drivers\windows\rndis\rndis.inf"),
        (Join-Path (Get-Location).Path "drivers\windows\rndis\rndis.inf"),
        (Join-Path (Get-Location).Path "..\drivers\windows\rndis\rndis.inf")
    )

    $infPath = $null
    foreach ($c in $candidatePaths) {
        if (Test-Path -Path $c) {
            $infPath = (Resolve-Path -Path $c).Path
            break
        }
    }

    if (-not $infPath) {
        Write-Error "[-] Could not find drivers\windows\rndis\rndis.inf. Please run from repository root or tools/."
        exit 1
    }

    Write-Host "[*] Found RNDIS driver package: $infPath" -ForegroundColor Gray

    # 3. Add Driver Package to Windows DriverStore via pnputil
    Write-Host "[*] Staging and installing WHQL-signed RNDIS driver package..." -ForegroundColor Yellow
    $pnpOutput = & pnputil.exe /add-driver "$infPath" /install 2>&1
    $pnpExit = $LASTEXITCODE
    $pnpText = ($pnpOutput | ForEach-Object { "$_" }) -join "`n"
    Write-Host $pnpText -ForegroundColor Gray

    if ($pnpExit -eq 0 -or $pnpExit -eq 3010 -or $pnpText -match "Added successfully" -or $pnpText -match "Driver package added" -or $pnpText -match "already exists") {
        $script:ResultData.driver_added = "true"
        if ($pnpExit -eq 3010 -or $pnpText -match "reboot") {
            $script:ResultData.reboot_req = "true"
        }
        Write-Host "[+] Driver package installed in DriverStore." -ForegroundColor Green
    } else {
        throw "pnputil could not add the driver package (exit code $pnpExit). If it reports a catalog hash mismatch, rndis.inf must have CRLF line endings exactly as signed in RNDIS.cat."
    }

    # Helper: Win32 UpdateDriverForPlugAndPlayDevicesW (same API Device Manager uses to force-bind an INF)
    function Invoke-ForceBindInf($hwId, $inf) {
        try {
            if (-not ("HngNewDev" -as [type])) {
                Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class HngNewDev {
    [DllImport("newdev.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern bool UpdateDriverForPlugAndPlayDevices(
        IntPtr hwndParent,
        string HardwareId,
        string FullInfPath,
        uint InstallFlags,
        out bool bRebootRequired
    );
}
"@ -ErrorAction Stop
            }
            $reboot = $false
            $ok = [HngNewDev]::UpdateDriverForPlugAndPlayDevices([IntPtr]::Zero, $hwId, $inf, 1, [ref]$reboot)
            if ($reboot) { $script:ResultData.reboot_req = "true" }
            return $ok
        } catch {
            Write-Host "[!] Force-bind API unavailable for ${hwId}: $_" -ForegroundColor DarkGray
            return $false
        }
    }

    function Test-DeviceNeedsRebind($dev) {
        if (-not $dev) { return $false }
        if ($dev.Class -eq "Ports") { return $true }
        if ($dev.Status -ne "OK") { return $true }
        if ($null -ne $dev.Problem -and "$($dev.Problem)" -ne "CM_PROB_NONE" -and "$($dev.Problem)" -ne "0") { return $true }
        return $false
    }

    # 4. Check for Connected Gadget & Force Re-binding
    Write-Host "[*] Checking for connected USB Ethernet gadget..." -ForegroundColor Yellow

    foreach ($hwId in $hardwareIds) {
        $devices = Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Where-Object { $_.InstanceId -like "*$hwId*" }
        if ($devices) {
            $gadgetFound = $true
            foreach ($dev in $devices) {
                $script:ResultData.device = "$($dev.FriendlyName) [$($dev.Class)/$($dev.Status)]"
                Write-Host "[+] Detected remote hardware: $($dev.FriendlyName) ($($dev.InstanceId))" -ForegroundColor Green
                Write-Host "    Current Class: $($dev.Class) | Status: $($dev.Status) | Problem: $($dev.Problem)" -ForegroundColor Gray

                # If bound to Ports / COM serial or in Problem state, restart/remove/force-bind to RNDIS driver
                if (Test-DeviceNeedsRebind $dev) {
                    Write-Host "[*] Device is bound to Serial or error state. Re-binding to RNDIS driver..." -ForegroundColor Yellow
                    & pnputil.exe /restart-device "$($dev.InstanceId)" 2>$null | Out-Null
                    Start-Sleep -Seconds 1

                    $recheck = Get-PnpDevice -PresentOnly -InstanceId $dev.InstanceId -ErrorAction SilentlyContinue
                    if (Test-DeviceNeedsRebind $recheck) {
                        Write-Host "[*] Forcing driver swap via device removal and PnP scan..." -ForegroundColor Yellow
                        & pnputil.exe /remove-device "$($dev.InstanceId)" 2>$null | Out-Null
                        Start-Sleep -Seconds 1
                        & pnputil.exe /scan-devices 2>$null | Out-Null
                        Start-Sleep -Seconds 2
                    }

                    $recheck2 = Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Where-Object { $_.InstanceId -like "*$hwId*" } | Select-Object -First 1
                    if (Test-DeviceNeedsRebind $recheck2) {
                        Write-Host "[*] Requesting direct INF bind via UpdateDriverForPlugAndPlayDevices..." -ForegroundColor Yellow
                        [void](Invoke-ForceBindInf $hwId $infPath)
                        & pnputil.exe /scan-devices 2>$null | Out-Null
                        Start-Sleep -Seconds 2
                    }

                    $finalDev = Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Where-Object { $_.InstanceId -like "*$hwId*" } | Select-Object -First 1
                    if ($finalDev) {
                        $script:ResultData.device = "$($finalDev.FriendlyName) [$($finalDev.Class)/$($finalDev.Status)]"
                        Write-Host "    After rebind: Class=$($finalDev.Class) | Status=$($finalDev.Status)" -ForegroundColor Gray
                    }
                }
            }
        }
    }

    if (-not $gadgetFound) {
        Write-Host "[i] No g_ether device currently plugged in or remote is still in USB HID mode." -ForegroundColor Gray
        Write-Host "    Driver is installed in DriverStore and will bind automatically once remote enters Ethernet mode." -ForegroundColor Gray
    }
}

# 5. Locate RNDIS Network Adapter and Configure Static IP
Write-Host "[*] Looking for RNDIS / USB Ethernet Network Adapter..." -ForegroundColor Yellow
$adapter = $null

# The adapter is taken from the remote's own USB device (its PnPDeviceID holds the VID/PID
# above). Phones in USB tethering mode and LTE sticks are RNDIS adapters too: an adapter found
# only by its description is used only while the remote's device is present, and never when
# it has a default route or an address of another network (that is someone's Internet link).
function Test-OtherNetwork($ad) {
    if (Get-NetRoute -InterfaceIndex $ad.ifIndex -DestinationPrefix "0.0.0.0/0" -ErrorAction SilentlyContinue) { return $true }
    $other = Get-NetIPAddress -InterfaceIndex $ad.ifIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue |
        Where-Object { $_.IPAddress -notlike "169.254.*" -and $_.IPAddress -notlike "192.168.2.*" }
    return [bool]$other
}

if ($AdapterGuid) {
    $adapter = Get-NetAdapter | Where-Object { [string]$_.InterfaceGuid -eq "{$AdapterGuid}" -and $_.Status -eq "Up" } |
        Select-Object -First 1
    if (-not $adapter) { throw "The network adapter {$AdapterGuid} is not up." }
    $ownIps = @(Get-NetIPAddress -InterfaceIndex $adapter.ifIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue |
        Where-Object { $_.IPAddress -notlike "169.254.*" })
    if ($ownIps) {
        Write-Host "[+] '$($adapter.Name)' already has the address $($ownIps[0].IPAddress): nothing changed." -ForegroundColor Green
        exit 0
    }
}

for ($i = 0; -not $adapter -and $i -lt 24; $i++) {
    $candidates = @(Get-NetAdapter -ErrorAction SilentlyContinue | Where-Object {
        $_.Status -eq "Up" -or $_.Status -eq "Disconnected"
    })
    # Every remote gets its own adapter in Windows: the adapter of a remote set up before can
    # still be listed (Disconnected). The adapter that is Up is the remote plugged in now.
    $adapter = $candidates | Where-Object {
        $pnpId = [string]$_.PnPDeviceID
        @($hardwareIds | Where-Object { $pnpId -like "$_*" }).Count -gt 0
    } | Sort-Object { $_.Status -ne "Up" } | Select-Object -First 1

    if (-not $adapter -and $gadgetFound) {
        $adapter = $candidates | Where-Object {
            $_.InterfaceDescription -like "*RNDIS*" -or
            $_.InterfaceDescription -like "*Ethernet Gadget*" -or
            $_.InterfaceDescription -like "*Acer*" -or
            $_.DriverFileName -like "*rndis*"
        } | Where-Object { -not (Test-OtherNetwork $_) } | Select-Object -First 1
    }

    if ($adapter) {
        break
    }
    Start-Sleep -Milliseconds 500
}

if ($adapter) {
    $script:ResultData.adapter = "$($adapter.Name) ($($adapter.InterfaceDescription))"
    Write-Host "[+] Found Network Adapter: '$($adapter.Name)' ($($adapter.InterfaceDescription))" -ForegroundColor Green

    # Assign a static 192.168.2.x/24 WITHOUT default gateway (prevents overriding host internet route).
    # Windows can make a new adapter for each remote (or USB port), and the adapter of a remote set up
    # before keeps its address even while that remote is unplugged (the adapter is hidden then).
    # A new address is chosen among those no other adapter holds (static ones in the registry, live
    # ones of any kind): 192.168.2.2, .3, ... The remote is always 192.168.2.1 and answers any host
    # address in 192.168.2.0/24.
    $ownGuid = [string]$adapter.InterfaceGuid
    $usedByOthers = @{}
    Get-ChildItem "HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces" -ErrorAction SilentlyContinue |
        Where-Object { $_.PSChildName -ne $ownGuid } | ForEach-Object {
            foreach ($a in @((Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).IPAddress)) {
                if ($a) { $usedByOthers[[string]$a] = $true }
            }
        }
    Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
        Where-Object { $_.InterfaceIndex -ne $adapter.ifIndex } | ForEach-Object { $usedByOthers[[string]$_.IPAddress] = $true }

    $currentIps = Get-NetIPAddress -InterfaceIndex $adapter.ifIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue
    $hostIp = $null
    foreach ($ip in $currentIps) {
        # Kept: a 192.168.2.x/24 that Windows did not mark Duplicate or Invalid, unless another adapter
        # holds it and the remote does not answer on port 22
        if (-not $hostIp -and $ip.IPAddress -like "192.168.2.*" -and $ip.IPAddress -ne "192.168.2.1" -and
            $ip.PrefixLength -eq 24 -and
            "$($ip.AddressState)" -ne "Duplicate" -and "$($ip.AddressState)" -ne "Invalid" -and
            (-not $usedByOthers.ContainsKey($ip.IPAddress) -or
             (Test-NetConnection -ComputerName "192.168.2.1" -Port 22 -WarningAction SilentlyContinue).TcpTestSucceeded)) {
            $hostIp = $ip.IPAddress
        } elseif ($ip.IPAddress -notlike "169.254.*") {
            # Clean up old/conflicting static IPs on this interface
            Remove-NetIPAddress -InterfaceIndex $adapter.ifIndex -IPAddress $ip.IPAddress -Confirm:$false -ErrorAction SilentlyContinue
        }
    }

    # Ensure no default gateway is assigned to this point-to-point link
    Get-NetRoute -InterfaceIndex $adapter.ifIndex -DestinationPrefix "0.0.0.0/0" -ErrorAction SilentlyContinue |
        Remove-NetRoute -Confirm:$false -ErrorAction SilentlyContinue

    if ($hostIp) {
        Write-Host "[+] IP $hostIp/24 already assigned to '$($adapter.Name)'." -ForegroundColor Green
    } else {
        $hostIp = 2..254 | ForEach-Object { "192.168.2.$_" } | Where-Object { -not $usedByOthers.ContainsKey($_) } |
            Select-Object -First 1
        if (-not $hostIp) { throw "Every address in 192.168.2.2-254 is set on another adapter." }
        Write-Host "[*] Assigning static IP $hostIp/24 (no gateway) to '$($adapter.Name)'..." -ForegroundColor Yellow
        New-NetIPAddress -InterfaceIndex $adapter.ifIndex -IPAddress $hostIp -PrefixLength 24 -Confirm:$false | Out-Null
        Write-Host "[+] Configured $hostIp/24 on '$($adapter.Name)'." -ForegroundColor Green
    }

    # install_remote.py waits for the remote itself
    if ($AdapterGuid) { exit 0 }

    # 6. Test Connectivity to Remote
    Write-Host "[*] Probing connection to remote at 192.168.2.1..." -ForegroundColor Yellow
    $reachable = $false
    for ($attempt = 1; $attempt -le 5; $attempt++) {
        $tcp = Test-NetConnection -ComputerName "192.168.2.1" -Port 8088 -WarningAction SilentlyContinue
        if ($tcp.TcpTestSucceeded) {
            $reachable = $true
            Write-Host "[+] SUCCESS: Connected to Remote HTTP Setup Server (192.168.2.1:8088)!" -ForegroundColor Green
            break
        }
        $tcpSsh = Test-NetConnection -ComputerName "192.168.2.1" -Port 22 -WarningAction SilentlyContinue
        if ($tcpSsh.TcpTestSucceeded) {
            $reachable = $true
            Write-Host "[+] SUCCESS: Connected to Remote Dropbear SSH (192.168.2.1:22)!" -ForegroundColor Green
            break
        }
        Start-Sleep -Seconds 1
    }

    $script:ResultData.ip = "$hostIp/24"
    $script:ResultData.status = "ready"
    if ($reachable) {
        $script:ResultData.reachable = "true"
    } else {
        Write-Host "[i] Remote IP 192.168.2.1 not responding yet. Ensure remote is powered on and booted." -ForegroundColor Gray
    }
} else {
    $script:ResultData.status = "driver_only"
    Write-Host "[i] No active RNDIS network adapter detected yet." -ForegroundColor Gray
    Write-Host "    Driver is ready; adapter will appear when remote boots with USB Ethernet enabled." -ForegroundColor Gray
}

Write-ResultFile

Write-Host "======================================================================" -ForegroundColor Cyan
if ($script:ResultData.status -eq "ready") {
    Write-Host " Setup complete! Remote adapter $($script:ResultData.adapter) is ready at $($script:ResultData.ip)." -ForegroundColor Green
} else {
    Write-Host " Driver staged. Unplug and reconnect the remote USB cable, then check again." -ForegroundColor Yellow
}
Write-Host "======================================================================" -ForegroundColor Cyan

if ($LogFile) { try { Stop-Transcript | Out-Null } catch { } }

if (-not $NonInteractive) {
    Write-Host "`nPress any key to close this window..."
    $null = $Host.UI.RawUI.ReadKey("NoEcho,IncludeKeyDown")
}

if ($ResultFile -and $script:ResultData.status -ne "ready") {
    exit 2
}
