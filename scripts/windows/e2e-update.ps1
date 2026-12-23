# Sokki updates itself on Windows (feynnon/sokki#2), on a GitHub runner
# (scripts/windows/windows-app.yml), after e2e.ps1 set Sokki up.
#
# The test build trusts a throwaway update key and plain http and asks a
# feed on 127.0.0.1 (the workflow's build step; release builds can't). This
# serves that feed, offering version 99.0.0, and starts Sokki without its
# window. First the installer is changed by one byte after signing:
#   S1. Sokki refuses it (signature), keeps running and installs nothing.
# Then the just-built installer as signed by the test key; by itself Sokki:
#   U1. it downloads the installer and checks its signature,
#   U2. it starts the installer quietly and quits (no window, no click),
#   U3. the installer replaces the installed files,
#   U4. the installer starts Sokki again.
#   U5. the same build came back, not 99.0.0: Sokki calls the update failed
#       (only the new version counts as success) and holds it for a day,
#   U6. and takes the installer's mark.
# The installer is the same build (it only says 99.0.0 in the feed), so the
# Sokki that comes back is this build again.
#
#   powershell -File scripts\windows\e2e-update.ps1 -Exe <sokki.exe> -Out out -Feed <folder>
# where <folder> holds Sokki-99.0.0-x64-setup.exe and its .sig (the workflow
# signs it with the test key).
param(
  [Parameter(Mandatory)] [string]$Exe,
  [Parameter(Mandatory)] [string]$Out,
  [Parameter(Mandatory)] [string]$Feed
)
$ErrorActionPreference = "Stop"
$t0 = Get-Date
$failed = @()
$Shots = "$Out\shots-update"
New-Item -ItemType Directory -Force $Shots | Out-Null
. "$PSScriptRoot\lib.ps1"

Get-Process sokki -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 2
# Set up by e2e.ps1; an unfinished setup would hold the update back, and a
# window in front for 10 minutes. Start hidden: tray icon only. Left so:
# this runs after the other app tests.
Edit-Settings { param($s)
  Set-Field $s "onboarding_completed" $true
  Set-Field $s "update_checks_enabled" $true
  Set-Field $s "start_hidden" $true
  Set-Field $s "show_tray_icon" $true
}

