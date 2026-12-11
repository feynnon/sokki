# Shared by the Windows end-to-end scripts (e2e.ps1, e2e-meetings.ps1):
# steps and failures, screenshots, Sokki's log, UI Automation of its
# windows. Dot-source it after setting $Exe, $Out, $Shots, $t0 and
# $failed:  . "$PSScriptRoot\lib.ps1"

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
  public static string Front() { var sb = new System.Text.StringBuilder(256); GetWindowText(GetForegroundWindow(), sb, 256); return sb.ToString(); }
  public static void Click(int x, int y) { SetCursorPos(x, y); mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
}
"@
$AE = [System.Windows.Automation.AutomationElement]
$Scope = [System.Windows.Automation.TreeScope]

function Step([string]$m) {
  $line = "{0,6:N1}s  {1}" -f ((Get-Date) - $t0).TotalSeconds, $m
  $line
  Add-Content -Path "$Out\e2e.txt" -Value $line -Encoding UTF8
}
function Fail([string]$m) { Step "FAIL: $m"; $script:failed += $m }

$script:shot = 0
function Shot([string]$name) {
  $script:shot++
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $file = "{0}\{1:D2}-{2}.png" -f $Shots, $script:shot, $name
  $bmp.Save($file)
  $g.Dispose(); $bmp.Dispose()
}

function Log-Text {
  $log = Get-ChildItem -Recurse "$env:APPDATA\org.sokki.app", "$env:LOCALAPPDATA\org.sokki.app" -Filter sokki.log -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $log) { return "" }
  # The log colours words with ANSI codes.
  return ((Get-Content $log.FullName -Raw -Encoding UTF8) -replace "$([char]27)\[[0-9;]*m", "")
}
function Log-Has([string]$pattern) { return (Log-Text) -match $pattern }

# Every element of the process's windows (the web view's content included).
function Elements([int]$procId) {
  $cond = New-Object System.Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $procId)
  foreach ($w in $AE::RootElement.FindAll($Scope::Children, $cond)) {
    try { $w.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition) } catch {}
  }
}
function Find([int]$procId, [string[]]$patterns, [switch]$Button) {
  $all = @(Elements $procId)
  foreach ($p in $patterns) {
    foreach ($e in $all) {
      try {
        $n = $e.Current.Name
        if (-not $n -or $n -notlike $p) { continue }
        if ($Button -and $e.Current.ControlType.ProgrammaticName -notmatch "Button|ListItem|RadioButton|Hyperlink|TabItem") { continue }
        if ($e.Current.IsOffscreen -or -not $e.Current.IsEnabled) { continue }
        return $e
      } catch {}
    }
  }
  return $null
}
function Invoke-Element($e) {
  $p = $null
  if ($e.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$p)) { $p.Invoke(); return }
  if ($e.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$p)) { $p.Select(); return }
  if ($e.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$p)) { $p.Toggle(); return }
  $r = $e.Current.BoundingRectangle
  [Win]::Click([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2))
}
function Press([int]$procId, [string[]]$patterns, [int]$secs = 10) {
  $end = (Get-Date).AddSeconds($secs)
  while ((Get-Date) -lt $end) {
    $e = Find $procId $patterns -Button
    if ($e) {
      $name = $e.Current.Name
      Invoke-Element $e
      Step "pressed `"$name`""
      return $true
    }
    Start-Sleep -Milliseconds 400
  }
  return $false
}
function Wait-Text([int]$procId, [string[]]$patterns, [int]$secs) {
  $end = (Get-Date).AddSeconds($secs)
  while ((Get-Date) -lt $end) {
    if (Find $procId $patterns) { return $true }
    Start-Sleep -Milliseconds 500
  }
  return $false
}
# Clicks into Sokki's first text field with the real mouse, as a person
# would: a real click is the one way Windows lets a window take the front
# from another app (SetForegroundWindow alone is refused).
function Click-Field([int]$procId) {
  $edit = $null
  foreach ($e in @(Elements $procId)) {
    try {
      if ($e.Current.ControlType.ProgrammaticName -match "Edit|Document" -and -not $e.Current.IsOffscreen) { $edit = $e; break }
    } catch {}
  }
  if (-not $edit) { return $false }
  $r = $edit.Current.BoundingRectangle
  [Win]::Click([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2))
  Start-Sleep -Milliseconds 400
  return $true
}
# What the window says, to notice a new screen.
function Screen-Text([int]$procId) {
  $names = foreach ($e in @(Elements $procId)) {
    try { if ($e.Current.ControlType.ProgrammaticName -match "Text") { $e.Current.Name } } catch {}
  }
  return (($names | Where-Object { $_ } | Select-Object -First 6) -join " | ")
}

function Start-Sokki([hashtable]$envs) {
  foreach ($k in $envs.Keys) { Set-Item "env:$k" $envs[$k] }
  $p = Start-Process -FilePath $Exe -PassThru
  foreach ($k in $envs.Keys) { Remove-Item "env:$k" }
  return $p
}

function Log-Lines([string]$pattern, [int]$from = 0) {
  $log = Log-Text
  $log = $log.Substring([Math]::Min($from, $log.Length))
  foreach ($l in ($log -split "`n" | Where-Object { $_ -match $pattern } | Select-Object -First 12)) {
    Step ("  log: " + ($l.Trim() -replace "^\[[^\]]*\]\[[^\]]*\]\[[^\]]*\]\[[A-Z]+\]\s*", ""))
  }
}

function Reset-Sokki {
  foreach ($d in "$env:APPDATA\org.sokki.app", "$env:LOCALAPPDATA\org.sokki.app") {
    Get-ChildItem $d -Exclude logs -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
  }
}

# Sokki's settings file, changed while Sokki is not running. Written
# without a byte order mark: Sokki's JSON reader refuses one.
function Settings-File { return "$env:APPDATA\org.sokki.app\settings_store.json" }
function Set-Field($obj, [string]$name, $value) {
  if ($obj.PSObject.Properties[$name]) { $obj.$name = $value }
  else { $obj | Add-Member -NotePropertyName $name -NotePropertyValue $value -Force }
}
function Edit-Settings([scriptblock]$change) {
  $f = Settings-File
  $j = Get-Content $f -Raw -Encoding UTF8 | ConvertFrom-Json
  & $change $j.settings
  [System.IO.File]::WriteAllText($f, ($j | ConvertTo-Json -Depth 64), (New-Object System.Text.UTF8Encoding $false))
}

# A WAV file's length in seconds, from its header.
function Wav-Seconds([string]$path) {
  $b = [System.IO.File]::ReadAllBytes($path)
  $i = 12; $rate = 0; $data = 0
  while ($i + 8 -le $b.Length) {
    $id = [System.Text.Encoding]::ASCII.GetString($b, $i, 4)
    $size = [BitConverter]::ToInt32($b, $i + 4)
    if ($id -eq "fmt ") { $rate = [BitConverter]::ToInt32($b, $i + 16) }
    if ($id -eq "data") { $data = $size; break }
    $i += 8 + $size + ($size % 2)
  }
  if (-not $rate) { return 0 }
  return $data / $rate
}
