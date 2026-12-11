# End-to-end test of the installed Windows app on a GitHub runner
# (scripts/windows/windows-app.yml), as a person would use it. Never on a
# machine someone works at: it clicks and pastes.
#
#   A. English Windows, fresh install: clicks through setup with UI
#      Automation, downloads the recommended speech model, dictates en.wav as
#      the first dictation (test mode: logged), opens the main pages.
#   B. A real dictation into Notepad: en.wav through the fake microphone,
#      pasted for real (SOKKI_TEST_REAL_PASTE), read back from Notepad.
#   C./D. The same with German first in Windows' languages and de.wav:
#      setup has to pick a model that knows German.
#   E. `sokki --list-models` typed into a console prints there (W2).
#   F. Autocorrect (SOKKI_TEST_AUTOCORRECT): typos typed key by key into
#      Notepad, Edge and Chrome are fixed at the space; Backspace right after
#      a fix brings the typed word back. "Keep what I write" keeps what was
#      typed into Notepad.
#
# Also checked: Sokki never takes the focus when it starts hidden (W8), the
# tray icon raises no errors (W1), and the machine check classes the 2-vCPU
# runner "light", so setup recommends Parakeet, not Cohere Transcribe 2.
#
# Screenshots of every screen go to <Out>\shots, the steps with their times
# to <Out>\e2e.txt. Exits 1 if a step fails.
#
#   powershell -File scripts\windows\e2e.ps1 -Exe ...\sokki.exe -Out out -Audio probe-audio
param(
  [Parameter(Mandatory)] [string]$Exe,
  [Parameter(Mandatory)] [string]$Out,
  [Parameter(Mandatory)] [string]$Audio
)
$ErrorActionPreference = "Stop"
$Out = (New-Item -ItemType Directory -Force $Out).FullName
$Shots = (New-Item -ItemType Directory -Force "$Out\shots").FullName
$Audio = (Resolve-Path $Audio).Path
$t0 = Get-Date
$failed = @()
. "$PSScriptRoot\lib.ps1"