# The feed: version 99.0.0, an installer, the real installer's signature.
$feed = $Feed
$sig = (Get-Content "$feed\Sokki-99.0.0-x64-setup.exe.sig" -Raw).Trim()
function Write-Feed([string]$file) {
  $latest = @{
    version = "99.0.0"
    notes = "update test"
    pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = @{ "windows-x86_64" = @{ signature = $sig; url = "http://127.0.0.1:8765/$file" } }
  }
  [System.IO.File]::WriteAllText("$feed\latest.json", ($latest | ConvertTo-Json -Depth 8), (New-Object System.Text.UTF8Encoding $false))
}
$bytes = [System.IO.File]::ReadAllBytes("$feed\Sokki-99.0.0-x64-setup.exe")
$bytes[$bytes.Length - 1] = $bytes[$bytes.Length - 1] -bxor 1
[System.IO.File]::WriteAllBytes("$feed\tampered-setup.exe", $bytes)
Write-Feed "tampered-setup.exe"
$server = Start-Process -FilePath "python" -ArgumentList "-m", "http.server", "8765", "--bind", "127.0.0.1", "--directory", "`"$feed`"" -PassThru -NoNewWindow -RedirectStandardError "$Out\update-server.log"
Start-Sleep 2

# NSIS keeps a file's build time, and this is the same build: date the
# installed exe back so a replaced one shows.
$before = [datetime]"2000-01-01"
(Get-Item $Exe).LastWriteTimeUtc = $before
$logFrom = (Log-Text).Length
function Log-Since { $l = Log-Text; return $l.Substring([Math]::Min($logFrom, $l.Length)) }

Step "S1: the feed offers a changed installer with the real one's signature"
# The test build asks http://127.0.0.1:8765/latest.json (its build config).
$bad = Start-Sokki @{ SOKKI_DISABLE_UPDATER = "0" }
$deadline = (Get-Date).AddMinutes(4)
$refused = $false
while ((Get-Date) -lt $deadline -and -not $bad.HasExited) {
  if ((Log-Since) -match "Update: The signature verification failed") { $refused = $true; break }
  Start-Sleep 2
}
Log-Lines "Update:" $logFrom
Start-Sleep 20
if (-not $refused) { Fail "S1: no signature error in the log within 4 minutes" }
elseif ($bad.HasExited) { Fail "S1: Sokki quit although the update was refused" }
elseif ((Log-Since) -match "Update: installing") { Fail "S1: Sokki tried to install the changed installer" }
elseif ((Get-Item $Exe).LastWriteTimeUtc -ne $before) { Fail "S1: sokki.exe changed" }
else { Step "S1: refused, still running, nothing installed" }
Stop-Process -Id $bad.Id -Force -ErrorAction SilentlyContinue
Get-Process sokki -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 2

Write-Feed "Sokki-99.0.0-x64-setup.exe"
$logFrom = (Log-Text).Length
Step "U0: Sokki starts without its window, the feed offers the signed 99.0.0"
$old = Start-Sokki @{ SOKKI_DISABLE_UPDATER = "0" }
# Start-Sokki takes no arguments: the setting keeps the window away.
Step "  pid $($old.Id)"

# The first check comes a minute after the start, then the download and,
# with nothing going on, the install within the next minute.
$deadline = (Get-Date).AddMinutes(6)
$installing = $false
while ((Get-Date) -lt $deadline -and -not $old.HasExited) {
  if (-not $installing -and (Log-Since) -match "Update: installing 99.0.0") {
    $installing = $true
    Step "U1: downloaded and checked, installing"
  }
  Start-Sleep 2
}
Log-Lines "Update:" $logFrom
$quitAt = Get-Date
if (-not $old.HasExited) { Fail "U2: Sokki didn't quit for the update within 6 minutes" }
else {
  Step "U2: Sokki quit for the installer"
  Shot "installing"
}
if (-not $installing) { Fail "U1: no 'Update: installing 99.0.0' in the log" }

# The installer runs quietly and starts Sokki again.
# The plugin names it "<app>-<version>-installer.exe" in a temp folder.
# Back means: the installer is gone and the installed sokki.exe runs again,
# started after the old one quit (its workers also run as sokki.exe).
$new = $null
$deadline = (Get-Date).AddMinutes(4)
$sawInstaller = $false
while ((Get-Date) -lt $deadline) {
  $inst = Get-Process | Where-Object { $_.ProcessName -like "*99.0.0-installer*" }
  if ($inst) { $sawInstaller = $true }
  $new = Get-Process sokki -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -eq $Exe -and $_.StartTime -ge $quitAt.AddSeconds(-5) -and $_.Id -ne $old.Id } |
    Sort-Object StartTime | Select-Object -First 1
  if ($new -and -not $inst) { break }
  Start-Sleep 1
}
Step "  installer process seen: $sawInstaller; back $([int]((Get-Date) - $quitAt).TotalSeconds) s after the quit"
$after = (Get-Item $Exe).LastWriteTimeUtc
if ($after -gt $before) { Step "U3: the installer replaced sokki.exe ($before -> $after)" }
else { Fail "U3: sokki.exe was not replaced ($before)" }
if ($new) { Step "U4: Sokki is back, pid $($new.Id)"; Shot "back" }
else { Fail "U4: Sokki didn't come back within 4 minutes" }
Get-Content "$Out\update-server.log" -ErrorAction SilentlyContinue | Select-String "GET" | ForEach-Object { Step "  feed: $($_.Line.Trim())" }

Start-Sleep 10
Log-Lines "Update:|Back after an update|Main window at quit" $logFrom
# The installer replaced the files with this same build: still the old version.
if ((Log-Since) -match "Update: 99.0.0 didn't install") { Step "U5: back on the old version, so 'didn't install' and a day's hold" }
else { Fail "U5: back on the old version without calling the update failed" }
# The installer's mark (installer.nsi .onInstSuccess) was there and Sokki took it.
$mark = Join-Path (Split-Path $Exe) "update-installed"
if (Test-Path $mark) { Fail "U6: the installer's mark is still there: Sokki didn't read it" }
else { Step "U6: the installer's mark was read and removed" }
Get-Process sokki -ErrorAction SilentlyContinue | Stop-Process -Force
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue

if ($failed.Count) {
  Step ("FAILED: " + ($failed -join "; "))
  exit 1
}
Step "update test passed"