# A fresh install's setup, clicked through as a person would, with $wav as
# the first dictation. English and German button names.
function Run-Setup([string]$tag, [string]$wav, [string]$expect, [string]$hf) {
  $from = (Log-Text).Length
  $app = Start-Sokki @{ SOKKI_TEST_MIC = $wav; SOKKI_TEST_FIRST_RUN = "1"; SOKKI_TEST_SHOW_MAIN = "1"; HF_HOME = $hf }
  if (-not (Wait-Text $app.Id @("Choose a speech model", "Continue", "Weiter", "Sprachmodell*") 90)) {
    Shot "$tag-no-setup"; Fail "$tag setup did not show within 90 s"
    if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
    return
  }
  Step "$tag setup shows"
  $last = ""; $tried = $false; $done = $false
  $end = (Get-Date).AddMinutes(15)
  while ((Get-Date) -lt $end) {
    if ($app.HasExited) { Fail "$tag Sokki quit during setup (exit $($app.ExitCode))"; break }
    $screen = Screen-Text $app.Id
    if ($screen -and $screen -ne $last) {
      Step "screen: $screen"
      Start-Sleep -Milliseconds 700
      Shot "$tag-setup"
      $last = $screen
    }
    $log = (Log-Text).Substring([Math]::Min($from, (Log-Text).Length))
    if ($log -match "Test mode: setup step try" -and -not $tried) {
      # The practice round: Sokki dictates the recording by itself.
      Step "on Try it; waiting for the model download and the dictation"
      # Sokki counts the take only if it lands in its note, and a fresh
      # window doesn't always get the front from the last test's Notepad.
      if (Click-Field $app.Id) { Step "clicked into the note; in front: '$([Win]::Front())'" }
      else { Step "no note to click into" }
      $wait = (Get-Date).AddMinutes(12)
      while ((Get-Date) -lt $wait -and ((Log-Text).Substring($from) -notmatch "Test mode, not pasted")) { Start-Sleep -Seconds 2 }
      $tried = $true
      if ((Log-Text).Substring($from) -match "Test mode, not pasted") {
        Step "first dictation done"; Start-Sleep -Seconds 2; Shot "$tag-try-it"
        if (Find $app.Id @("Hmm, nothing landed.*", "*nichts angekommen*")) {
          Fail "$tag the first dictation did not land in Try it's note (in front: '$([Win]::Front())')"
          break
        }
      } else { Fail "$tag the first dictation never finished" }
      continue
    }
    # "setup done, no first meeting" without meetings; "setup step done"
    # (the "You're all set" screen) where the sample meeting follows.
    if ($log -match "Test mode: setup (step )?done") {
      Shot "$tag-all-set"
      [void](Press $app.Id @("Done", "Fertig") 5)
      $done = $true
      break
    }
    if (-not $tried -or $log -notmatch "Test mode: setup step try") {
      [void](Press $app.Id @("No thanks", "Nein danke", "Download*", "*herunterladen", "Continue", "Weiter") 2)
    } else {
      [void](Press $app.Id @("Finish", "Fertig", "Continue", "Weiter") 2)
    }
    Start-Sleep -Milliseconds 800
  }
  if (-not $done) { Shot "$tag-setup-stuck"; Fail "$tag setup did not finish" }
  Log-Lines "Machine:|System languages|speech model .* on disk|first dictation starts|Test mode, not pasted|Live text" $from
  # The runner (2 vCPU, no graphics card) is a "light" machine: Parakeet.
  $picked = [regex]::Match((Log-Text).Substring($from), "speech model (\S+) on disk").Groups[1].Value
  if (-not $picked) { Fail "$tag no speech model was downloaded" }
  elseif ($picked -match "cohere" -and $picked -notmatch "nano") { Fail "$tag setup picked Cohere Transcribe 2 on a 2-vCPU machine ($picked)" }
  else { Step "$tag setup picked $picked" }
  if ((Log-Text).Substring($from) -notmatch "Machine: MachineProfile") { Fail "$tag the machine check never ran" }
  if ((Log-Text).Substring($from) -notmatch "Test mode, not pasted[^\n]*($expect)") { Fail "$tag the first dictation's text is not the recording's" }

  # The main window and its pages.
  Start-Sleep -Seconds 4
  Shot "$tag-main"
  foreach ($page in @(@("Search", "Suchen"), @("Settings", "Einstellungen"), @("Models", "Modelle"), @("Coach"))) {
    if (Press $app.Id $page 5) { Start-Sleep -Seconds 2; Shot ("$tag-page-" + $page[0].ToLower()) }
    else { Step "no `"$($page[0])`" in the sidebar" }
  }
  if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
  Start-Sleep -Seconds 2
}

# A real dictation into Notepad: pasted, then read back.
function Run-Notepad([string]$tag, [string]$wav, [string]$expect, [string]$hf, [int]$delayAfter = 0) {
  if ($delayAfter) {
    # The clipboard is restored this long after Ctrl+V (setting paste_delay_after_ms).
    $f = "$env:APPDATA\org.sokki.app\settings_store.json"
    $j = Get-Content $f -Raw | ConvertFrom-Json
    $j.settings.paste_delay_after_ms = $delayAfter
    $j | ConvertTo-Json -Depth 64 | Set-Content $f -Encoding UTF8
    Step "$tag paste_delay_after_ms = $delayAfter"
  }
  # Something to recognise if the restored clipboard is what gets pasted.
  Set-Clipboard -Value "CLIPBOARD-BEFORE"
  $np = Start-Process notepad.exe -PassThru
  Start-Sleep -Seconds 3
  $npWin = $null
  $end = (Get-Date).AddSeconds(20)
  while (-not $npWin -and (Get-Date) -lt $end) {
    $npWin = $AE::RootElement.FindFirst($Scope::Children, (New-Object System.Windows.Automation.PropertyCondition($AE::ClassNameProperty, "Notepad")))
    if (-not $npWin) { Start-Sleep -Milliseconds 500 }
  }
  if (-not $npWin) { Fail "$tag Notepad did not open"; return }
  [void][Win]::SetForegroundWindow([IntPtr]$npWin.Current.NativeWindowHandle)
  $doc = $npWin.FindFirst($Scope::Descendants, (New-Object System.Windows.Automation.OrCondition(
    (New-Object System.Windows.Automation.PropertyCondition($AE::ControlTypeProperty, [System.Windows.Automation.ControlType]::Document)),
    (New-Object System.Windows.Automation.PropertyCondition($AE::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit)))))
  if ($doc) { try { $doc.SetFocus() } catch {} }
  $from = (Log-Text).Length
  $app = Start-Sokki @{ SOKKI_TEST_MIC = $wav; SOKKI_TEST_REAL_PASTE = "1"; HF_HOME = $hf }
  $text = ""
  $front = ""
  $refocused = $false
  $started = Get-Date
  $end = (Get-Date).AddSeconds(150)
  while ((Get-Date) -lt $end) {
    for ($k = 0; $k -lt 8; $k++) {
      $f = [Win]::Front()
      if ($f -ne $front) {
        Step "in front: '$f'"; $front = $f
        # Sokki starts hidden: it must leave the focus where it was (W8).
        if ($f -eq "Sokki") { Fail "$tag Sokki took the focus as it started (W8)" }
      }
      # If something else took the foreground, a person would click back
      # into Notepad before dictating.
      if ($f -notmatch "Notepad" -and -not $refocused -and ((Get-Date) - $started).TotalSeconds -gt 1.5) {
        $r = $npWin.Current.BoundingRectangle
        [Win]::Click([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2))
        $refocused = $true
        Step "clicked into Notepad"
      }
      Start-Sleep -Milliseconds 250
    }
    # Notepad marks its title with * once something was typed or pasted;
    # then its text is copied out (UI Automation doesn't read the new Notepad).
    if ($front -like "[*]*Notepad*") {
      Start-Sleep -Seconds 2
      [void][Win]::SetForegroundWindow([IntPtr]$npWin.Current.NativeWindowHandle)
      [System.Windows.Forms.SendKeys]::SendWait("^a")
      [System.Windows.Forms.SendKeys]::SendWait("^c")
      Start-Sleep -Milliseconds 500
      $text = [string](Get-Clipboard -Raw)
    }
    if ($text.Trim()) { Start-Sleep -Seconds 2; break }
    if ((Log-Text).Substring($from) -match "Failed to paste") { break }
  }
  Shot "$tag-notepad"
  Log-Lines "Test mode, pasting|Failed to paste|input simulation" $from
  Step "Notepad holds: $($text.Trim())"
  Step "clipboard now: $(Get-Clipboard -Raw)"
  if ($text -notmatch $expect) { Fail "$tag the dictation did not arrive in Notepad" }
  if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
  Stop-Process -Id $np.Id -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 2
}

# ---------- A. English Windows: setup, first dictation, pages ----------
$hfEn = (New-Item -ItemType Directory -Force "$env:RUNNER_TEMP\hf-en").FullName
Step "A. English Windows: fresh install, setup"
Run-Setup "en" "$Audio\en.wav" "meeting room|agenda" $hfEn
# ---------- B. A real dictation into Notepad ----------
Step "B. English dictation into Notepad, pasted for real"
Run-Notepad "en" "$Audio\en.wav" "meeting room" $hfEn

# ---------- C. German Windows: setup picks a German model ----------
Step "C. German Windows (de-DE first): fresh install, setup"
Set-WinUserLanguageList -LanguageList de-DE, en-US -Force
Set-Culture de-DE
Reset-Sokki
$hfDe = (New-Item -ItemType Directory -Force "$env:RUNNER_TEMP\hf-de").FullName
Run-Setup "de" "$Audio\de.wav" "Drucker" $hfDe
Step "D. German dictation into Notepad, pasted for real"
Run-Notepad "de" "$Audio\de.wav" "Drucker" $hfDe

# ---------- E. The command line prints into its console (W2) ----------
Step "E. sokki --list-models in a console window"
# A tiny reader of another console's screen: Sokki is a GUI program, so its
# output only shows if it attaches to the console it was typed into.
$reader = "$env:RUNNER_TEMP\con-read.exe"
Add-Type -OutputType ConsoleApplication -OutputAssembly $reader -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class ConRead {
  [DllImport("kernel32.dll")] static extern bool FreeConsole();
  [DllImport("kernel32.dll", SetLastError = true)] static extern bool AttachConsole(uint pid);
  [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
  static extern IntPtr CreateFileW(string name, uint access, uint share, IntPtr sa, uint disp, uint flags, IntPtr t);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
  static extern bool ReadConsoleOutputCharacterW(IntPtr h, [Out] char[] buf, uint len, uint coord, out uint read);
  public static int Main(string[] a) {
    var file = a[1];
    FreeConsole();
    if (!AttachConsole(uint.Parse(a[0]))) { System.IO.File.WriteAllText(file, "attach failed " + Marshal.GetLastWin32Error()); return 1; }
    IntPtr h = CreateFileW("CONOUT$", 0xC0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
    var buf = new char[200 * 120];
    uint read;
    ReadConsoleOutputCharacterW(h, buf, (uint)buf.Length, 0, out read);
    System.IO.File.WriteAllText(file, new string(buf, 0, (int)read), System.Text.Encoding.UTF8);
    return 0;
  }
}
"@
$con = Start-Process cmd.exe -ArgumentList "/k", "`"$Exe`" --list-models" -PassThru
Start-Sleep -Seconds 20
& $reader $con.Id "$Out\console.txt" | Out-Null
$screen = (Get-Content "$Out\console.txt" -Raw -ErrorAction SilentlyContinue) -replace "\s{3,}", "  "
Step "console shows: $($screen.Substring(0, [Math]::Min(300, $screen.Length)))"
# Model ids, not the heading: a long list scrolls the top out of the buffer.
if ($screen -notmatch "handy-computer/\S+\.gguf") { Fail "sokki --list-models printed nothing into its console (W2)" }
Stop-Process -Id $con.Id -Force -ErrorAction SilentlyContinue
Get-Process sokki -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

# ---------- F. Autocorrect, typed key by key ----------
Step "F. Autocorrect: typos typed into Notepad, Edge and Chrome"
# One key at a time, at a person's pace (SendKeys: dwExtraInfo 0, counted by
# Sokki's keyboard hook like a person's keys).
function Type-Keys([string]$s, [int]$ms = 110) {
  foreach ($c in $s.ToCharArray()) {
    $k = [string]$c
    if ("+^%~(){}[]".Contains($k)) { $k = "{$k}" }
    [System.Windows.Forms.SendKeys]::SendWait($k)
    Start-Sleep -Milliseconds $ms
  }
}
# The field's whole text, copied out (the new Notepad hides it from .NET's
# UI Automation), then the cursor back at the end.
function Copy-All([IntPtr]$hwnd) {
  [void][Win]::SetForegroundWindow($hwnd)
  Start-Sleep -Milliseconds 300
  Set-Clipboard -Value "-"
  [System.Windows.Forms.SendKeys]::SendWait("^a")
  [System.Windows.Forms.SendKeys]::SendWait("^c")
  Start-Sleep -Milliseconds 500
  [System.Windows.Forms.SendKeys]::SendWait("^{END}")
  return ([string](Get-Clipboard -Raw)).TrimEnd()
}
function Window-Of([int]$procId, [int]$secs) {
  $end = (Get-Date).AddSeconds($secs)
  while ((Get-Date) -lt $end) {
    $p = Get-Process -Id $procId -ErrorAction SilentlyContinue
    if ($p -and $p.MainWindowHandle -ne 0) { return $p.MainWindowHandle }
    Start-Sleep -Milliseconds 500
  }
  return [IntPtr]::Zero
}
# Types a sentence with a typo into the window and checks the fix. With
# $undo, Backspace comes right after the fix (before the field is copied:
# copying takes keys too, and only Backspace as the very next key undoes),
# and the field must end with the typed word again.
function Try-Autocorrect([string]$tag, [IntPtr]$hwnd, [string]$typed, [string]$want, [string]$undo = "") {
  [void][Win]::SetForegroundWindow($hwnd)
  Start-Sleep -Milliseconds 800
  Step "$tag in front: '$([Win]::Front())'"
  $from = (Log-Text).Length
  $t = Get-Date
  Type-Keys $typed
  Start-Sleep -Milliseconds 1200
  Shot "autocorrect-$tag"
  if ($undo) {
    $log = Log-Text
    $fixed = $log.Length -gt $from -and $log.Substring($from) -match "autocorrect: [^\n]*fixed a word"
    [System.Windows.Forms.SendKeys]::SendWait("{BACKSPACE}")
    Start-Sleep -Milliseconds 1200
    $got = Copy-All $hwnd
    Step "$tag typed '$typed', then Backspace: field holds '$got' ($([int]((Get-Date) - $t).TotalMilliseconds) ms)"
    Log-Lines "autocorrect|keys held" $from
    if (-not $fixed) { Fail "autocorrect: $tag did not fix the typo" }
    elseif ($got -notlike "*$undo") { Fail "autocorrect: $tag Backspace did not bring the typed word back" }
    return
  }
  $got = Copy-All $hwnd
  Step "$tag typed '$typed', field holds '$got' ($([int]((Get-Date) - $t).TotalMilliseconds) ms)"
  Log-Lines "autocorrect|keys held" $from
  if ($got -notlike "*$want*") { Fail "autocorrect: $tag did not fix the typo" }
}

Get-Process sokki -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
# "Keep what I write" too (Developer mode; off by default on Windows): what
# is typed into Notepad must land in the journal once the focus moves on.
Edit-Settings { param($s) Set-Field $s "keep_what_i_write" $true }
$journal = "$env:APPDATA\org.sokki.app\typing_log"
Remove-Item $journal -Recurse -Force -ErrorAction SilentlyContinue
$fromAc = (Log-Text).Length
$app = Start-Sokki @{ SOKKI_TEST_MIC = "$Audio\en.wav"; SOKKI_TEST_AUTOCORRECT = "1"; HF_HOME = $hfDe }
$end = (Get-Date).AddSeconds(90)
while (((Log-Text).Substring($fromAc) -notmatch "autocorrect: model loaded") -and (Get-Date) -lt $end) { Start-Sleep -Milliseconds 500 }
Log-Lines "autocorrect|keyboard|shortcut" $fromAc
if ((Log-Text).Substring($fromAc) -notmatch "autocorrect: model loaded") {
  Fail "autocorrect: the model did not load"
} else {
  Start-Sleep -Seconds 6  # the keyboard rows and the user's words, read every 5 s
  # Notepad: German, then English with the undo
  $np = Start-Process notepad.exe -PassThru
  $h = Window-Of $np.Id 20
  if ($h -eq [IntPtr]::Zero) {
    $w = $AE::RootElement.FindFirst($Scope::Children, (New-Object System.Windows.Automation.PropertyCondition($AE::ClassNameProperty, "Notepad")))
    if ($w) { $h = [IntPtr]$w.Current.NativeWindowHandle }
  }
  if ($h -eq [IntPtr]::Zero) { Fail "autocorrect: Notepad did not open" } else {
    Try-Autocorrect "notepad-de" $h "Ich habe das nihct gesehen " "das nicht gesehen"
    [System.Windows.Forms.SendKeys]::SendWait("{ENTER}")
    Try-Autocorrect "notepad-en" $h "I think the plan wroks " "the plan works" "plan wroks"
  }
  Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  # Browsers: a text box on a page of its own, fresh profile, no first-run pages
  # (Edge shows its welcome pages unless a policy says not to)
  New-Item -Path "HKLM:\SOFTWARE\Policies\Microsoft\Edge" -Force | Out-Null
  Set-ItemProperty "HKLM:\SOFTWARE\Policies\Microsoft\Edge" HideFirstRunExperience 1 -Type DWord
  $page = "$env:RUNNER_TEMP\ac.html"
  Set-Content $page '<!doctype html><title>Autocorrect</title><textarea autofocus style="width:90vw;height:60vh;font-size:20px"></textarea>' -Encoding UTF8
  foreach ($b in @(
      @{ tag = "edge"; exe = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"; name = "msedge" },
      @{ tag = "chrome"; exe = "$env:ProgramFiles\Google\Chrome\Application\chrome.exe"; name = "chrome" })) {
    if (-not (Test-Path $b.exe)) { Step "$($b.tag): not installed, skipped"; continue }
    $prof = (New-Item -ItemType Directory -Force "$env:RUNNER_TEMP\prof-$($b.tag)").FullName
    $bp = Start-Process $b.exe -ArgumentList "--user-data-dir=`"$prof`"", "--no-first-run", "--no-default-browser-check", "--new-window", "`"$page`"" -PassThru
    Start-Sleep -Seconds 8
    $win = Get-Process $b.name -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
    if (-not $win) { Fail "autocorrect: $($b.tag) did not open"; continue }
    $h = $win.MainWindowHandle
    [void][Win]::SetForegroundWindow($h)
    Start-Sleep -Milliseconds 500
    # click into the text box, as a person would
    $r = New-Object 'Win+RECT'
    [void][Win]::GetWindowRect($h, [ref]$r)
    [Win]::Click([int](($r.Left + $r.Right) / 2), [int]($r.Top + 260))
    Start-Sleep -Seconds 1
    # Chromium builds its UI Automation tree when a client first asks: give it a moment
    Type-Keys "Hallo "
    Start-Sleep -Seconds 3
    Try-Autocorrect "$($b.tag)-de" $h "Ich habe das nihct gesehen " "das nicht gesehen"
    Try-Autocorrect "$($b.tag)-en" $h "I think the plan wroks " "the plan works" "plan wroks"
    Get-Process $b.name -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  }
}
Log-Lines "autocorrect: .*(fixed|left|undone|taken|focused element)|journal|Keep what I write" $fromAc
$kept = (Get-ChildItem "$journal\journal-*.jsonl" -ErrorAction SilentlyContinue | Get-Content -Raw -Encoding UTF8) -join "`n"
$lines = @($kept -split "`n" | Where-Object { $_.Trim() })
Step "journal: $($lines.Count) entries, from $((($lines | ForEach-Object { try { ($_ | ConvertFrom-Json).app } catch {} }) | Sort-Object -Unique) -join ', ')"
if ($kept -notmatch "nicht gesehen") { Fail "Keep what I write: Notepad's text is not in the journal" }
Get-Process sokki -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Edit-Settings { param($s) Set-Field $s "keep_what_i_write" $false }

# ---------- The log ----------
$log = Log-Text
Set-Content -Path "$Out\sokki.log" -Value $log -Encoding UTF8
# The tray icon's errors are fixed (W1): they count like any other.
$errors = $log -split "`n" | Where-Object { $_ -match "\]\[ERROR\]" }
foreach ($e in $errors) { Step "log error: $($e.Trim())" }
if ($errors) { Fail "Sokki logged errors" }

if ($failed.Count) { Step "FAILED: $($failed -join '; ')"; exit 1 }
Step "PASSED"
